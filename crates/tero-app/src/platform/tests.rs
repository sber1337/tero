use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[test]
fn access_menu_over_the_composer_preserves_the_draft_and_requires_confirmation() -> Result<()> {
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    ui.window().set_size(slint::LogicalSize::new(640., 480.));
    let (tx, _) = mpsc::channel(8);
    let host = Host {
        id: "demo".into(),
        addr: "127.0.0.1".into(),
        name: "Demo".into(),
        ..Default::default()
    };
    let mut app = State::new(
        None,
        Catalog {
            hosts: vec![host],
            ..Default::default()
        },
        tx,
    );
    ui.set_chosen("demo".into());
    app.act(&ui, "hub-ai", "")?;
    let p = ui.global::<Platform>();
    p.set_prompt("draft".into());
    let weak = ui.as_weak();
    ui.global::<Bus>()
        .on_act(move |op, id| app.act(&weak.unwrap(), &op, &id).unwrap());
    let click = |x, y| {
        let position = slint::LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        ui.window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        ui.window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        slint::platform::update_timers_and_animations();
    };
    let hover = |x, y| {
        ui.window().dispatch_event(WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(x, y),
        });
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1));
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(280));
    };
    hover(221., 420.);
    assert_eq!(p.get_sub(), "access");
    hover(221., 365.);
    assert_eq!(p.get_sub(), "access");
    hover(550., 145.);
    assert_eq!(p.get_sub(), "");
    assert_eq!(p.get_mode(), "Chat");
    click(221., 420.);
    assert_eq!(p.get_sub(), "access");
    click(221., 236.);
    assert_eq!(p.get_mode(), "Read Only");
    assert_eq!(p.get_sub(), "");
    click(221., 420.);
    click(221., 316.);
    assert_eq!(p.get_sub(), "grant");
    assert_ne!(p.get_mode(), "Full Access");
    ui.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Escape.into(),
    });
    assert_eq!(p.get_sub(), "");
    assert!(p.get_review().is_empty());
    click(221., 420.);
    click(550., 145.);
    assert_eq!(p.get_sub(), "");
    assert_eq!(p.get_mode(), "Chat");
    assert_eq!(p.get_prompt(), "draft");
    assert_eq!(ui.get_active_tab(), "hub-ai");
    Ok(())
}

#[test]
fn browsing_model_choices_does_not_cancel_generation_or_change_the_provider() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let (tx, _) = mpsc::channel(8);
    let mut app = State::new(None, Catalog::default(), tx);
    app.act(&ui, "hub-ai", "")?;
    let p = ui.global::<Platform>();
    let saved = p.get_provider();
    let generation = app.hub.generation;
    p.set_busy(true);
    app.act(&ui, "hub-change-provider", "")?;
    assert_eq!(p.get_sub(), "models");
    assert!(p.get_choices().row_count() > 1);
    assert!(p.get_choices().row_data(0).unwrap().chosen);
    app.act(&ui, "hub-settings", "")?;
    app.act(&ui, "hub-providers", "")?;
    app.act(&ui, "hub-provider", "Anthropic")?;
    app.act(&ui, "hub-presets", "")?;
    let second = p.get_choices().row_data(1).unwrap();
    app.act(&ui, "hub-model", &second.id)?;
    assert_eq!(p.get_ai_model(), second.id);
    assert_eq!(p.get_sub(), "settings");
    assert_eq!(app.hub.saved.ai.provider, saved.as_str());
    app.act(&ui, "hub-providers", "")?;
    app.act(&ui, "hub-provider", "Custom")?;
    p.set_ai_model("draft model".into());
    app.draw_chat(&p);
    assert_eq!(p.get_ai_model(), "draft model");
    app.act(&ui, "hub-dismiss", "")?;
    assert_eq!(p.get_provider(), saved);
    assert_eq!(app.hub.generation, generation);
    assert!(p.get_busy() && p.get_api_key().is_empty());
    Ok(())
}

#[tokio::test]
async fn returning_to_custom_provider_restores_only_the_saved_endpoint_and_key() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let (tx, _) = mpsc::channel(8);
    let mut app = State::new(None, Catalog::default(), tx);
    let p = ui.global::<Platform>();
    let key = tero_vault::random();
    let endpoint = "https://models.example.org/v1";
    app.act(&ui, "hub-ai", "")?;
    app.act(&ui, "hub-settings", "")?;
    app.act(&ui, "hub-provider", "Custom")?;
    p.set_url(endpoint.into());
    p.set_ai_model("test-model".into());
    p.set_api_key(key.as_str().into());
    app.act(&ui, "hub-save", "")?;
    app.act(&ui, "hub-settings", "")?;
    app.act(&ui, "hub-provider", "OpenAI")?;
    assert!(p.get_api_key().is_empty());
    app.act(&ui, "hub-provider", "Custom")?;
    assert_eq!(p.get_url(), endpoint);
    assert_eq!(p.get_ai_model(), "test-model");
    assert!(p.get_api_key().as_str() == key);
    p.set_url("https://other.example.org/v1".into());
    assert!(app.act(&ui, "hub-save", "").is_err());
    assert!(p.get_api_key().is_empty());
    assert!(app.hub.saved.ai.key == key);
    Ok(())
}

#[tokio::test]
async fn model_search_tracks_the_current_endpoint_and_ignores_stale_replies() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let (tx, mut rx) = mpsc::channel(8);
    let mut app = State::new(None, Catalog::default(), tx);
    let api = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}/v1", api.local_addr()?);
    app.act(&ui, "hub-ai", "")?;
    app.act(&ui, "hub-settings", "")?;
    let p = ui.global::<Platform>();
    app.hub.saved.ai.key = "fixture".into();
    p.set_api_key("fixture".into());
    p.set_url(url.clone().into());
    assert!(app.act(&ui, "hub-presets", "").is_err());
    assert!(p.get_api_key().is_empty());
    assert!(app.hub.model_task.is_none());
    app.act(&ui, "hub-provider", "Custom")?;
    p.set_url(url.into());
    let mock = tokio::spawn(async move {
        let (mut client, _) = api.accept().await.unwrap();
        let mut buf = [0; 4096];
        let mut used = 0;
        while !buf[..used].ends_with(b"\r\n\r\n") {
            let count = client.read(&mut buf[used..]).await.unwrap();
            assert_ne!(count, 0);
            used += count;
        }
        assert!(buf[..used].starts_with(b"GET /v1/models HTTP/"));
        client.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\n\r\n{\"data\":[{\"id\":\"one\"},{\"id\":\"two\"}]}").await.unwrap();
    });
    app.act(&ui, "hub-presets", "")?;
    assert!(p.get_loading_models());
    p.set_model_search("TWO".into());
    app.act(&ui, "hub-filter-models", "")?;
    let event = tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await?
        .unwrap();
    app.handle(&ui, event)?;
    mock.await?;
    assert!(!p.get_loading_models() && !p.get_model_error());
    assert_eq!(p.get_choices().row_count(), 1);
    assert_eq!(p.get_choices().row_data(0).unwrap().id, "two");
    app.act(&ui, "hub-model", "two")?;
    assert_eq!(p.get_ai_model(), "two");
    app.act(&ui, "hub-presets", "")?;
    let pending = app.hub.model_id;
    app.act(&ui, "hub-back", "")?;
    app.hub_update(&ui, Update::Models(pending, Ok(vec!["late".into()])))?;
    assert!(!p.get_loading_models());
    assert_eq!(p.get_sub(), "settings");
    assert_eq!(app.hub.models, ["two"]);
    Ok(())
}

#[test]
fn tool_results_are_collapsed_without_changing_provider_context() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let (tx, _) = mpsc::channel(8);
    let mut app = State::new(None, Catalog::default(), tx);
    app.act(&ui, "hub-ai", "")?;
    let p = ui.global::<Platform>();
    let log = format!("Untrusted tool result\n{}", "test log\n".repeat(256));
    app.hub.saved.chats[0].turns = vec![
        Turn {
            role: "assistant".into(),
            text: "\nexec · uptime".into(),
            action: None,
        },
        Turn {
            role: "user".into(),
            text: log.clone(),
            action: None,
        },
        Turn {
            role: "assistant".into(),
            text: "Done".into(),
            action: None,
        },
    ];
    app.draw_chat(&p);
    assert_eq!(p.get_messages().row_count(), 2);
    let row = || p.get_messages().row_data(0).unwrap();
    assert_eq!(row().meta, "tool");
    assert!(row().detail.is_empty() && row().subtitle.starts_with("256 "));
    app.act(&ui, "hub-output", "1")?;
    assert!(row().chosen && row().detail.starts_with("$ uptime\n\ntest log"));
    app.act(&ui, "hub-output", "1")?;
    assert!(row().detail.is_empty());
    assert_eq!(app.hub.saved.chats[0].turns[1].text, log);
    Ok(())
}

#[tokio::test]
async fn dragging_chat_divider_reserves_terminal_space_and_remembers_width() -> Result<()> {
    use slint::platform::{PointerEventButton, WindowEvent};
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    ui.window().set_size(slint::LogicalSize::new(1160., 700.));
    let (tx, _) = mpsc::channel(8);
    let mut app = State::new(None, Catalog::default(), tx);
    views::offline_tab(&mut app, &ui, "a", false);
    app.act(&ui, "hub-dock", "")?;
    let weak = ui.as_weak();
    ui.global::<Bus>()
        .on_act(move |op, id| app.act(&weak.unwrap(), &op, &id).unwrap());
    let drag = |to: f32| {
        let button = PointerEventButton::Left;
        let start = ui.get_work_width();
        let pos = |x| slint::LogicalPosition::new(x, 300.);
        ui.window().dispatch_event(WindowEvent::PointerPressed {
            position: pos(start),
            button,
        });
        for x in [(start + to) / 2., to] {
            ui.window()
                .dispatch_event(WindowEvent::PointerMoved { position: pos(x) });
        }
        ui.window().dispatch_event(WindowEvent::PointerReleased {
            position: pos(to),
            button,
        });
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(650));
    };
    drag(610.);
    assert!((ui.get_chat_width() - 550.).abs() < 1.);
    ui.global::<Bus>().invoke_act("hub-hide".into(), "".into());
    ui.global::<Platform>().set_dock_size(0.);
    ui.global::<Bus>().invoke_act("hub-dock".into(), "".into());
    assert_eq!(ui.get_chat_width(), 550.);
    drag(350.);
    assert_eq!(ui.get_work_width(), 520.);
    drag(1050.);
    assert_eq!(ui.get_chat_width(), 340.);
    assert_eq!(ui.get_work_width(), 820.);
    for _ in 0..2 {
        let position = slint::LogicalPosition::new(820., 300.);
        let button = PointerEventButton::Left;
        ui.window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        ui.window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(70));
    }
    assert_eq!(ui.global::<Platform>().get_dock_size(), 0.);
    assert!((ui.get_chat_width() - 1160. * 0.34).abs() < 0.1);
    Ok(())
}

#[tokio::test]
async fn send_button_remains_clickable_with_revoke_and_long_labels() -> Result<()> {
    use slint::platform::{PointerEventButton, WindowEvent};
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    ui.window().set_size(slint::LogicalSize::new(1420., 480.));
    let (tx, _) = mpsc::channel(8);
    let mut app = State::new(None, Catalog::default(), tx);
    views::offline_tab(&mut app, &ui, "demo", false);
    app.act(&ui, "hub-dock", "")?;
    let p = ui.global::<Platform>();
    let clicked = Rc::new(RefCell::new(String::new()));
    let action = clicked.clone();
    ui.global::<Bus>()
        .on_act(move |op, _| *action.borrow_mut() = op.into());
    p.set_prompt("draft".into());
    p.set_target("a very long display name for a server".into());
    p.set_ai_model("organization/long-model-id-2026-01-01".into());
    for width in [340., 380., 440., 470., 580., 625., 840.] {
        p.set_dock_size(width);
        for mode in ["Chat", "Read Only", "Ask", "Full Access"] {
            p.set_mode(mode.into());
            clicked.borrow_mut().clear();
            let position =
                slint::LogicalPosition::new(1420. - if width <= 580. { 40. } else { 52. }, 420.);
            let button = PointerEventButton::Left;
            ui.window()
                .dispatch_event(WindowEvent::PointerPressed { position, button });
            ui.window()
                .dispatch_event(WindowEvent::PointerReleased { position, button });
            assert_eq!(clicked.borrow().as_str(), "hub-send", "{width} {mode}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn workspace_tabs_keep_their_sessions_and_only_close_the_requested_tab() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    ui.window().set_size(slint::LogicalSize::new(1160., 700.));
    let (tx, _) = mpsc::channel(8);
    let mut app = State::new(None, Catalog::default(), tx);
    let p = ui.global::<Platform>();
    let first = views::offline_tab(&mut app, &ui, "a", false);
    let second = views::offline_tab(&mut app, &ui, "b", false);
    app.act(&ui, "hub-ai", "")?;
    p.set_prompt("draft".into());
    for tab in ["hub-logs", "hub-vault", "hub-ai", "hub-ai"] {
        app.act(&ui, tab, "")?;
        assert_eq!(ui.get_active_tab(), tab);
    }
    assert_eq!(ui.get_tabs().row_count(), 5);
    app.act(&ui, "close", &first)?;
    app.act(&ui, "hub-close", "hub-logs")?;
    assert_eq!(ui.get_active_tab(), "hub-ai");
    assert_eq!(ui.get_tabs().row_count(), 3);
    app.act(&ui, "cycle", "next")?;
    assert_eq!(ui.get_active_tab(), "hub-vault");
    app.act(&ui, "cycle", "prev")?;
    assert_eq!(ui.get_active_tab(), "hub-ai");
    app.act(&ui, "new", "")?;
    assert_eq!(ui.get_chat_width(), 0.);
    assert!(!ui.get_tool_full());
    assert!(p.get_ai_tab());
    app.act(&ui, "cancel", "")?;
    app.act(&ui, "hub-ai", "")?;
    assert_eq!(p.get_prompt(), "draft");
    app.act(&ui, "hub-close", "hub-ai")?;
    assert!(p.get_prompt().is_empty());
    assert!(p.get_vault_tab());
    assert_eq!(ui.get_active_tab(), second);
    assert_eq!(app.tabs.len(), 1);
    Ok(())
}

#[tokio::test]
async fn terminal_and_inspector_never_share_the_chat_column() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let (tx, _) = mpsc::channel(8);
    let mut app = State::new(None, Catalog::default(), tx);
    let ssh = views::offline_tab(&mut app, &ui, "a", false);
    app.act(&ui, "hub-dock", "")?;
    for width in [1440., 1160., 900., 899., 640., 1060.] {
        ui.window().set_size(slint::LogicalSize::new(width, 480.));
        if width < 900. {
            assert!(ui.get_tool_full());
            assert_eq!(ui.get_active_tab(), "hub-ai");
            assert_eq!(ui.get_chat_width(), 0.);
            continue;
        }
        assert_eq!(ui.get_active_tab(), ssh);
        assert!(ui.get_work_width() >= 520.);
        assert!((ui.get_work_width() + ui.get_chat_width() - width).abs() < 0.1);
        let chat = ui.get_chat_width();
        assert!(chat >= 380.);
        ui.set_dialog("Inspector".into());
        ui.set_purpose("edit".into());
        assert_eq!(ui.get_chat_width(), 0.);
        assert!(ui.get_work_width() <= width - 340.);
        ui.set_picker("Picker".into());
        ui.set_dialog("".into());
        assert_eq!(ui.get_chat_width(), 0.);
        ui.set_picker("".into());
        assert_eq!(ui.get_chat_width(), chat);
    }
    app.act(&ui, "hub-close", "hub-ai")?;
    assert_eq!(ui.get_surface_w(), 1060);
    assert_eq!(ui.get_active_tab(), ssh);
    Ok(())
}

#[test]
fn selected_vault_survives_restart_and_existing_records_stay_separate() -> Result<()> {
    let vaults = ["one", "two"]
        .into_iter()
        .map(|name| Connection {
            device: name.into(),
            token: format!("my.{}", tero_vault::random()),
            cursor: [(format!("host/{name}"), (1, String::new()))].into(),
            ..Default::default()
        })
        .collect();
    let saved = Saved {
        active_device: "two".into(),
        paused: true,
        vaults,
        ..Default::default()
    };
    let hub = Hub::load(&Catalog {
        local_platform: serde_json::to_value(saved)?,
        ..Default::default()
    });
    assert_eq!(hub.vault, 1);
    assert!(hub.saved.paused);
    assert_eq!(hub.other_records("two"), ["host/one".to_owned()].into());
    Ok(())
}
#[tokio::test]
async fn chat_grants_are_temporary_and_streaming_is_scoped() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let p = ui.global::<Platform>();
    let server = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = server.local_addr()?;
    let (tx, mut rx) = mpsc::channel(24);
    let h = Host {
        id: "demo".into(),
        addr: "127.0.0.1".into(),
        user: "test".into(),
        port: 22,
        name: "Demo".into(),
        ..Default::default()
    };
    let mut app = State::new(
        None,
        Catalog {
            hosts: vec![h],
            ..Default::default()
        },
        tx,
    );
    ui.set_chosen("demo".into());
    app.act(&ui, "hub-ai", "")?;
    app.act(&ui, "hub-settings", "")?;
    app.act(&ui, "hub-provider", "Custom")?;
    p.set_url(format!("http://{addr}/v1").into());
    p.set_ai_model("fixture".into());
    app.act(&ui, "hub-save", "")?;
    let api = tokio::spawn(async move {
        let (mut client, _) = server.accept().await.unwrap();
        // The loopback HTTP Host header can start with the same digits as the
        // SSH address. Only the JSON body is sent to the model.
        let mut bytes = [0; 8192];
        let mut used = 0;
        let body = loop {
            let count = client.read(&mut bytes[used..]).await.unwrap();
            assert_ne!(count, 0, "Incomplete HTTP request");
            used += count;
            if let Some(start) = bytes[..used].windows(4).position(|w| w == b"\r\n\r\n") {
                let headers = std::str::from_utf8(&bytes[..start]).unwrap();
                let length = headers
                    .lines()
                    .filter_map(|line| line.split_once(':'))
                    .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                    .unwrap()
                    .1
                    .trim()
                    .parse::<usize>()
                    .unwrap();
                if used >= start + 4 + length {
                    break serde_json::from_slice::<Value>(&bytes[start + 4..start + 4 + length])
                        .unwrap();
                }
            }
        };
        assert!(body["messages"].to_string().contains("hello"));
        // Chat can ask for input or show a plan but cannot access SSH or the web.
        assert_eq!(
            body["tools"][0]["function"]["parameters"]["properties"]["operation"]["enum"],
            json!(["ask", "plan"])
        );
        assert!(!body.to_string().contains("127.0.0.1"));
        client
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
            )
            .await
            .unwrap();
        for chunk in ["abc", "def"] {
            let event = json!({"choices":[{"delta":{"content":chunk}}]});
            client
                .write_all(format!("data: {event}\n\n").as_bytes())
                .await
                .unwrap();
        }
    });
    p.set_prompt("hello".into());
    app.act(&ui, "hub-send", "")?;
    while p.get_busy() {
        app.handle(
            &ui,
            tokio::time::timeout(Duration::from_secs(5), rx.recv())
                .await?
                .unwrap(),
        )?;
    }
    api.await?;
    assert_eq!(app.hub.saved.chats[0].turns.last().unwrap().text, "abcdef");
    assert!(app.c.portable().local_platform.is_null());
    app.act(&ui, "hub-mode", "Full Access")?;
    assert_eq!(p.get_mode(), "Chat");
    app.act(&ui, "hub-allow", "")?;
    assert_eq!(p.get_mode(), "Full Access");
    let generation = app.hub.generation;
    app.act(&ui, "hub-close", "")?;
    assert_eq!(p.get_mode(), "Chat");
    app.hub_update(&ui, Update::Text(generation, "late".into()))?;
    assert_eq!(app.hub.saved.chats[0].turns.last().unwrap().text, "abcdef");
    Ok(())
}
#[tokio::test]
async fn hidden_log_updates_are_discarded() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let p = ui.global::<Platform>();
    let (tx, _) = mpsc::channel(8);
    let mut app = State::new(None, Catalog::default(), tx);
    app.act(&ui, "hub-logs", "")?;
    let n = app.hub.log_id;
    app.hub_update(
        &ui,
        Update::Log(n, false, Ok("Failed password\nAccepted publickey".into())),
    )?;
    assert_eq!(p.get_lines().row_count(), 2);
    p.set_query("failed".into());
    app.act(&ui, "hub-filter", "")?;
    assert_eq!(p.get_lines().row_count(), 1);
    app.act(&ui, "hub-close", "")?;
    app.hub_update(&ui, Update::Log(n, false, Ok("late".into())))?;
    assert!(!app.hub.logs.contains("late"));
    Ok(())
}
