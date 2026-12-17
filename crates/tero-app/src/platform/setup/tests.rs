use super::*;

#[test]
fn accepts_only_public_addresses_or_plain_dns_names() {
    assert_eq!(
        address(" https://Vault.Example.org/ ", true).as_deref(),
        Some("vault.example.org")
    );
    for input in [
        "local",
        "a;id.example",
        "x.y:443",
        "a.b/c",
        "a.b?x",
        "a@b.c",
        "a..com",
        "-a.example",
        "1.2.3.4",
        "foo\nbar.example",
    ] {
        assert!(address(input, true).is_none());
    }
    assert!(address("1.2.3.4", false).is_some());
    for input in [
        "127.0.0.1",
        "172.16.0.1",
        "192.168.1.1",
        "100.65.0.1",
        "169.254.1.2",
        "::1",
        "10.0.0.1",
        "1.1.1.1;exit",
    ] {
        assert!(address(input, false).is_none());
    }
}
#[test]
fn changes_to_ssh_target_invalidate_the_review() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let (tx, _) = mpsc::channel(8);
    let mut c = Catalog::default();
    let h = Host {
        id: "demo".into(),
        addr: "127.0.0.1".into(),
        name: "VPS".into(),
        user: "test".into(),
        port: 22,
        ..Default::default()
    };
    let endpoint = h.endpoint();
    c.hosts.push(h);
    let mut app = State::new(None, c, tx);
    let p = ui.global::<Platform>();
    app.act(&ui, "hub-vault", "")?;
    app.act(&ui, "hub-on-hosts", "")?;
    assert_eq!(p.get_choices().row_count(), 1);
    app.act(&ui, "hub-on-select", "demo")?;
    app.act(&ui, "hub-on-mode", "domain")?;
    p.set_setup_address("vault.example.org".into());
    app.act(&ui, "hub-on-review", "")?;
    assert!(!p.get_setup_error().is_empty() && p.get_sub() == "address");
    app.c.pins.insert(endpoint.clone(), "verified".into());
    app.act(&ui, "hub-on-review", "")?;
    assert_eq!(p.get_sub(), "review-vps");
    assert_eq!(p.get_setup_url(), "https://vault.example.org");
    app.act(&ui, "hub-ai", "")?;
    app.act(&ui, "hub-vault", "")?;
    assert_eq!(p.get_sub(), "review-vps");
    app.c.pins.insert(endpoint, "changed".into());
    assert!(app.act(&ui, "hub-on-install", "").is_err());
    assert!(app.hub.setup.task.is_none());
    for expected in ["address", "vps", "connect"] {
        app.act(&ui, "hub-back", "")?;
        assert_eq!(p.get_sub(), expected);
    }
    Ok(())
}

#[tokio::test]
async fn personal_key_is_registered_without_transmitting_either_secret() -> Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let db = tempfile::tempdir()?;
    let db = Store::open(&db.path().join("vault.db"))?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}", listener.local_addr()?);
    let owner = VaultOwner {
        url: url.clone(),
        key: tero_vault::random(),
        ready: true,
    };
    db.save_vault_owner(&digest(&url), &owner)?;
    let (tx, mut rx) = mpsc::channel(10);
    let mut app = State::new(Some(db), Catalog::default(), tx);
    app.act(&ui, "hub-vault", "")?;
    let p = ui.global::<Platform>();
    p.set_endpoint("https://elsewhere.example.org".into());
    app.act(&ui, "hub-on-key", "")?;
    assert!(!p.get_setup_saved());
    app.act(&ui, "hub-back", "")?;
    p.set_endpoint(url.clone().into());
    app.act(&ui, "hub-on-key", "")?;
    assert!(p.get_setup_saved() && p.get_setup_admin().is_empty());
    app.act(&ui, "hub-on-issue", "")?;
    app.act(&ui, "hub-on-issue", "")?;
    let mut all = String::new();
    let mut auth = Value::Null;
    let token = tero_vault::random();
    for op in ["login", "key", "logout"] {
        let (mut client, _) =
            tokio::time::timeout(Duration::from_secs(8), listener.accept()).await??;
        let mut buf = Vec::new();
        while !buf.ends_with(b"\r\n\r\n") {
            ensure!(buf.len() < 8192, "header too large");
            buf.push(client.read_u8().await?);
        }
        let headers = std::str::from_utf8(&buf)?;
        assert!(headers.starts_with(&format!("POST /api/v1/{op} ")));
        let len = headers
            .lines()
            .filter_map(|s| s.split_once(':'))
            .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
            .context("Missing length")?
            .1
            .trim()
            .parse::<usize>()?;
        ensure!(len < 4096, "Body too large");
        let mut body = vec![0; len];
        client.read_exact(&mut body).await?;
        all.push_str(headers);
        all.push_str(std::str::from_utf8(&body)?);
        let data: Value = serde_json::from_slice(&body)?;
        if op != "login" {
            assert!(
                headers.contains(&token)
                    && !headers.contains(&owner.key)
                    && !std::str::from_utf8(&body)?.contains(&owner.key)
            );
        }
        let reply = match op {
            "login" => {
                assert!(data["key"] == owner.key);
                json!({"token":token})
            }
            "key" => {
                assert!(data["grant"] == json!({"role":"Personal"}));
                auth = data["auth"].clone();
                json!({"id":"personal"})
            }
            _ => json!({"ok":true}),
        }
        .to_string();
        client.write_all(format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{reply}",reply.len()).as_bytes()).await?;
    }
    app.handle(&ui, rx.recv().await.context("Missing event")?)?;
    assert_eq!(p.get_sub(), "issued");
    let keys = app.hub.setup.keys.as_ref().unwrap();
    let seed = keys.recovery.trim_start_matches("recovery.");
    let access = keys.access.trim_start_matches("my.");
    assert!(digest(format!("my/{seed}")) == access && digest(format!("auth/{access}")) == auth);
    assert!(!all.contains(seed) && !all.contains(access));
    app.act(&ui, "hub-on-use", "")?;
    assert!(p.get_access().starts_with("my.") && p.get_sub() == "confirm-sync");
    assert!(app.hub.setup.keys.is_none() && !p.get_syncing());
    Ok(())
}

#[tokio::test]
#[ignore = "Requires a fresh loopback Tero Server and its disposable setup key"]
async fn live_personal_key_roundtrip() -> Result<()> {
    let port = std::env::var("TERO_TEST_VAULT_PORT")?.parse::<u16>()?;
    let url = format!("http://127.0.0.1:{port}");
    let setup = std::env::var("TERO_TEST_VAULT_SETUP")?;
    let owner = tero_vault::random();
    let c = Connection {
        url: url.clone(),
        ..Default::default()
    };
    ensure!(
        c.request("setup", None).await?["required"] == true,
        "Expected fresh server"
    );
    ensure!(
        c.request(
            "setup",
            Some(json!({"key":setup,"owner_hash":digest(&owner)}))
        )
        .await?["created"]
            == true,
        "Owner"
    );
    let keys = issue(
        url.clone(),
        uid(),
        Zeroizing::new(owner.clone()),
        Zeroizing::default(),
        "Desktop".into(),
    )
    .await?;
    let recovery = keys
        .recovery
        .strip_prefix("recovery.")
        .context("Recovery")?;
    for token in [
        keys.access.to_string(),
        format!("my.{}", digest(format!("my/{recovery}"))),
    ] {
        let c = Connection {
            url: url.clone(),
            token,
            device: uid(),
            ..Default::default()
        };
        ensure!(
            c.request("catalog", Some(json!({}))).await?["role"] == "Personal",
            "Personal role"
        );
        ensure!(
            c.request("records", Some(json!([]))).await? == json!([]),
            "Records"
        );
    }
    verify_personal_devices(url, &owner).await
}

async fn verify_personal_devices(url: String, owner: &str) -> Result<()> {
    let mut admin = Connection {
        url: url.clone(),
        device: uid(),
        ..Default::default()
    };
    let reply = admin.request("login", Some(json!({"key":owner}))).await?;
    admin.token = reply["token"].as_str().context("Login")?.into();
    let mut a = Connection {
        url,
        token: format!("my.{}", tero_vault::random()),
        device: uid(),
        ..Default::default()
    };
    let check = async {
        let issued = admin
            .request(
                "key",
                Some(json!({
                    "name":"Tero QA", "auth":a.auth(),
                    "grant":{"role":"Personal","devices":2,"expires":tero_protocol::now()+600}
                })),
            )
            .await?;
        let id = issued["id"].as_str().context("Personal key")?;
        let mut b = Connection {
            device: uid(),
            ..a.clone()
        };
        let checks = async {
            for c in [&a, &b] {
                let info = c.request("catalog", Some(json!({}))).await?;
                ensure!(
                    info["role"] == "Personal"
                        && info["members"] == json!([])
                        && info["hosts"] == json!([]),
                    "Personal scope"
                );
            }
            let third = Connection {
                device: uid(),
                ..a.clone()
            };
            expect_denied(&third).await?;
            use futures_util::StreamExt;
            use tokio::time::{Duration, timeout};
            use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};
            let mut req = b
                .endpoint("changes")?
                .replacen("http", "ws", 1)
                .into_client_request()?;
            req.headers_mut()
                .insert("authorization", format!("Bearer {}", b.auth()).parse()?);
            req.headers_mut().insert("x-tero-device", b.device.parse()?);
            let limit = Duration::from_secs(10);
            let (mut socket, _) = timeout(limit, tokio_tungstenite::connect_async(req)).await??;
            verify_revisions(&mut a, &mut b).await?;
            // Both the initial write and the deletion must reach the other device.
            timeout(limit, async {
                for _ in 0..2 {
                    loop {
                        match socket.next().await.context("Missing change")?? {
                            Message::Ping(_) | Message::Pong(_) => continue,
                            Message::Text(topic) if topic == "refresh" => break,
                            _ => bail!("Unexpected change"),
                        }
                    }
                }
                Ok::<_, anyhow::Error>(())
            })
            .await??;
            admin
                .request("block", Some(json!({"id":id,"device":b.device})))
                .await?;
            timeout(limit, async {
                while let Some(Ok(frame)) = socket.next().await {
                    ensure!(!frame.is_text(), "Blocked device received another change");
                }
                Ok::<_, anyhow::Error>(())
            })
            .await??;
            expect_denied(&b).await?;
            a.request("catalog", Some(json!({}))).await?;
            Ok::<_, anyhow::Error>(())
        }
        .await;
        admin.request("revoke", Some(json!({"id":id}))).await?;
        expect_denied(&a).await?;
        checks
    }
    .await;
    admin.request("logout", Some(json!({}))).await?;
    expect_denied(&admin).await?;
    check
}

async fn expect_denied(c: &Connection) -> Result<()> {
    let err = c
        .request("catalog", Some(json!({})))
        .await
        .err()
        .context("Access still active")?;
    ensure!(
        err.to_string() == "Vault HTTP 401",
        "Expected HTTP 401, got {err}"
    );
    Ok(())
}

async fn verify_revisions(a: &mut Connection, b: &mut Connection) -> Result<()> {
    use tero_vault::Objects;
    let id = "group/qa";
    let initial = Objects::from([(id.into(), json!("Initial"))]);
    let first = a.merge(&initial, vec![], None)?.upload;
    let write = json!(first);
    a.request("records", Some(write.clone())).await?;
    let read = b.request("records", Some(json!([]))).await?;
    ensure!(
        read == write && !read.to_string().contains("Initial"),
        "Encrypted round trip"
    );
    let remote = serde_json::from_value(read)?;
    let delta = b.merge(&Objects::new(), remote, None)?;
    ensure!(delta.pull == initial, "Second device");
    let stale = b
        .request("records", Some(write))
        .await
        .err()
        .context("Stale revision accepted")?;
    ensure!(
        stale.to_string() == "Vault HTTP 409",
        "Expected conflict, got {stale}"
    );
    let local = Objects::from([(id.into(), json!("Second device"))]);
    let deleted = a.merge(&Objects::new(), first, None)?.upload;
    a.request("records", Some(json!(deleted))).await?;
    let incoming: Vec<tero_protocol::Record> =
        serde_json::from_value(b.request("records", Some(json!([]))).await?)?;
    let delta = b.merge(&local, incoming.clone(), None)?;
    ensure!(
        delta.conflicts == [id] && delta.upload.is_empty(),
        "Missing edit/delete conflict"
    );
    let resolved = b.merge(&local, incoming, Some((id, false)))?;
    ensure!(
        resolved.pull.get(id) == Some(&Value::Null) && resolved.conflicts.is_empty(),
        "Resolution"
    );
    Ok(())
}
