use anyhow::Result;
use std::collections::BTreeMap;
use tero_core::Host;
use tero_ssh::{ChangedKey, Session, Unknown};
#[tokio::test]
#[ignore = "Run through tests/loopback.py"]
async fn loopback() -> Result<()> {
    tokio::time::timeout(std::time::Duration::from_secs(30), check()).await?
}
async fn check() -> Result<()> {
    let ports = std::env::var("TERO_TEST_PORTS")?
        .split(',')
        .map(|s| s.parse::<u16>().unwrap())
        .collect::<Vec<_>>();
    let key = std::env::var("TERO_TEST_KEY")?;
    let mut hosts = ports[..2]
        .iter()
        .map(|&port| Host {
            port,
            addr: "127.0.0.1".into(),
            user: "test".into(),
            secret: "local-fixture".into(),
            name: "loopback".into(),
            ..Host::default()
        })
        .collect::<Vec<_>>();
    let mut pins = BTreeMap::new();
    let err = Session::connect(&hosts, &pins, false).await.err().unwrap();
    assert!(err.is::<Unknown>(), "{err:#}");
    assert_eq!(err.downcast_ref::<Unknown>().unwrap().1, key);
    for (hop, h) in hosts.iter().enumerate() {
        pins.insert(h.endpoint(), "changed".into());
        let err = Session::connect(&hosts, &pins, false).await.err().unwrap();
        let change = err.downcast::<ChangedKey>()?;
        assert_eq!(change.hop, hop);
        assert_eq!(change.endpoint, h.endpoint());
        assert_eq!(change.algorithm, "ssh-ed25519");
        assert_eq!(change.expected, "changed");
        assert_eq!(change.received, key);
        pins.insert(h.endpoint(), key.clone());
    }
    let mut verified = BTreeMap::new();
    let approve = |event| {
        if let tero_ssh::Progress::Trust {
            fingerprint, reply, ..
        } = event
        {
            assert_eq!(fingerprint, key);
            reply.send(true).unwrap();
        }
    };
    let confirmed = Session::open(&hosts, &mut verified, true, Some(&approve)).await?;
    assert_eq!(verified, pins);
    assert_eq!(confirmed.exec("echo ok", 5).await?.trim(), "ok");
    let refuse = |event| {
        if let tero_ssh::Progress::Trust { reply, .. } = event {
            reply.send(false).unwrap();
        }
    };
    let mut refused = BTreeMap::new();
    assert!(
        Session::open(&hosts, &mut refused, true, Some(&refuse))
            .await
            .is_err()
    );
    assert!(refused.is_empty());
    eprintln!("route");
    let session = Session::connect(&hosts, &pins, true).await?;
    assert_eq!(session.exec("echo ok", 5).await?.trim(), "ok");
    eprintln!("shell");
    let mut shell = session.shell(80, 24).await?;
    assert!(matches!(
        shell.wait().await,
        Some(tero_ssh::Message::Data { .. })
    ));
    shell.window_change(110, 35, 0, 0).await?;
    eprintln!("sftp");
    let files = session.sftp().await?;
    eprintln!("write");
    files.write("test.txt", b"hello").await?;
    assert_eq!(files.read("test.txt").await?, b"hello");
    files.rename("test.txt", "new.txt").await?;
    files.remove_file("new.txt").await?;
    for kind in ["socks5", "http"] {
        eprintln!("{kind}");
        hosts[0].proxy = format!("{kind}://127.0.0.1:{}", ports[2]);
        let session = Session::connect(&hosts[..1], &pins, false).await?;
        assert_eq!(session.exec("echo ok", 5).await?.trim(), "ok")
    }
    hosts[0].proxy.clear();
    let path = std::env::var("TERO_TEST_FILE")?;
    tero_ssh::generate(std::path::Path::new(&path), "loopback-test")?;
    hosts[0].key = path;
    hosts[0].secret = "loopback-test".into();
    let listeners = (0..3)
        .map(|_| std::net::TcpListener::bind("127.0.0.1:0").unwrap())
        .collect::<Vec<_>>();
    let ports_local = listeners
        .iter()
        .map(|l| l.local_addr().unwrap().port())
        .collect::<Vec<_>>();
    drop(listeners);
    hosts[0].tunnels = format!(
        "L {} 127.0.0.1:{}\nD {}\nR {} 127.0.0.1:{}",
        ports_local[0], ports[1], ports_local[1], ports_local[2], ports[1]
    );
    let relay = Session::connect(&hosts[..1], &pins, true).await?;
    use tokio::io::AsyncReadExt;
    for port in [ports_local[0], ports_local[2]] {
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port)).await?;
        let mut banner = [0; 4];
        s.read_exact(&mut banner).await?;
        assert_eq!(&banner, b"SSH-");
    }
    let mut socks = tokio_socks::tcp::Socks5Stream::connect(
        ("127.0.0.1", ports_local[1]),
        ("127.0.0.1", ports[1]),
    )
    .await?;
    let mut banner = [0; 4];
    socks.read_exact(&mut banner).await?;
    assert_eq!(&banner, b"SSH-");
    drop(relay);
    hosts[0].secret = "wrong".into();
    assert!(Session::connect(&hosts[..1], &pins, false).await.is_err());
    Ok(())
}
