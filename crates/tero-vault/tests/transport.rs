use anyhow::Result;
use tero_vault::{Connection, random};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[test]
fn endpoints_allow_loopback_or_https_without_embedded_secrets() -> Result<()> {
    let api = |url: &str| {
        Connection {
            url: url.into(),
            ..Default::default()
        }
        .endpoint("records")
    };
    for url in [
        "http://vault.invalid",
        "http://localhost.invalid",
        "https://user@vault.invalid",
        "https://vault.invalid/?token=test",
        "https://vault.invalid/#fragment",
        "file:///vault",
    ] {
        assert!(api(url).is_err());
    }
    assert_eq!(
        api("HTTPS://VAULT.invalid/folder/")?,
        "https://vault.invalid/folder/api/v1/records"
    );
    assert!(api("http://[::1]:8940").is_ok());
    Ok(())
}

#[tokio::test]
async fn transport_errors_hide_credentials_and_a_retry_uses_the_same_key() -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let c = Connection {
        url: format!("http://{}/private-path", listener.local_addr()?),
        token: format!("my.{}", random()),
        device: "test".into(),
        ..Default::default()
    };
    let responses = [
        (
            "307 Temporary Redirect\r\nLocation: /wrong\r\nContent-Length: 0\r\n\r\n",
            "Vault HTTP 307",
        ),
        (
            "401 Unauthorized\r\nContent-Length: 0\r\n\r\n",
            "Vault HTTP 401",
        ),
        ("200 OK\r\nContent-Length: 16777217\r\n\r\n", "Vault limit"),
        ("200 OK\r\nContent-Length: 12\r\n\r\n[", "Vault offline"),
        ("200 OK\r\nContent-Length: 2\r\n\r\n[]", ""),
    ];
    let auth = c.auth();
    let encryption = c.key()?;
    let seed = c.token[3..].to_owned();
    let server = tokio::spawn(async move {
        for (response, _) in responses {
            let (mut socket, _) = listener.accept().await?;
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                assert!(request.len() < 4096);
                request.push(socket.read_u8().await?);
            }
            let request = String::from_utf8(request)?;
            assert!(request.starts_with("GET /private-path/api/v1/records "));
            assert!(request.contains(&format!("Bearer {auth}\r\n")));
            assert!(!request.contains(&seed) && !request.contains(&encryption));
            socket
                .write_all(format!("HTTP/1.1 {response}").as_bytes())
                .await?;
        }
        Ok::<_, anyhow::Error>(())
    });
    for (_, expected) in responses {
        let result = c.request("records", None).await;
        if expected.is_empty() {
            assert_eq!(result?, serde_json::json!([]));
        } else {
            assert!(result.is_err_and(|e| e.to_string() == expected));
        }
    }
    server.await??;
    Ok(())
}
