use serde_json::{Value, json};
use tero_mcp::{LocalServer, new_key};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::mpsc,
    time::{Duration, timeout},
};

async fn post(port: u16, token: &str, headers: &str, body: Value) -> String {
    post_to(port, &format!("127.0.0.1:{port}"), token, headers, body).await
}
async fn post_to(port: u16, host: &str, token: &str, headers: &str, body: Value) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let data = body.to_string();
    let req = format!(
        "POST /mcp HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {token}\r\n{headers}Content-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{data}",
        data.len()
    );
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut buf = Vec::new();
    timeout(Duration::from_secs(5), stream.read_to_end(&mut buf))
        .await
        .unwrap()
        .unwrap();
    String::from_utf8(buf).unwrap()
}
fn call() -> Value {
    json!({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"servers.list","arguments":{}}})
}
#[tokio::test]
async fn authenticated_localhost() {
    let (tx, mut rx) = mpsc::channel(10);
    let server = LocalServer::bind(0, tx).unwrap();
    let port = server.port;
    let a = new_key();
    let b = new_key();
    assert_ne!(a, b);
    server.set_keys([&a, &b].into_iter());
    assert!(
        post(port, "invalid", "", call())
            .await
            .starts_with("HTTP/1.1 401")
    );
    assert!(
        post(port, &a, "Origin: https://example.net\r\n", call())
            .await
            .starts_with("HTTP/1.1 403")
    );
    assert!(
        post(port, &a, "", json!({"pad":"x".repeat(65537)}))
            .await
            .starts_with("HTTP/1.1 413")
    );
    for host in [
        format!("example.invalid:{port}"),
        format!("localhost:{}", port ^ 1),
    ] {
        assert!(
            post_to(port, &host, &a, "", call())
                .await
                .starts_with("HTTP/1.1 403")
        );
    }
    assert!(
        post(port, &a, &format!("Host: localhost:{port}\r\n"), call())
            .await
            .starts_with("HTTP/1.1 403")
    );
    assert!(rx.try_recv().is_err());
    let init=post(port,&a,"",json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"tester","version":"1"}}})).await;
    assert!(init.contains("serverInfo"), "{init}");
    let listing = post(
        port,
        &a,
        "",
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
    )
    .await;
    assert!(listing.contains("ssh.execute") && !listing.contains(&a));
    let exercise = async {
        for _ in 0..2 {
            let r = timeout(Duration::from_secs(4), rx.recv())
                .await
                .unwrap()
                .unwrap();
            assert!(r.http() && !r.canceled());
            let host = if r.key == a {
                "atlas"
            } else {
                assert_eq!(r.key, b);
                "vega"
            };
            r.send(json!([{"id":host}]));
        }
    };
    let (r1, r2, _) = tokio::join!(
        post(port, &a, "", call()),
        post(port, &b, "", call()),
        exercise
    );
    assert!(r1.contains("atlas") && !r1.contains("vega"), "{r1}");
    assert!(r2.contains("vega") && !r2.contains("atlas"), "{r2}");
    server.set_keys([&b].into_iter());
    assert!(post(port, &a, "", call()).await.starts_with("HTTP/1.1 401"));
    assert!(rx.try_recv().is_err());
    drop(server);
    tokio::time::sleep(Duration::from_millis(40)).await;
    assert!(TcpStream::connect(("127.0.0.1", port)).await.is_err());
}
