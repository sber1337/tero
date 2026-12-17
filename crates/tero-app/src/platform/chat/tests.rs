use super::*;
use tokio::io::AsyncReadExt;

#[tokio::test]
async fn openai_settings_survive_owner_setup_and_reopening_the_catalog() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("tero.db");
    let key = tero_vault::random();
    let owner = tero_storage::VaultOwner {
        url: "https://vault.example.org".into(),
        key: tero_vault::random(),
        ready: true,
    };
    {
        let ui = App::new()?;
        let (tx, _rx) = mpsc::channel(16);
        let mut app = State::new(Some(Store::open(&path)?), Catalog::default(), tx);
        app.act(&ui, "hub-ai", "")?;
        app.act(&ui, "hub-settings", "")?;
        app.act(&ui, "hub-provider", "OpenAI")?;
        let p = ui.global::<Platform>();
        p.set_api_key(key.as_str().into());
        app.act(&ui, "hub-save", "")?;
        assert!(p.get_api_key().is_empty());
        app.act(&ui, "hub-settings", "")?;
        app.act(&ui, "hub-provider", "Anthropic")?;
        assert!(p.get_api_key().is_empty());
        app.act(&ui, "hub-provider", "OpenAI")?;
        assert!(p.get_api_key().as_str() == key);
        app.act(&ui, "hub-save", "")?;
        assert!(p.get_api_key().is_empty());
        Store::open(&path)?.save_vault_owner(&tero_protocol::digest(&owner.url), &owner)?;
    }
    let db = Store::open(&path)?;
    let catalog = db.load()?.context("Catalog missing")?;
    let saved = &Hub::load(&catalog).saved;
    assert!(saved.ai.provider == "OpenAI" && saved.ai.key == key);
    assert!(
        db.vault_owner(None)?
            .is_some_and(|v| v.ready && v.key == owner.key)
    );
    assert!(catalog.portable().local_platform.is_null());
    let raw = std::fs::read(path)?;
    for secret in [key, owner.key] {
        assert!(!raw.windows(secret.len()).any(|s| s == secret.as_bytes()));
    }
    Ok(())
}

#[tokio::test]
async fn vault_ssh_resumes_only_after_the_right_room_is_ready() -> Result<()> {
    use futures_util::SinkExt;
    let (cfg, requests) = mock(vec![
        json!({"operation":"open","value":""}),
        json!("Connected"),
    ])
    .await?;
    let (mut app, ui, mut rx) = fixture(cfg, false)?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    app.hub.saved.vaults.push(Connection {
        url: format!("http://{}", listener.local_addr()?),
        token: "fixture".into(),
        device: "test".into(),
        ..Default::default()
    });
    app.hub.remote = json!({"hosts":[{"id":"test","name":"Server","rights":["ai","ssh"]}]});
    app.act(&ui, "hub-team-target", "test")?;
    app.act(&ui, "hub-mode", "Ask")?;
    let p = ui.global::<Platform>();
    p.set_prompt("Open SSH".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    app.act(&ui, "hub-allow", "")?;
    assert!(p.get_busy() && p.get_opening());
    app.hub_update(
        &ui,
        Update::Socket("stale".into(), Frame::Room { id: "wrong".into() }),
    )?;
    app.hub_tick(&ui);
    assert!(p.get_busy() && p.get_opening() && p.get_room().is_empty());
    let (stream, _) = tokio::time::timeout(Duration::from_secs(3), listener.accept()).await??;
    let mut socket = tokio_tungstenite::accept_async(stream).await?;
    socket
        .send(tokio_tungstenite::tungstenite::Message::Text(
            serde_json::to_string(&Frame::Room { id: "ready".into() })?.into(),
        ))
        .await?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(p.get_room(), "ready");
    assert_eq!(p.get_page(), "AI");
    assert_eq!(p.get_mode(), "Ask");
    assert_eq!(requests.await??.len(), 2);
    assert_eq!(
        app.hub.saved.chats[0].turns.last().unwrap().text,
        "Connected"
    );
    Ok(())
}

#[cfg(feature = "live-ai-tests")]
#[tokio::test]
#[ignore = "tests/loopback.py, an explicitly selected model and a fixed public DuckDuckGo documentation query"]
async fn local_agent_completes_after_approval() -> Result<()> {
    let cfg = live_question_model()?;
    let (mut app, ui, mut rx) = fixture(cfg, true)?;
    let p = ui.global::<Platform>();
    app.act(&ui, "hub-mode", "Ask")?;
    p.set_prompt("Open a new SSH tab using operation open. Stop after success.".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(p.get_review_kind(), "open");
    app.act(&ui, "hub-allow", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert!(
        app.hub.pending.is_none(),
        "Unexpected extra action after open"
    );
    assert_eq!(app.tabs.len(), 1);
    assert!(app.tabs[0].link.is_some());
    assert_eq!(
        app.hub.saved.chats[0]
            .turns
            .iter()
            .filter(|t| t.role == "ok")
            .count(),
        1
    );
    assert!(
        !app.hub.saved.chats[0]
            .turns
            .last()
            .unwrap()
            .text
            .trim()
            .is_empty()
    );
    // The test SSH endpoint acknowledges commands without executing them.
    for (mode, op, prompt) in [
        (
            "Full Access",
            "exec",
            "Run operation exec with value pwd once. Then answer with the result.",
        ),
        (
            "Read Only",
            "logs",
            "Use operation logs with value journal once. Then summarize.",
        ),
        (
            "Read Only",
            "metrics",
            "Use operation metrics once. Then summarize.",
        ),
    ] {
        app.act(&ui, "hub-new", "")?;
        app.act(&ui, "hub-mode", mode)?;
        if mode == "Full Access" {
            app.act(&ui, "hub-allow", "")?
        }
        p.set_prompt(prompt.into());
        app.act(&ui, "hub-send", "")?;
        pump(&mut app, &ui, &mut rx).await?;
        let turns = &app.hub.saved.chats[app.hub.chat].turns;
        assert!(
            turns
                .last()
                .is_some_and(|t| t.role == "assistant" && !t.text.trim().is_empty()),
            "{op} missing final text"
        );
        let actions = turns
            .iter()
            .filter_map(|t| {
                t.action
                    .as_ref()
                    .map(|a| (a.operation.as_str(), t.role.as_str()))
            })
            .collect::<Vec<_>>();
        assert_eq!(actions, [(op, "ok")]);
    }
    app.act(&ui, "hub-new", "")?;
    app.act(&ui, "hub-web", "")?;
    p.set_prompt("systemctl status man page".into());
    app.act(&ui, "hub-send", "")?;
    assert_eq!(p.get_review(), "systemctl status man page");
    app.act(&ui, "hub-allow", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    if p.get_server_fault() && app.hub.pending.is_some() {
        assert!(p.get_review().ends_with("systemctl status man page"));
        app.act(&ui, "hub-allow", "")?;
        pump(&mut app, &ui, &mut rx).await?;
    }
    let turns = &app.hub.saved.chats[app.hub.chat].turns;
    let hits = turns
        .iter()
        .find(|t| t.action.as_ref().is_some_and(|a| a.operation == "search"))
        .context("Missing search action")?;
    assert_eq!(hits.role, "ok", "The search service did not return results");
    assert!(hits.text.contains("https://") && hits.text.to_lowercase().contains("systemctl"));
    assert!(
        turns
            .last()
            .is_some_and(|t| t.role == "assistant" && t.text.to_lowercase().contains("systemctl"))
    );
    Ok(())
}

fn fixture(cfg: Config, loopback: bool) -> Result<(State, App, mpsc::Receiver<Event>)> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    ui.window().set_size(slint::LogicalSize::new(1080., 640.));
    let (tx, rx) = mpsc::channel(128);
    let mut host = Host {
        id: "demo".into(),
        addr: "127.0.0.1".into(),
        name: "Demo".into(),
        user: "test".into(),
        ..Default::default()
    };
    let mut catalog = Catalog::default();
    if loopback {
        host.port = std::env::var("TERO_TEST_PORTS")?
            .split(',')
            .next()
            .unwrap()
            .parse()?;
        host.secret = "local-fixture".into();
        catalog
            .pins
            .insert(host.endpoint(), std::env::var("TERO_TEST_KEY")?);
    }
    catalog.hosts.push(host);
    let mut app = State::new(None, catalog, tx);
    app.hub.saved.ai = cfg;
    ui.set_chosen("demo".into());
    app.act(&ui, "hub-ai", "")?;
    Ok((app, ui, rx))
}
async fn pump(app: &mut State, ui: &App, rx: &mut mpsc::Receiver<Event>) -> Result<()> {
    tokio::time::timeout(Duration::from_secs(90), async {
        while ui.global::<Platform>().get_busy() {
            app.hub_tick(ui);
            if !ui.global::<Platform>().get_busy() {
                break;
            }
            if let Ok(event) = tokio::time::timeout(Duration::from_millis(50), rx.recv()).await {
                app.handle(ui, event.context("Events closed")?)?;
            }
        }
        Ok(())
    })
    .await?
}
async fn mock(replies: Vec<Value>) -> Result<(Config, JoinHandle<Result<Vec<Value>>>)> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let cfg = Config {
        url: format!("http://{}/v1", listener.local_addr()?),
        provider: "Custom".into(),
        model: "test".into(),
        ..Default::default()
    };
    let task = tokio::spawn(async move {
        let mut requests = vec![];
        for reply in replies {
            // A reviewed SSH action can take the full 30 s before the next request.
            let (mut client, _) =
                tokio::time::timeout(Duration::from_secs(60), listener.accept()).await??;
            let mut buf = Vec::new();
            while !buf.ends_with(b"\r\n\r\n") {
                ensure!(buf.len() < 8192, "header too large");
                buf.push(client.read_u8().await?)
            }
            let length = std::str::from_utf8(&buf)?
                .lines()
                .filter_map(|s| s.split_once(':'))
                .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                .context("size")?
                .1
                .trim()
                .parse::<usize>()?;
            ensure!(length < 1048576, "size");
            buf.resize(length, 0);
            client.read_exact(&mut buf).await?;
            requests.push(serde_json::from_slice(&buf)?);
            let delta = if let Some(raw) = reply.get("malformed_arguments") {
                json!({"tool_calls":[{"index":0,"function":{"name":"server","arguments":raw}}]})
            } else if reply.is_string() {
                json!({"content":reply})
            } else {
                json!({"tool_calls":[{"index":0,"function":{"name":"server","arguments":reply.to_string()}}]})
            };
            let event = json!({"choices":[{"delta":delta,"finish_reason":if reply.is_string(){"stop"}else{"tool_calls"}}]});
            client.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {event}\n\ndata: [DONE]\n\n").as_bytes()).await?;
        }
        Ok(requests)
    });
    Ok((cfg, task))
}
#[tokio::test]
async fn web_requests_are_independent_of_ssh_grants_and_cannot_be_replayed() -> Result<()> {
    let (mut app, ui, _rx) = fixture(Config::default(), false)?;
    let p = ui.global::<Platform>();
    app.act(&ui, "hub-web", "")?;
    p.set_prompt("token=fixture".into());
    assert!(app.act(&ui, "hub-send", "").is_err());
    assert!(app.hub.saved.chats[0].turns.is_empty());
    p.set_prompt("systemctl manual".into());
    app.act(&ui, "hub-send", "")?;
    assert_eq!(p.get_review(), "systemctl manual");
    assert_eq!(p.get_review_kind(), "search");
    assert!(!p.get_busy() && app.hub.work.is_none());
    app.act(&ui, "hub-deny", "")?;
    assert!(app.act(&ui, "hub-allow", "").is_err());
    assert_eq!(app.hub.saved.chats[0].turns.last().unwrap().role, "denied");
    app.act(&ui, "hub-mode", "Full Access")?;
    app.act(&ui, "hub-allow", "")?;
    app.dispatch_tool(
        &ui,
        Action {
            operation: "search".into(),
            value: "public docs".into(),
        },
        false,
    )?;
    assert_eq!(p.get_review(), "public docs");
    app.act(&ui, "hub-mode", "Chat")?;
    assert!(p.get_review().is_empty() && app.hub.work.is_none());
    assert!(app.act(&ui, "hub-allow", "").is_err());
    assert!(
        app.dispatch_tool(
            &ui,
            Action {
                operation: "open".into(),
                value: String::new()
            },
            true
        )
        .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn unavailable_search_reports_failure_without_retry_or_leaking_transport_details()
-> Result<()> {
    let (cfg, requests) = mock(vec![json!("Search failed.")]).await?;
    let (mut app, ui, mut rx) = fixture(cfg, false)?;
    app.act(&ui, "hub-mode", "Ask")?;
    app.hub.active = Some(Action {
        operation: "search".into(),
        value: "systemctl documentation".into(),
    });
    // Both approved providers failed. Never expose raw transport errors to the model.
    ui.global::<Platform>().set_server_fault(true);
    app.tool_done(&ui, Err(anyhow::anyhow!("private transport detail")))?;
    pump(&mut app, &ui, &mut rx).await?;
    let req = requests.await??;
    assert_eq!(req.len(), 1);
    assert!(req[0].get("tools").is_none());
    assert!(!req[0].to_string().contains("private transport detail"));
    let turns = &app.hub.saved.chats[0].turns;
    assert_eq!(turns[0].role, "failed");
    assert!(turns[0].text.contains("No sources"));
    assert_eq!(turns[1].text, "Search failed.");
    assert!(app.hub.pending.is_none());
    Ok(())
}

#[tokio::test]
async fn action_limit_still_allows_the_summary_and_resets_on_the_next_prompt() -> Result<()> {
    let (cfg, requests) = mock(vec![json!("Summary."), json!("Ready.")]).await?;
    let (mut app, ui, mut rx) = fixture(cfg, false)?;
    app.act(&ui, "hub-mode", "Ask")?;
    app.hub.steps = 12;
    app.hub.active = Some(Action {
        operation: "metrics".into(),
        value: String::new(),
    });
    app.tool_done(&ui, Ok(Outcome::Text("Sample".into())))?;
    pump(&mut app, &ui, &mut rx).await?;
    let p = ui.global::<Platform>();
    assert!(app.allowed_tools(&p).operations().is_empty());
    p.set_prompt("New task".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    let req = requests.await??;
    assert!(req[0].get("tools").is_none());
    assert!(req[1].get("tools").is_some());
    assert_eq!(app.hub.steps, 0);
    Ok(())
}

#[tokio::test]
async fn failed_session_gives_one_final_reply_and_no_more_tools() -> Result<()> {
    let (cfg, requests) = mock(vec![json!("Could not connect.")]).await?;
    let (mut app, ui, mut rx) = fixture(cfg, false)?;
    app.act(&ui, "hub-mode", "Ask")?;
    app.hub.terminal = "closed".into();
    app.hub.opening = Some(Instant::now());
    app.hub.active = Some(Action {
        operation: "open".into(),
        ..Default::default()
    });
    app.hub_tick(&ui);
    pump(&mut app, &ui, &mut rx).await?;
    let req = requests.await??;
    assert!(req[0].get("tools").is_none());
    assert_eq!(app.hub.saved.chats[0].turns[0].role, "failed");
    assert!(app.hub.opening.is_none());
    Ok(())
}

#[tokio::test]
async fn vault_requires_both_ai_and_operation_rights_and_revocation_stops_late_room() -> Result<()>
{
    let (mut app, ui, _rx) = fixture(Config::default(), false)?;
    app.hub.remote = json!({"hosts":[{"id":"test","name":"Server","rights":["ai","monitor"]}]});
    app.act(&ui, "hub-team-target", "test")?;
    app.act(&ui, "hub-mode", "Ask")?;
    let p = ui.global::<Platform>();
    let tools = app.allowed_tools(&p);
    assert!(tools.metrics && !tools.logs && !tools.open && !tools.exec && !tools.edit);
    assert!(
        app.dispatch_tool(
            &ui,
            Action {
                operation: "open".into(),
                ..Default::default()
            },
            true
        )
        .is_err()
    );
    app.hub.active = Some(Action {
        operation: "open".into(),
        ..Default::default()
    });
    app.hub.opening = Some(Instant::now());
    let n = app.hub.generation;
    app.act(&ui, "hub-mode", "Chat")?;
    app.hub_tick(&ui);
    app.hub_update(&ui, Update::Tool(n, Ok(Outcome::Text("late".into()))))?;
    assert!(app.hub.saved.chats[0].turns.is_empty() && app.hub.opening.is_none() && !p.get_busy());
    Ok(())
}

#[tokio::test]
#[ignore = "uses tests/loopback.py with a disposable SSH host"]
async fn approved_open_exec_edit_verify_and_restore() -> Result<()> {
    let path =
        std::path::PathBuf::from(std::env::var("TERO_TEST_FILE")?).with_file_name("test-agent.txt");
    std::fs::write(&path, "before")?;
    let (cfg,requests)=mock(vec![
        json!({"operation":"open","value":""}),
        json!({"operation":"exec","value":"pwd"}),
        json!({"operation":"edit","value":json!({"path":"/test-agent.txt","content":"after"}).to_string()}),
        json!({"operation":"metrics","value":""}),
        json!("Done"),
    ]).await?;
    let (mut app, ui, mut rx) = fixture(cfg, true)?;
    let p = ui.global::<Platform>();
    app.act(&ui, "hub-mode", "Ask")?;
    p.set_prompt("Open SSH, run pwd, edit the test file and check metrics".into());
    app.act(&ui, "hub-send", "")?;
    for op in ["open", "exec", "edit", "apply", "metrics"] {
        pump(&mut app, &ui, &mut rx).await?;
        assert_eq!(p.get_review_kind(), op);
        assert_eq!(p.get_mode(), "Ask");
        assert_eq!(p.get_page(), "AI");
        if op == "apply" {
            assert!(p.get_review().contains("− before") && p.get_review().contains("+ after"))
        }
        app.act(&ui, "hub-allow", "")?;
        assert!(p.get_review().is_empty());
    }
    pump(&mut app, &ui, &mut rx).await?;
    let calls = requests.await??;
    assert_eq!(calls.len(), 5);
    for (n, v) in calls.iter().enumerate() {
        let messages = v["messages"].as_array().unwrap();
        assert_eq!(messages.iter().filter(|m| m["role"] == "tool").count(), n);
        if n > 0 {
            assert!(
                !v["tools"][0]["function"]["parameters"]["properties"]["operation"]["enum"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("open"))
            )
        }
    }
    assert_eq!(app.tabs.len(), 1);
    assert_eq!(std::fs::read_to_string(&path)?, "after");
    assert_eq!(app.hub.saved.chats[0].turns.last().unwrap().text, "Done");
    assert_eq!(p.get_messages().row_count(), 6);
    assert!(p.get_undo());
    app.act(&ui, "hub-undo", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(std::fs::read_to_string(path)?, "before");
    assert!(!p.get_undo());
    Ok(())
}

#[tokio::test]
async fn edit_and_retry_fork_at_the_prompt_without_replaying_access() -> Result<()> {
    let (config, server) = mock(vec![
        json!("first reply"),
        json!("discarded reply"),
        json!("edited reply"),
        json!("new reply"),
    ])
    .await?;
    let (mut app, ui, mut rx) = fixture(config, false)?;
    let p = ui.global::<Platform>();
    for question in ["first question", "old question"] {
        p.set_prompt(question.into());
        app.act(&ui, "hub-send", "")?;
        assert!(app.act(&ui, "hub-retry-message", "0").is_err());
        pump(&mut app, &ui, &mut rx).await?;
    }
    assert!(app.act(&ui, "hub-edit-message", "1").is_err());
    assert!(app.act(&ui, "hub-retry-message", "99").is_err());
    p.set_prompt("unsent draft".into());
    app.act(&ui, "hub-edit-message", "2")?;
    assert_eq!(p.get_prompt(), "old question");
    p.set_prompt("cancel this".into());
    app.act(&ui, "hub-cancel-message", "")?;
    assert_eq!(p.get_prompt(), "unsent draft");
    assert!(!p.get_editing_prompt());
    app.act(&ui, "hub-edit-message", "2")?;
    p.set_prompt(" ".into());
    assert!(app.act(&ui, "hub-send", "").is_err());
    assert_eq!(app.hub.saved.chats.len(), 1);
    p.set_prompt("new question".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(app.hub.saved.chats[0].turns[3].text, "discarded reply");
    assert_eq!(app.hub.saved.chats[1].turns[2].text, "new question");
    assert!(!p.get_editing_prompt());
    p.set_mode("Full Access".into());
    p.set_web(true);
    app.hub.attachment = "private attachment".into();
    app.act(&ui, "hub-retry-message", "0")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(p.get_mode(), "Chat");
    assert!(!p.get_web());
    assert_eq!(p.get_prompt(), "unsent draft");
    assert_eq!(app.hub.saved.chats[2].turns.len(), 2);
    assert_eq!(app.hub.saved.chats[2].turns[1].text, "new reply");
    let requests = server.await??;
    let edit = requests[2].to_string();
    assert!(edit.contains("first reply") && edit.contains("new question"));
    assert!(!edit.contains("old question") && !edit.contains("discarded reply"));
    assert_eq!(requests[0]["messages"], requests[3]["messages"]);
    assert_eq!(requests[0]["tools"], requests[3]["tools"]);
    Ok(())
}

#[tokio::test]
async fn plan_and_clarifications_pause_for_user_then_resume_with_approval() -> Result<()> {
    let (cfg, requests) = mock(vec![
        json!({"operation":"plan","value":"[x] Choose schedule\n[ ] Check disk"}),
        json!({"operation":"ask","value":"How often?\nDaily\nWeekly\nWeekly"}),
        json!({"operation":"ask","value":"What time?"}),
        json!({"operation":"plan","value":"[x] Choose schedule\n[ ] Check disk"}),
        json!({"operation":"exec","value":"df -h"}),
    ])
    .await?;
    let (mut app, ui, mut rx) = fixture(cfg, false)?;
    app.act(&ui, "hub-mode", "Ask")?;
    let p = ui.global::<Platform>();
    p.set_prompt("Set up backups".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert!(p.get_answering() && !p.get_busy() && p.get_review().is_empty());
    assert_eq!(p.get_answers().row_count(), 2);
    assert_eq!(app.hub.steps, 0);
    app.act(&ui, "hub-mode", "Read Only")?;
    app.act(&ui, "hub-mode", "Ask")?;
    let id = p.get_answers().row_data(1).unwrap().id;
    assert_eq!(p.get_messages().row_data(1).unwrap().group, "plan");
    assert_eq!(p.get_messages().row_data(1).unwrap().subtitle, "0/2");
    p.set_prompt("draft".into());
    app.act(&ui, "hub-answer", &id)?;
    assert!(!p.get_answering());
    assert!(app.act(&ui, "hub-answer", &id).is_err());
    pump(&mut app, &ui, &mut rx).await?;
    assert!(p.get_answering());
    assert_eq!(p.get_answers().row_count(), 0);
    assert_eq!(p.get_prompt(), "draft");
    assert!(app.act(&ui, "hub-answer", &id).is_err());
    p.set_prompt("At noon".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(p.get_review(), "df -h");
    assert_eq!(p.get_review_kind(), "exec");
    assert_eq!(app.hub.steps, 0);
    assert!(!p.get_answering());
    let plans: Vec<_> = p
        .get_messages()
        .iter()
        .filter(|row| row.group == "plan")
        .collect();
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].subtitle, "1/2");
    let requests = requests.await??;
    let history = requests[2]["messages"].as_array().unwrap();
    assert_eq!(
        history.last().unwrap(),
        &json!({"role":"user","content":"Weekly"})
    );
    assert_eq!(history[history.len() - 2]["role"], "assistant");
    assert!(
        history[history.len() - 2]["content"]
            .as_str()
            .unwrap()
            .contains("How often?")
    );
    assert!(requests[3]["messages"].to_string().contains("At noon"));
    app.act(&ui, "hub-deny", "")?;
    assert!(app.hub.active.is_none());
    Ok(())
}

#[tokio::test]
async fn restored_question_does_not_restore_access_and_can_be_ended() -> Result<()> {
    let (cfg, requests) = mock(vec![
        json!({"operation":"ask","value":"Pick one\nA\nB\nC\nD\nE"}),
    ])
    .await?;
    let (mut app, ui, mut rx) = fixture(cfg, false)?;
    let p = ui.global::<Platform>();
    app.act(&ui, "hub-mode", "Full Access")?;
    app.act(&ui, "hub-allow", "")?;
    p.set_prompt("Ask first".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(p.get_answers().row_count(), 4);
    let id = p.get_answers().row_data(0).unwrap().id;
    app.act(&ui, "hub-new", "")?;
    assert!(!p.get_answering());
    app.act(&ui, "hub-switch", "0")?;
    assert_eq!(p.get_mode(), "Chat");
    assert!(p.get_answering());
    assert!(app.act(&ui, "hub-answer", &id).is_err());
    app.act(&ui, "hub-end-question", "")?;
    assert!(!p.get_answering() && !p.get_busy());
    assert_eq!(requests.await??.len(), 1);
    Ok(())
}

#[tokio::test]
#[ignore = "uses tests/loopback.py with a disposable SSH host"]
async fn question_between_ssh_steps_keeps_the_session_and_permission_boundary() -> Result<()> {
    let (cfg,requests)=mock(vec![
        json!({"operation":"open","value":""}),
        json!({"operation":"ask","value":"Which information do you need?\nWorking directory\nUptime"}),
        json!({"operation":"exec","value":"pwd"}),
        json!("Done"),
    ]).await?;
    let (mut app, ui, mut rx) = fixture(cfg, true)?;
    let p = ui.global::<Platform>();
    app.act(&ui, "hub-mode", "Ask")?;
    p.set_prompt("Open SSH and ask what to check".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(p.get_review_kind(), "open");
    app.act(&ui, "hub-allow", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert!(p.get_answering() && app.hub.pending.is_none());
    assert!(app.act(&ui, "hub-allow", "").is_err());
    let id = p.get_answers().row_data(0).unwrap().id;
    app.act(&ui, "hub-answer", &id)?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(p.get_review(), "pwd");
    assert_eq!(app.hub.steps, 1);
    app.act(&ui, "hub-allow", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    let calls = requests.await??;
    assert!(
        !calls[2]["tools"][0]["function"]["parameters"]["properties"]["operation"]["enum"]
            .as_array()
            .unwrap()
            .contains(&json!("open"))
    );
    assert_eq!(app.tabs.len(), 1);
    let history = &app.hub.saved.chats[0].turns;
    assert_eq!(history.last().unwrap().text, "Done");
    assert!(
        history
            .iter()
            .any(|t| t.role == "ok" && t.action.as_ref().is_some_and(|a| a.operation == "exec"))
    );
    Ok(())
}

#[cfg(feature = "live-ai-tests")]
fn live_question_model() -> Result<Config> {
    if let Ok(model) = std::env::var("TERO_TEST_SAVED_OPENAI") {
        ensure!(
            matches!(model.as_str(), "gpt-4.1-mini" | "gpt-5.4-mini"),
            "Select a mini model"
        );
        let path = dirs::data_local_dir()
            .context("Data folder")?
            .join("Tero/tero.db");
        ensure!(path.is_file(), "No Tero settings");
        let catalog = tero_storage::Store::open(&path)?
            .load()?
            .context("No catalog")?;
        let mut cfg = Hub::load(&catalog).saved.ai.clone();
        ensure!(
            cfg.provider == "OpenAI"
                && cfg.url.trim_end_matches('/') == "https://api.openai.com/v1"
                && !cfg.key.is_empty(),
            "No saved OpenAI configuration"
        );
        cfg.model = model;
        cfg.text_only = false;
        return Ok(cfg);
    }
    let port = std::env::var("TERO_TEST_OLLAMA_PORT")?.parse::<u16>()?;
    Ok(Config {
        url: format!("http://127.0.0.1:{port}/v1"),
        model: std::env::var("TERO_TEST_OLLAMA_MODEL").unwrap_or_else(|_| "qwen3:1.7b".into()),
        provider: "Ollama".into(),
        ..Default::default()
    })
}

#[cfg(feature = "live-ai-tests")]
fn report_interaction(app: &State, ui: &App) -> Result<()> {
    let p = ui.global::<Platform>();
    let history = &app.hub.saved.chats[app.hub.chat].turns;
    for t in history {
        if let Some(a) = &t.action {
            println!(
                "{}: {} {:?}",
                a.operation,
                tero_ai::redact(&t.text),
                tero_ai::redact(&a.value)
            );
        } else if !t.text.trim().is_empty() {
            println!("{}: {}", t.role, tero_ai::redact(&t.text));
        }
    }
    println!(
        "waiting={}, options={}, review={}",
        p.get_answering(),
        p.get_answers().row_count(),
        p.get_review_kind()
    );
    ensure!(
        p.get_review().is_empty(),
        "Unexpected request to access a server"
    );
    Ok(())
}

#[cfg(feature = "live-ai-tests")]
#[tokio::test]
#[ignore = "requires a local Ollama port or an explicit TERO_TEST_SAVED_OPENAI mini model"]
async fn live_interactive_backup_choices() -> Result<()> {
    let (mut app, ui, mut rx) = fixture(live_question_model()?, false)?;
    let p = ui.global::<Platform>();
    p.set_prompt("Помоги спланировать резервное копирование. Составь план из трёх шагов. Перед тем как давать рекомендации, задай один вопрос с вариантами, как часто делать копии, и дождись моего ответа. После ответа дай короткую рекомендацию с выбранным расписанием. Не запускай команды.".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    report_interaction(&app, &ui)?;
    ensure!(
        p.get_answering() && p.get_answers().row_count() >= 2,
        "No interactive choices"
    );
    let choice = p.get_answers().row_data(1).context("Second option")?;
    app.act(&ui, "hub-answer", &choice.id)?;
    pump(&mut app, &ui, &mut rx).await?;
    report_interaction(&app, &ui)?;
    let turns = &app.hub.saved.chats[0].turns;
    ensure!(
        turns
            .iter()
            .any(|t| t.role == "user" && t.text == choice.title.as_str()),
        "Selection missing"
    );
    ensure!(
        !p.get_answering()
            && turns
                .last()
                .is_some_and(|t| t.role == "assistant" && !t.text.trim().is_empty()),
        "No final answer"
    );
    println!(
        "Plan included alongside choices: {}",
        p.get_messages().iter().any(|m| m.group == "plan")
    );
    Ok(())
}

#[cfg(feature = "live-ai-tests")]
#[tokio::test]
#[ignore = "requires a local Ollama port or an explicit TERO_TEST_SAVED_OPENAI mini model"]
async fn live_interactive_free_text() -> Result<()> {
    let (mut app, ui, mut rx) = fixture(live_question_model()?, false)?;
    let p = ui.global::<Platform>();
    p.set_prompt("Мне нужен пример имени файла архива проекта. Сначала спроси название проекта и дождись ответа. Потом предложи одно имя архива с этим названием и расширением .tar.gz. Ничего не выполняй.".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    report_interaction(&app, &ui)?;
    let interactive = p.get_answering();
    p.set_prompt("atlas-47".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    report_interaction(&app, &ui)?;
    let turns = &app.hub.saved.chats[0].turns;
    ensure!(
        turns
            .last()
            .is_some_and(|t| t.text.contains("atlas-47") && t.text.contains(".tar.gz")),
        "Reply did not incorporate the project name"
    );
    ensure!(
        interactive && !p.get_answering(),
        "Missing interactive question or final answer"
    );
    Ok(())
}

#[cfg(feature = "live-ai-tests")]
#[tokio::test]
#[ignore = "tests/loopback.py with Ollama or an explicit TERO_TEST_SAVED_OPENAI mini model"]
async fn live_interactive_ssh_check() -> Result<()> {
    run_service_question("Составь короткий план проверки службы. Спроси меня, какую службу проверить, с вариантами tero-fixture и tero-broken. Дождись выбора. Затем проверь выбранную службу ровно одной командой systemctl is-active ИМЯ || true, где ИМЯ замени моим выбором. Ничего не меняй. Сообщи полученный статус дословно.",false).await
}

#[cfg(feature = "live-ai-tests")]
#[tokio::test]
#[ignore = "tests/loopback.py with Ollama or an explicit TERO_TEST_SAVED_OPENAI mini model"]
async fn live_interactive_plan_first() -> Result<()> {
    run_service_question("Сначала покажи мне план проверки службы из трёх шагов. Затем задай вопрос с вариантами tero-fixture и tero-broken. После моего выбора один раз выполни systemctl is-active ИМЯ || true для выбранной службы и передай результат как есть.",true).await
}

#[cfg(feature = "live-ai-tests")]
async fn run_service_question(prompt: &str, plan_first: bool) -> Result<()> {
    let (mut app, ui, mut rx) = fixture(live_question_model()?, true)?;
    let p = ui.global::<Platform>();
    app.act(&ui, "hub-mode", "Ask")?;
    p.set_prompt(prompt.into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    report_interaction(&app, &ui)?;
    ensure!(
        p.get_answering() && p.get_answers().row_count() >= 2,
        "Expected a choice before any SSH action"
    );
    let has_plan = p.get_messages().iter().any(|m| m.group == "plan");
    println!("Plan before question: {has_plan}");
    let choice = p
        .get_answers()
        .iter()
        .find(|c| c.title.contains("tero-broken"))
        .context("Missing service")?;
    app.act(&ui, "hub-answer", &choice.id)?;
    pump(&mut app, &ui, &mut rx).await?;
    // The test may approve only this fixed, read-only query on the loopback fixture.
    if p.get_review_kind() != "exec" {
        report_interaction(&app, &ui)?;
    }
    ensure!(
        p.get_review_kind() == "exec"
            && p.get_review() == "systemctl is-active tero-broken || true",
        "Unexpected request after selection: {} {}",
        p.get_review_kind(),
        tero_ai::redact(&p.get_review())
    );
    println!("confirmed query on disposable host: {}", p.get_review());
    app.act(&ui, "hub-allow", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    report_interaction(&app, &ui)?;
    let turns = &app.hub.saved.chats[0].turns;
    ensure!(
        turns
            .iter()
            .any(|t| t.role == "ok" && t.text.trim() == "failed"),
        "Missing SSH result"
    );
    ensure!(
        turns
            .last()
            .is_some_and(|t| t.role == "assistant" && t.text.contains("failed"))
            && !p.get_answering(),
        "Missing final status"
    );
    ensure!(
        !plan_first || has_plan,
        "Model omitted the plan before asking"
    );
    Ok(())
}

#[tokio::test]
async fn long_checklist_and_replies_keep_the_last_command_available() -> Result<()> {
    let list = (1..=9)
        .map(|i| format!("{i}. [ ] Step {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let (cfg, requests) = mock(vec![
        json!({"operation":"plan","value":list}),
        json!({"operation":"ask","value":"Version?\nA\nB"}),
        json!({"operation":"exec","value":"java -version"}),
    ])
    .await?;
    let (mut app, ui, mut rx) = fixture(cfg, false)?;
    let p = ui.global::<Platform>();
    app.act(&ui, "hub-mode", "Ask")?;
    let turns = &mut app.hub.saved.chats[0].turns;
    turns.push(Turn {
        role: "user".into(),
        text: "Setup".into(),
        action: None,
    });
    for i in 0..11 {
        app.record_action(
            Action {
                operation: "exec".into(),
                value: format!("echo {i}"),
            },
            "ok",
            "checked",
        );
    }
    app.hub.steps = 11;
    app.ask(&ui)?;
    pump(&mut app, &ui, &mut rx).await?;
    let plan = p.get_messages().iter().find(|m| m.group == "plan").unwrap();
    assert_eq!(plan.subtitle, "0/9");
    assert_eq!(plan.detail.lines().last(), Some("○  Step 9"));
    assert!(p.get_answering() && p.get_review().is_empty());
    let id = p.get_answers().row_data(0).unwrap().id;
    app.act(&ui, "hub-answer", &id)?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(app.hub.steps, 11);
    assert_eq!(p.get_review(), "java -version");
    assert_eq!(requests.await??.len(), 3);
    app.act(&ui, "hub-deny", "")?;
    Ok(())
}

#[tokio::test]
async fn unknown_exit_only_offers_a_separately_reviewed_check() -> Result<()> {
    let (cfg, requests) = mock(vec![
        json!({"operation":"exec","value":"tail -n 2 app.log"}),
    ])
    .await?;
    let (mut app, ui, mut rx) = fixture(cfg, false)?;
    app.act(&ui, "hub-mode", "Ask")?;
    let p = ui.global::<Platform>();
    let original = Action {
        operation: "exec".into(),
        value: "./start.sh".into(),
    };
    app.hub.active = Some(original.clone());
    app.tool_done(&ui, Ok(Outcome::TimedOut))?;
    pump(&mut app, &ui, &mut rx).await?;
    let request = requests.await??.pop().unwrap();
    assert_eq!(
        request["tools"][0]["function"]["parameters"]["properties"]["operation"]["enum"],
        json!(["exec"])
    );
    assert_eq!(p.get_review(), "tail -n 2 app.log");
    assert_eq!(app.hub.saved.chats[0].turns[0].role, "timeout");
    app.act(&ui, "hub-deny", "")?;
    p.set_mode("Full Access".into());
    app.hub.active = Some(original.clone());
    app.tool_done(&ui, Ok(Outcome::TimedOut))?;
    assert!(!p.get_busy() && p.get_review().is_empty());
    assert!(app.allowed_tools(&p).operations().is_empty());
    p.set_mode("Ask".into());
    app.hub.saved.chats[0].turns.push(Turn {
        role: "assistant".into(),
        ..Default::default()
    });
    assert!(app.dispatch_tool(&ui, original, false).is_err());
    assert!(p.get_review().is_empty());
    Ok(())
}

#[tokio::test]
async fn planning_has_a_separate_bounded_budget() -> Result<()> {
    let (mut app, ui, _) = fixture(Config::default(), false)?;
    let p = ui.global::<Platform>();
    app.act(&ui, "hub-mode", "Ask")?;
    for _ in 0..12 {
        app.record_action(
            Action {
                operation: "plan".into(),
                value: "[ ] Check".into(),
            },
            "ok",
            "Plan",
        );
    }
    let tools = app.allowed_tools(&p);
    assert!(!tools.ask && !tools.plan && tools.exec);
    assert_eq!(app.hub.steps, 0);
    Ok(())
}

#[tokio::test]
#[ignore = "tests/loopback.py holds the SSH channel open past the 30 second deadline"]
async fn timed_out_ssh_command_requires_a_new_review_before_verification() -> Result<()> {
    let (cfg, requests) = mock(vec![
        json!({"operation":"exec","value":"sleep 35"}),
        json!({"operation":"exec","value":"pwd"}),
        json!("Checked."),
    ])
    .await?;
    let (mut app, ui, mut rx) = fixture(cfg, true)?;
    let p = ui.global::<Platform>();
    app.act(&ui, "hub-mode", "Ask")?;
    p.set_prompt("Wait and then check the current directory".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(p.get_review(), "sleep 35");
    app.act(&ui, "hub-allow", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(p.get_review_kind(), "exec");
    assert_eq!(p.get_review(), "pwd");
    assert_eq!(app.hub.steps, 1);
    let history = &app.hub.saved.chats[0].turns;
    assert_eq!(history.iter().filter(|t| t.role == "timeout").count(), 1);
    assert!(!history.iter().any(|t| t.role == "ok" || t.role == "failed"));
    app.act(&ui, "hub-allow", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    let calls = requests.await??;
    assert_eq!(calls.len(), 3);
    assert_eq!(app.hub.steps, 2);
    assert_eq!(
        app.hub.saved.chats[0].turns.last().unwrap().text,
        "Checked."
    );
    assert!(
        app.dispatch_tool(
            &ui,
            Action {
                operation: "exec".into(),
                value: "sleep 35".into()
            },
            false
        )
        .is_err()
    );
    assert!(app.hub.pending.is_none());
    Ok(())
}

#[tokio::test]
async fn numbered_choices_are_local_questions_and_never_grant_access() -> Result<()> {
    let (cfg,requests)=mock(vec![
        json!({"operation":"plan","value":"[ ] Version\n[ ] Agreement"}),
        json!("Какую версию Minecraft Java сервера вы хотите установить?\n\n1. Последнюю стабильную (по умолчанию)\n2. Конкретную версию (укажите номер после выбора)"),
        json!("Вы согласны с лицензионным соглашением Minecraft EULA?\n\n1. Да, согласен\n2. Нет, не согласен"),
        json!({"operation":"exec","value":"java -version"}),
    ]).await?;
    let (mut app, ui, mut rx) = fixture(cfg, false)?;
    app.act(&ui, "hub-mode", "Ask")?;
    let p = ui.global::<Platform>();
    p.set_prompt("Install the server".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert!(p.get_answering());
    assert_eq!(p.get_answers().row_count(), 2);
    p.set_prompt("1.21.1".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert!(p.get_answering());
    let yes = p.get_answers().row_data(0).unwrap();
    assert_eq!(yes.title, "Да, согласен");
    app.act(&ui, "hub-answer", &yes.id)?;
    pump(&mut app, &ui, &mut rx).await?;
    assert!(!p.get_answering());
    assert_eq!(p.get_review(), "java -version");
    assert_eq!(app.hub.steps, 0);
    assert_eq!(
        p.get_messages()
            .iter()
            .filter(|m| m.group == "plan")
            .count(),
        1
    );
    let req = requests.await??;
    assert_eq!(
        req[3]["messages"].as_array().unwrap().last().unwrap()["content"],
        "Да, согласен"
    );
    app.act(&ui, "hub-deny", "")?;
    Ok(())
}

#[test]
fn command_limit_and_unattended_repetition_are_scoped_to_the_current_task() -> Result<()> {
    let (mut app, ui, _rx) = fixture(Config::default(), false)?;
    let p = ui.global::<Platform>();
    p.set_mode("Full Access".into());
    let command = Action {
        operation: "exec".into(),
        value: "pwd".into(),
    };
    let user = |text: &str| Turn {
        role: "user".into(),
        text: text.into(),
        ..Default::default()
    };
    for text in [
        "Run operation exec with value pwd once. Then answer.",
        "Один раз выполни pwd",
    ] {
        app.hub.saved.chats[0].turns = vec![user(text)];
        assert!(app.allowed_tools(&p).exec);
        app.record_action(command.clone(), "ok", "/");
        assert!(!app.allowed_tools(&p).exec);
        app.hub.saved.chats[0]
            .turns
            .push(user("Run pwd then check again"));
        assert!(app.allowed_tools(&p).exec);
    }
    app.record_action(command.clone(), "ok", "/");
    app.dispatch_tool(&ui, command, false)?;
    assert_eq!(p.get_review_kind(), "exec");
    assert_eq!(p.get_review(), "pwd");
    Ok(())
}

#[test]
fn free_text_question_continues_only_an_unfinished_plan() {
    for (plan, expected) in [("", false), ("[ ] Install", true), ("[x] Install", false)] {
        let mut turns = vec![Turn {
            role: "user".into(),
            text: "Install a server".into(),
            ..Default::default()
        }];
        if !plan.is_empty() {
            turns.push(Turn {
                role: "ok".into(),
                action: Some(Action {
                    operation: "plan".into(),
                    value: plan.into(),
                }),
                ..Default::default()
            });
        }
        turns.push(Turn {
            role: "assistant".into(),
            text: "Java не установлена. Какую версию использовать?".into(),
            ..Default::default()
        });
        interaction::recover_question(&mut turns);
        assert_eq!(interaction::is_question(turns.last().unwrap()), expected);
        turns.push(Turn {
            role: "user".into(),
            text: "21".into(),
            ..Default::default()
        });
        assert_eq!(interaction::starts_task(&turns, turns.len() - 1), !expected);
    }
}

#[test]
fn short_choice_labels_and_plain_yes_no_are_interactive() {
    for (question, options) in [
        (
            "Какую версию Minecraft сервера выбрать для установки?  \nВыберите один вариант:  \n1. 1.21.1  \n2. Последнюю доступную стабильную версию  \n3. Указать вручную (введу позже)",
            "1.21.1\nПоследнюю доступную стабильную версию\nУказать вручную (введу позже)",
        ),
        ("Согласны с EULA?  \nДа  \nНет", "Да\nНет"),
        ("Accept the agreement?\nYes\nNo", "Yes\nNo"),
        (
            "Which release?\nChoose one:\n1) Stable\n2) Preview",
            "Stable\nPreview",
        ),
    ] {
        let mut turn = Turn {
            role: "assistant".into(),
            text: question.into(),
            action: None,
        };
        interaction::text_question(&mut turn);
        assert!(interaction::is_question(&turn));
        assert_eq!(turn.action.unwrap().value, options);
    }
}

#[test]
fn incomplete_or_nonquestion_lists_stay_in_the_transcript() {
    for s in [
        "Setup\n1. Check\n2. Install",
        "Select?\n1. A\n3. B",
        "Select?\n1. A\n2. B\nExplanation",
        "Select?\n1. A\n2. A",
    ] {
        let mut turn = Turn {
            role: "assistant".into(),
            text: s.into(),
            action: None,
        };
        interaction::text_question(&mut turn);
        assert!(turn.action.is_none());
        assert_eq!(turn.text, s);
    }
}

#[tokio::test]
#[ignore = "uses tests/loopback.py with a disposable SSH host"]
async fn command_failure_includes_only_bounded_masked_diagnostics() -> Result<()> {
    let (cfg, requests) = mock(vec![
        json!({"operation":"exec","value":"tero-test-failed-install"}),
        json!({"operation":"exec","value":"command -v java"}),
    ])
    .await?;
    let (mut app, ui, mut rx) = fixture(cfg, true)?;
    let p = ui.global::<Platform>();
    app.act(&ui, "hub-mode", "Ask")?;
    p.set_prompt("Check packages".into());
    app.act(&ui, "hub-send", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(p.get_review(), "tero-test-failed-install");
    app.act(&ui, "hub-allow", "")?;
    pump(&mut app, &ui, &mut rx).await?;
    let turns = &app.hub.saved.chats[0].turns;
    let failed = turns.iter().find(|t| t.role == "failed").unwrap();
    assert!(failed.text.starts_with("Exit 100\n") && failed.text.contains("missing package"));
    assert!(failed.text.len() <= 2010 && !failed.text.contains("sample-only"));
    let req = requests.await??;
    let msg = req[1]["messages"].to_string();
    assert!(msg.contains("missing package") && !msg.contains("sample-only"));
    assert_eq!(p.get_review(), "command -v java");
    assert_eq!(app.hub.steps, 1);
    assert!(app.hub.active.is_none());
    assert!(req[1].get("tools").is_some());
    Ok(())
}

#[test]
fn license_assignment_requires_a_separate_revocable_choice() -> Result<()> {
    let (mut app, ui, _) = fixture(Config::default(), false)?;
    let p = ui.global::<Platform>();
    let action = Action {
        operation: "exec".into(),
        value: "printf 'eula=true\\n' > eula.txt".into(),
    };
    for mode in ["Ask", "Full Access"] {
        app.act(&ui, "hub-mode", mode)?;
        if mode == "Full Access" {
            app.act(&ui, "hub-allow", "")?;
        }
        app.dispatch_tool(&ui, action.clone(), false)?;
        assert_eq!(p.get_review_kind(), "exec");
        app.act(&ui, "hub-allow", "")?;
        assert_eq!(p.get_review_kind(), "license");
        assert!(p.get_review().contains("eula=true"));
        assert_eq!(app.hub.steps, 0);
        assert!(app.hub.active.is_none());
        app.act(&ui, "hub-deny", "")?;
        assert!(app.hub.pending.is_none());
        assert!(app.act(&ui, "hub-allow", "").is_err());
    }
    assert!(!accepts_eula("cat eula.txt\nEULA=false"));
    Ok(())
}

#[test]
fn inline_edition_question_keeps_the_current_plan() {
    let mut question = Turn {
        role: "assistant".into(),
        text: "Какую редакцию установить: Java Edition или Bedrock Edition?".into(),
        action: None,
    };
    interaction::text_question(&mut question);
    assert_eq!(
        question.action.as_ref().unwrap().value,
        "Java Edition\nBedrock Edition"
    );
    let answer = Turn {
        role: "user".into(),
        text: "Java Edition".into(),
        ..Default::default()
    };
    assert!(!interaction::starts_task(&[question, answer], 1));
}

#[test]
fn failed_commands_have_a_bounded_review_only_recovery() -> Result<()> {
    let (mut app, ui, _) = fixture(Config::default(), false)?;
    let p = ui.global::<Platform>();
    app.act(&ui, "hub-mode", "Ask")?;
    for i in 1..=3 {
        app.record_action(
            Action {
                operation: "exec".into(),
                value: format!("test {i}"),
            },
            "failed",
            "Exit 1\n",
        );
        let allowed = app.allowed_tools(&p);
        assert_eq!(allowed.exec, i < 3);
        assert!(!allowed.open && !allowed.edit && !allowed.search);
        if i == 1 {
            assert!(
                app.dispatch_tool(
                    &ui,
                    Action {
                        operation: "exec".into(),
                        value: "test 1".into()
                    },
                    false
                )
                .is_err()
            );
            app.act(&ui, "hub-mode", "Full Access")?;
            app.act(&ui, "hub-allow", "")?;
            assert!(!app.allowed_tools(&p).exec);
            app.act(&ui, "hub-mode", "Ask")?;
        }
    }
    Ok(())
}

#[tokio::test]
async fn planned_task_continues_after_unavailable_search_with_a_new_review() -> Result<()> {
    let (cfg, requests) = mock(vec![json!({"operation":"exec","value":"uname -s"})]).await?;
    let (mut app, ui, mut rx) = fixture(cfg, false)?;
    let p = ui.global::<Platform>();
    app.act(&ui, "hub-mode", "Ask")?;
    app.record_action(
        Action {
            operation: "plan".into(),
            value: "[ ] Check OS".into(),
        },
        "ok",
        "Plan",
    );
    app.hub.active = Some(Action {
        operation: "search".into(),
        value: "official release".into(),
    });
    p.set_server_fault(true);
    app.tool_done(&ui, Err(anyhow::anyhow!("transport detail")))?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(p.get_review(), "uname -s");
    assert!(!app.allowed_tools(&p).search);
    assert_eq!(requests.await??.len(), 1);
    Ok(())
}

#[tokio::test]
#[ignore = "uses tests/loopback.py with a disposable SSH host"]
async fn file_creation_previews_undo_and_concurrent_creation() -> Result<()> {
    let path =
        std::path::PathBuf::from(std::env::var("TERO_TEST_FILE")?).with_file_name("new-agent.txt");
    let edit = json!({"operation":"edit","value":json!({"path":"/new-agent.txt","content":"new content"}).to_string()});
    let (cfg, requests) = mock(vec![
        edit.clone(),
        json!("Saved."),
        edit,
        json!("Cancelled."),
    ])
    .await?;
    let (mut app, ui, mut rx) = fixture(cfg, true)?;
    let p = ui.global::<Platform>();
    app.act(&ui, "hub-mode", "Ask")?;
    for concurrent in [false, true] {
        p.set_prompt("Create the file".into());
        app.act(&ui, "hub-send", "")?;
        pump(&mut app, &ui, &mut rx).await?;
        assert_eq!(p.get_review_kind(), "edit");
        app.act(&ui, "hub-allow", "")?;
        pump(&mut app, &ui, &mut rx).await?;
        assert_eq!(p.get_review_kind(), "apply");
        assert!(p.get_review().contains("+ new content"));
        assert!(!path.exists());
        if concurrent {
            std::fs::write(&path, "someone else's changes")?;
        }
        app.act(&ui, "hub-allow", "")?;
        pump(&mut app, &ui, &mut rx).await?;
        if concurrent {
            assert_eq!(std::fs::read_to_string(&path)?, "someone else's changes");
            assert!(
                app.hub.saved.chats[0]
                    .turns
                    .iter()
                    .any(|t| t.role == "failed")
            );
        } else {
            assert_eq!(std::fs::read_to_string(&path)?, "new content");
            assert!(p.get_undo());
            app.act(&ui, "hub-undo", "")?;
            pump(&mut app, &ui, &mut rx).await?;
            assert!(!path.exists());
        }
    }
    assert_eq!(requests.await??.len(), 4);
    Ok(())
}

#[test]
fn installer_output_keeps_the_final_status_and_masks_before_truncation() {
    let output = command_output(&format!(
        "start\npassword={}\n{}\nготово",
        "x".repeat(15000),
        "ю".repeat(15000)
    ));
    assert_eq!(output.chars().count(), 12000);
    assert!(!output.contains("xxx"));
    assert!(output.starts_with("start\n[hidden]") && output.ends_with("готово"));
    assert!(output.contains("\n[…]\n"));
    assert_eq!(command_output("done"), "done");
}

#[tokio::test]
async fn malformed_arguments_retry_once_before_review_and_never_repeat_history() -> Result<()> {
    let bad = json!({"malformed_arguments":"{\"operation\":\"exec\",\"value\":\"one\nmalformed_SENTINEL\"}"});
    let (cfg, requests) = mock(vec![bad, json!({"operation":"exec","value":"pwd"})]).await?;
    let (mut app, ui, mut rx) = fixture(cfg, false)?;
    app.act(&ui, "hub-mode", "Ask")?;
    let p = ui.global::<Platform>();
    app.record_action(
        Action {
            operation: "edit".into(),
            value: json!({"path":"/tmp/test"}).to_string(),
        },
        "ok",
        "File saved.",
    );
    app.ask(&ui)?;
    pump(&mut app, &ui, &mut rx).await?;
    assert_eq!(p.get_review(), "pwd");
    assert_eq!(app.hub.steps, 0);
    let req = requests.await??;
    assert_eq!(req.len(), 2);
    for call in &req {
        let body = call["messages"].to_string();
        assert_eq!(body.matches("File saved.").count(), 1);
        assert!(!body.contains("malformed_SENTINEL"));
    }
    app.act(&ui, "hub-deny", "")?;
    Ok(())
}

#[tokio::test]
async fn invalid_tool_recovery_is_bounded() -> Result<()> {
    let bad = json!({"malformed_arguments":"{"});
    let (cfg, requests) = mock(vec![bad.clone(), bad]).await?;
    let (tx, _rx) = mpsc::channel(8);
    let result = cfg.stream(&[], Mode::Ask, tx).await;
    assert!(matches!(result,Err(e) if e.to_string()=="Invalid tool arguments"));
    assert_eq!(requests.await??.len(), 2);
    Ok(())
}

#[tokio::test]
async fn fallback_requires_new_consent_without_automatic_query() -> Result<()> {
    let (mut app, ui, _rx) = fixture(Config::default(), false)?;
    let p = ui.global::<Platform>();
    app.hub.active = Some(Action {
        operation: "search".into(),
        value: "public docs".into(),
    });
    app.hub.steps = 1;
    app.tool_done(&ui, Err(anyhow::anyhow!("Search HTTP 202")))?;
    assert!(p.get_server_fault() && !p.get_busy() && app.hub.work.is_none());
    assert!(p.get_review().contains("Server Fault"));
    assert_eq!(app.hub.pending.as_ref().unwrap().value, "public docs");
    app.act(&ui, "hub-deny", "")?;
    assert!(!p.get_server_fault() && app.hub.pending.is_none());
    assert!(app.act(&ui, "hub-allow", "").is_err());
    Ok(())
}
