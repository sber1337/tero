use super::*;
use serde_json::{Value, json};
use tero_mcp::{invoke, key_id};
use tokio::time::{sleep, timeout};

fn call(key: &str, tool: &str, args: Value) -> tokio::task::JoinHandle<Result<Value>> {
    let key = key.to_owned();
    let tool = tool.to_owned();
    tokio::spawn(async move { invoke(&key, &tool, args).await })
}
async fn pump(app: &mut State, ui: &App, rx: &mut mpsc::Receiver<Event>) -> Result<()> {
    let ev = timeout(Duration::from_secs(5), rx.recv())
        .await?
        .context("closed")?;
    app.handle(ui, ev)?;
    app.service_agents(ui, false);
    Ok(())
}
async fn fixture() -> Result<(State, App, mpsc::Receiver<Event>, String, String)> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let (tx, rx) = mpsc::channel(24);
    let c = Catalog {
        hosts: [1, 2]
            .map(|n| Host {
                id: uid(),
                name: format!("localhost-{n}"),
                addr: "127.0.0.1".into(),
                port: n,
                user: "test".into(),
                ..Host::default()
            })
            .into(),
        ..Catalog::default()
    };
    let mut app = State::new(None, c, tx);
    app.open_mcp(&ui);
    for values in [
        ["one", "0", "0", "0", "0", "1", "0"],
        ["two", "0", "0", "0", "0", "0", "1"],
    ] {
        app.agent_submit(&ui, "agent-add", "", &values.map(String::from))?;
        app.dismiss(&ui);
    }
    let key = |s: &str| {
        app.c
            .agents
            .iter()
            .find(|(_, g)| g.name == s)
            .unwrap()
            .0
            .clone()
    };
    let (a, b) = (key("one"), key("two"));
    sleep(Duration::from_millis(100)).await;
    Ok((app, ui, rx, a, b))
}

#[tokio::test]
async fn scope_queue_and_revocation() -> Result<()> {
    let (mut app, ui, mut rx, a, b) = fixture().await?;
    let first = app.c.hosts[0].id.clone();
    let second = app.c.hosts[1].id.clone();
    let list = call(&a, "servers.list", json!({}));
    pump(&mut app, &ui, &mut rx).await?;
    let result = list.await??;
    assert_eq!(result[0]["id"], first);
    assert_eq!(result.as_array().unwrap().len(), 1);
    let wrong = call(&a, "ssh.execute", json!({"host":second,"command":"no"}));
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(wrong.await??["error"], "Denied");
    let r1 = call(
        &a,
        "ssh.execute",
        json!({"host":first,"command":"private-one"}),
    );
    pump(&mut app, &ui, &mut rx).await?;
    let r2 = call(
        &b,
        "ssh.execute",
        json!({"host":second,"command":"private-two"}),
    );
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(ui.global::<Mcp>().get_pending(), 2);
    assert!(ui.get_message().contains("private-one"));
    app.dismiss(&ui);
    app.service_agents(&ui, false);
    assert_eq!(r1.await??["error"], "Denied");
    assert!(ui.get_message().contains("private-two"));
    app.dismiss(&ui);
    assert_eq!(r2.await??["error"], "Denied");
    app.agent_submit(
        &ui,
        "agent-edit",
        &key_id(&a),
        &["one", "1", "0", "0", "0", "1", "0"].map(String::from),
    )?;
    app.dismiss(&ui);
    let denied = call(
        &a,
        "ssh.execute",
        json!({"host":first,"command":"private-three"}),
    );
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(denied.await??["error"], "Denied");
    app.agent_submit(&ui, "agent-revoke", &key_id(&a), &[])?;
    sleep(Duration::from_millis(50)).await;
    assert!(invoke(&a, "servers.list", json!({})).await.is_err());
    let last = call(&b, "servers.list", json!({}));
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(last.await??[0]["id"], second);
    let audit = app.c.audit.join("");
    assert!(!audit.contains("private-") && !audit.contains(&a) && !audit.contains(&b));
    assert!(app.c.portable().agents.is_empty() && app.c.portable().audit.is_empty());
    let m = ui.global::<Mcp>();
    assert_eq!(m.get_errors(), "4");
    app.act(&ui, "agent-failures", "")?;
    assert_eq!(m.get_activity().row_count(), 4);
    app.act(&ui, "agent-filter", &key_id(&b))?;
    assert_eq!(m.get_activity().row_count(), 1);
    app.act(&ui, "agent-search", "SSH.EXECUTE")?;
    app.act(&ui, "agent-detail", "0")?;
    assert!(ui.get_message().contains(&key_id(&b)[..8]));
    assert!(!ui.get_message().contains("private-") && !ui.get_message().contains(&b));
    app.dismiss(&ui);
    app.c.prefs.mask = true;
    app.act(&ui, "agent-search", "localhost-2")?;
    assert_eq!(m.get_activity().row_count(), 0);
    app.act(&ui, "agent-search", &key_id(&b)[..8])?;
    assert_eq!(m.get_activity().row_count(), 1);
    app.act(&ui, "agent-failures", "")?;
    assert_eq!(m.get_activity().row_count(), 2);
    app.act(&ui, "settings", "")?;
    app.act(&ui, "agents", "")?;
    assert!(ui.get_mcp_active() && !ui.get_prefs_active());
    app.act(&ui, "agent-close", "")?;
    assert!(!ui.get_mcp_active() && ui.get_prefs_active());
    Ok(())
}
#[tokio::test]
async fn local_server_settings() -> Result<()> {
    let (mut app, ui, _rx, key, _) = fixture().await?;
    let allocate = || std::net::TcpListener::bind(("127.0.0.1", 0));
    let occupied = allocate()?;
    let port = allocate()?.local_addr()?.port();
    let options = |port: u16, limit: usize| {
        [
            port.to_string(),
            limit.to_string(),
            "60".into(),
            "0".into(),
            "0".into(),
        ]
    };
    assert!(
        app.agent_submit(&ui, "agent-settings", "", &options(port, 0))
            .is_err()
    );
    app.agent_submit(&ui, "agent-settings", "", &options(port, 2))?;
    assert!(!ui.global::<Mcp>().get_stdio());
    sleep(Duration::from_millis(40)).await;
    assert!(invoke(&key, "servers.list", json!({})).await.is_err());
    assert!(!ui.global::<Mcp>().get_online());
    app.act(&ui, "agent-server", "")?;
    assert!(ui.global::<Mcp>().get_online());
    assert_eq!(ui.global::<Mcp>().get_running(), "0 / 2");
    assert!(
        app.agent_submit(
            &ui,
            "agent-settings",
            "",
            &options(occupied.local_addr()?.port(), 1)
        )
        .is_err()
    );
    assert_eq!(app.c.mcp.port, port);
    assert_eq!(app.c.mcp.parallel, 2);
    assert!(
        tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .is_ok()
    );
    app.act(&ui, "agent-server", "")?;
    assert!(!ui.global::<Mcp>().get_online());
    Ok(())
}

#[tokio::test]
#[ignore = "Run via tests/loopback.py"]
async fn concurrent_agent_commands() -> Result<()> {
    let (mut app, ui, mut rx, a, b) = fixture().await?;
    let ports = std::env::var("TERO_TEST_PORTS")?;
    for (h, p) in app.c.hosts.iter_mut().zip(ports.split(',')) {
        h.addr = "127.0.0.1".into();
        h.port = p.parse()?;
        h.user = "test".into();
        h.secret = "local-fixture".into();
        app.c
            .pins
            .insert(h.endpoint(), std::env::var("TERO_TEST_KEY")?);
    }
    let r1 = call(
        &a,
        "ssh.execute",
        json!({"host":app.c.hosts[0].id,"command":"echo ok"}),
    );
    app.c.mcp.port = std::net::TcpListener::bind(("127.0.0.1", 0))?
        .local_addr()?
        .port();
    app.act(&ui, "agent-server", "")?;
    let port = app.c.mcp.port;
    let payload = json!({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{
        "name":"ssh.execute","arguments":{"host":app.c.hosts[1].id,"command":"echo ok"}
    }})
    .to_string();
    let r2 = tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut connection = tokio::net::TcpStream::connect(("127.0.0.1", port)).await?;
        let req = format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {b}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
            payload.len()
        );
        connection.write_all(req.as_bytes()).await?;
        let mut response = String::new();
        timeout(
            Duration::from_secs(8),
            connection.read_to_string(&mut response),
        )
        .await??;
        Ok::<_, anyhow::Error>(response)
    });
    for _ in 0..2 {
        pump(&mut app, &ui, &mut rx).await?
    }
    for _ in 0..2 {
        assert_eq!(app.dialog.kind, "agent-confirm");
        app.submit(&ui)?;
        app.service_agents(&ui, false);
    }
    assert_eq!(ui.global::<Mcp>().get_running(), "2 / 4");
    for _ in 0..2 {
        pump(&mut app, &ui, &mut rx).await?
    }
    assert_eq!(r1.await??["output"], "ok\n");
    let response = r2.await??;
    assert!(
        response.starts_with("HTTP/1.1 200")
            && response.contains("output")
            && response.contains("ok"),
        "{response}"
    );
    assert_eq!(app.c.audit.len(), 2);
    assert_eq!(
        app.c
            .audit
            .iter()
            .filter(|v| v.contains(r#""http":true"#))
            .count(),
        1
    );
    assert_eq!(ui.global::<Mcp>().get_running(), "0 / 4");
    Ok(())
}

#[tokio::test]
async fn scoped_lua_and_plugins_over_stdio_pipe() -> Result<()> {
    let (mut app, ui, mut rx, a, b) = fixture().await?;
    macro_rules! invoke_tool {
        ($key:expr,$tool:expr,$args:expr,$approve:expr) => {{
            let pending = call($key, $tool, $args);
            pump(&mut app, &ui, &mut rx).await?;
            if $approve {
                assert_eq!(app.dialog.kind, "agent-confirm", "{}", $tool);
                app.approve_agent(&ui)?;
            } else {
                assert_ne!(app.dialog.kind, "agent-confirm", "{}", $tool);
            }
            timeout(Duration::from_secs(3), pending).await???
        }};
    }
    let doc = invoke_tool!(&a, "docs.read", json!({"id":"plugins"}), false);
    assert!(doc["text"].as_str().unwrap().contains("plugins.validate"));
    assert_eq!(
        invoke_tool!(&a, "docs.read", json!({"id":"../private"}), false)["error"],
        "Denied"
    );
    assert_eq!(
        invoke_tool!(&a, "lua.read", json!({}), false)["error"],
        "Denied"
    );
    assert_eq!(
        invoke_tool!(&a, "plugins.list", json!({}), false)["error"],
        "Denied"
    );
    app.agent_submit(
        &ui,
        "agent-edit",
        &key_id(&a),
        &["one", "1", "1", "1", "0", "0", "0"].map(String::from),
    )?;
    app.dismiss(&ui);
    let status = invoke_tool!(&a, "access.inspect", json!({}), false);
    assert_eq!(status["hosts"], 0);
    assert_eq!(status["plugins"], true);
    let sample = invoke_tool!(&a, "docs.read", json!({"id":"crimson"}), false);
    assert_eq!(sample["text"], plugins::EXAMPLE);
    let result = invoke_tool!(
        &a,
        "plugins.validate",
        json!({"source":plugins::EXAMPLE}),
        false
    );
    assert_eq!(result["valid"], true);
    assert_eq!(result["id"], "crimson");
    let keys = invoke_tool!(&a, "docs.read", json!({"id":"windows-keys"}), false);
    assert_eq!(keys["text"], plugins::WINDOWS);
    let result = invoke_tool!(
        &a,
        "plugins.validate",
        json!({"source":plugins::WINDOWS}),
        false
    );
    assert_eq!(result["valid"], true);
    assert!(result["summary"].as_str().unwrap().contains("Ctrl+C"));
    assert!(app.c.plugin_layers.is_empty());
    let src = "return {id='review',title='Review',steps={'grid','zoom-in'}}";
    let args = json!({"source":src,"revision":"new"});
    assert_eq!(
        invoke_tool!(&a, "plugins.validate", args.clone(), false)["valid"],
        true
    );
    assert_eq!(
        invoke_tool!(&a, "plugins.install", args.clone(), false)["error"],
        "Denied"
    );
    let profile = invoke_tool!(&a, "lua.read", json!({}), true);
    assert_eq!(profile["example"], true);
    let lua =
        json!({"source":"return { size=19, workspace={gap=7} }","revision":profile["revision"]});
    assert_eq!(
        invoke_tool!(&a, "lua.apply", lua.clone(), false)["error"],
        "Denied"
    );
    app.agent_submit(
        &ui,
        "agent-edit",
        &key_id(&a),
        &["one", "0", "1", "1", "0", "0", "0"].map(String::from),
    )?;
    app.dismiss(&ui);
    assert_eq!(
        invoke_tool!(
            &a,
            "lua.validate",
            json!({"source":"return {size=1000}"}),
            false
        )["valid"],
        false
    );
    let result = invoke_tool!(&a, "lua.apply", lua.clone(), true);
    assert_eq!(result["applied"], true);
    assert_eq!(ui.get_pt(), 19);
    assert_eq!(profile::active_source(&app.c.prefs)?, lua["source"]);
    assert!(invoke_tool!(&a, "lua.apply", lua, false)["error"].is_string());
    let proposal = call(&a, "plugins.install", args.clone());
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(app.dialog.kind, "agent-confirm");
    app.dismiss(&ui);
    assert_eq!(proposal.await??["error"], "Denied");
    assert!(app.c.plugins.is_empty());
    let result = invoke_tool!(&a, "plugins.install", args.clone(), true);
    assert_eq!(result["installed"], true);
    assert!(app.c.portable().plugins.is_empty());
    assert_eq!(
        invoke_tool!(&b, "plugins.list", json!({}), false)["error"],
        "Denied"
    );
    assert!(invoke_tool!(&a, "plugins.install", args, false)["error"].is_string());
    let read = invoke_tool!(&a, "plugins.read", json!({"id":"review"}), true);
    assert_eq!(read["source"], src);
    let remove = json!({"id":"review","revision":read["revision"]});
    assert_eq!(
        invoke_tool!(&a, "plugins.remove", remove, true)["installed"],
        false
    );
    assert!(app.c.plugins.is_empty());
    assert!(!app.c.audit.join("").contains("zoom-in"));
    let pending = call(
        &a,
        "plugins.install",
        json!({"source":src,"revision":"new"}),
    );
    pump(&mut app, &ui, &mut rx).await?;
    app.agent_submit(&ui, "agent-revoke", &key_id(&a), &[])?;
    // Revoking a grant also closes its pipe. Either a denial or EOF is expected.
    if let Ok(reply) = pending.await? {
        assert_eq!(reply["error"], "Denied");
    }
    assert!(app.approve_agent(&ui).is_err());
    assert!(!app.c.agents.contains_key(&a));
    assert!(app.c.plugins.is_empty());
    Ok(())
}

#[tokio::test]
async fn selection_requires_host_permission_and_unchanged_text() -> Result<()> {
    let (mut app, ui, mut rx, a, b) = fixture().await?;
    let id = app.c.hosts[0].id.clone();
    app.connect(&ui, &id, false)?;
    app.tabs[0].task.abort();
    let tid = app.tabs[0].id.clone();
    let screen = &mut app.tabs[0].screen;
    screen.feed(b"highlight other");
    screen.mouse(0, 0, 0);
    screen.mouse(1, 8, 0);
    assert_eq!(screen.selected(), "highlight");
    let args = json!({"host":id,"session":tid});
    app.c.agents.get_mut(&b).unwrap().selection = true;
    for key in [&a, &b] {
        let blocked = call(key, "terminal.selection", args.clone());
        pump(&mut app, &ui, &mut rx).await?;
        assert_eq!(blocked.await??["error"], "Denied");
    }
    app.c.agents.get_mut(&a).unwrap().selection = true;
    let selected = call(&a, "terminal.selection", args.clone());
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(app.dialog.kind, "agent-confirm");
    app.approve_agent(&ui)?;
    assert_eq!(selected.await??, json!({"text":"highlight"}));
    let stale = call(&a, "terminal.selection", args);
    pump(&mut app, &ui, &mut rx).await?;
    app.tabs[0].screen.mouse(1, 14, 0);
    app.approve_agent(&ui)?;
    assert_eq!(stale.await??["error"], "Denied");
    assert!(!app.c.audit.join("").contains("highlight"));
    Ok(())
}

#[tokio::test]
async fn create_local_plugin_and_run_only_on_click() -> Result<()> {
    let (mut app, ui, _rx, _, _) = fixture().await?;
    app.act(&ui, "agent-close", "")?;
    let host = app.c.hosts[0].id.clone();
    app.connect(&ui, &host, false)?;
    app.tabs[0].task.abort();
    app.act(&ui, "split-default", "")?;
    app.tabs[1].task.abort();
    let focused = ui.get_focused();
    let size = ui.get_pt();
    app.act(&ui, "plugin-edit", "")?;
    app.dialog.values[0] =
        "return {id='demo', title='Demo', steps={'columns','next','zoom-in'}}".into();
    app.act(&ui, "submit", "")?;
    assert_eq!(app.dialog.kind, "plugin-view");
    assert_eq!(ui.get_focused(), focused);
    assert_eq!(ui.get_pt(), size);
    app.act(&ui, "plugin-run", "demo")?;
    assert_ne!(ui.get_focused(), focused);
    assert_eq!(ui.get_pt(), size + 1);
    app.act(&ui, "plugin-delete", "demo")?;
    app.act(&ui, "submit", "")?;
    assert!(app.c.plugins.is_empty());
    Ok(())
}
