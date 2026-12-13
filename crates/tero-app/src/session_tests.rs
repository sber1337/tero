use super::*;

#[test]
fn settings_stay_at_the_bottom_of_both_sidebar_modes() -> Result<()> {
    use slint::platform::{PointerEventButton, WindowEvent};

    i_slint_backend_testing::init_no_event_loop();
    for (width, height) in [(640., 480.), (1160., 740.)] {
        let ui = App::new()?;
        ui.window().set_size(slint::LogicalSize::new(width, height));
        let (tx, _) = mpsc::channel(8);
        let mut app = State::new(None, Catalog::default(), tx);
        let weak = ui.as_weak();
        ui.global::<Bus>().on_act(move |op, id| {
            app.act(&weak.unwrap(), &op, &id).unwrap();
        });
        for _ in 0..2 {
            let position = slint::LogicalPosition::new(30., height - 28.);
            let button = PointerEventButton::Left;
            ui.window()
                .dispatch_event(WindowEvent::PointerPressed { position, button });
            ui.window()
                .dispatch_event(WindowEvent::PointerReleased { position, button });
            assert!(ui.get_prefs_active());
            assert_eq!(ui.get_page(), "settings");
            assert_eq!(ui.get_tabs().row_count(), 1);
            ui.global::<Bus>().invoke_act("home".into(), "".into());
            ui.invoke_toggle_sidebar();
        }
    }
    Ok(())
}

#[test]
fn sidebar_reopens_from_the_compact_header() -> Result<()> {
    use slint::platform::{Key, PointerEventButton, WindowEvent};

    i_slint_backend_testing::init_no_event_loop();
    for (width, compact_x, expanded_x) in [(1160., 30., 182.), (900., 30., 182.), (640., 20., 20.)]
    {
        let ui = App::new()?;
        ui.window().set_size(slint::LogicalSize::new(width, 640.));
        let click = |x| {
            let position = slint::LogicalPosition::new(x, 26.);
            let button = PointerEventButton::Left;
            ui.window()
                .dispatch_event(WindowEvent::PointerPressed { position, button });
            ui.window()
                .dispatch_event(WindowEvent::PointerReleased { position, button });
        };
        assert_eq!(ui.get_sidebar_collapsed(), width < 940.);
        if width >= 940. {
            click(expanded_x);
        }
        for _ in 0..2 {
            assert!(ui.get_sidebar_collapsed());
            click(compact_x);
            assert!(!ui.get_sidebar_collapsed());
            click(expanded_x);
        }
        assert!(ui.get_sidebar_collapsed());
        ui.invoke_take_focus();
        for text in [Key::Control.into(), "b".into()] {
            ui.window().dispatch_event(WindowEvent::KeyPressed { text });
        }
        assert!(!ui.get_sidebar_collapsed());
        for text in ["b".into(), Key::Control.into()] {
            ui.window()
                .dispatch_event(WindowEvent::KeyReleased { text });
        }
    }
    Ok(())
}

async fn wait_for_phase(
    app: &mut State,
    ui: &App,
    rx: &mut mpsc::Receiver<Event>,
    code: i32,
) -> Result<()> {
    tokio::time::timeout(Duration::from_secs(8), async {
        while app.tabs[0].phase.code != code {
            let event = rx.recv().await.context("Session closed")?;
            app.handle(ui, event)?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
#[ignore = "Run through tests/loopback.py"]
async fn changed_host_key_then_new_password() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let (tx, mut rx) = mpsc::channel(24);
    let host = Host {
        id: uid(),
        name: "loopback".into(),
        addr: "127.0.0.1".into(),
        port: std::env::var("TERO_TEST_PORTS")?
            .split(',')
            .next()
            .unwrap()
            .parse()?,
        user: "test".into(),
        secret: "expired".into(),
        ..Host::default()
    };
    let key = std::env::var("TERO_TEST_KEY")?;
    let endpoint = host.endpoint();
    let id = host.id.clone();
    let mut c = Catalog {
        hosts: vec![host],
        ..Catalog::default()
    };
    c.prefs.mask = true;
    c.pins.insert(endpoint.clone(), "old".into());
    c.pins.insert("unrelated".into(), "untouched".into());
    let db = Store::open(std::path::Path::new(":memory:"))?;
    db.save(&c)?;
    let mut app = State::new(Some(db), c, tx);
    app.connect(&ui, &id, false)?;
    wait_for_phase(&mut app, &ui, &mut rx, 7).await?;
    let tab = app.tabs[0].id.clone();
    assert!(app.tabs[0].pending_key.is_none());
    assert!(app.tabs[0].link.is_none());
    assert!(!app.tabs[0].phase.info.contains("127.0.0.1"));
    assert_eq!(app.tabs[0].phase.previous, "old");
    assert_eq!(app.tabs[0].phase.fingerprint, key.as_str());
    assert!(ui.get_dialog().is_empty());
    app.act(&ui, "close", &tab)?;
    assert!(app.tabs.is_empty());
    assert_eq!(app.c.pins[&endpoint], "old");
    assert_eq!(app.db.as_ref().unwrap().load()?.unwrap().pins, app.c.pins);
    assert!(app.act(&ui, "accept-changed-key", &tab).is_err());

    app.connect(&ui, &id, false)?;
    wait_for_phase(&mut app, &ui, &mut rx, 7).await?;
    let tab = app.tabs[0].id.clone();
    app.c.pins.insert(endpoint.clone(), "another-tab".into());
    app.act(&ui, "accept-changed-key", &tab)?;
    assert_eq!(app.c.pins[&endpoint], "another-tab");
    assert_eq!(app.tabs[0].phase.code, 7);
    app.c.pins.insert(endpoint.clone(), "old".into());
    app.act(&ui, "accept-changed-key", &tab)?;
    wait_for_phase(&mut app, &ui, &mut rx, 6).await?;
    assert_eq!(app.tabs.len(), 1);
    assert_eq!(app.c.pins[&endpoint], key);
    assert_eq!(app.c.pins["unrelated"], "untouched");
    assert_eq!(app.db.as_ref().unwrap().load()?.unwrap().pins, app.c.pins);

    let tab = app.tabs[0].id.clone();
    app.act(&ui, "edit-session", &tab)?;
    app.dialog.values[4] = "local-fixture".into();
    app.act(&ui, "save-connect", "")?;
    wait_for_phase(&mut app, &ui, &mut rx, 0).await?;
    assert!(app.tabs[0].link.is_some());
    assert_eq!(app.tabs.len(), 1);
    assert_eq!(app.c.pins[&endpoint], key);
    Ok(())
}

#[tokio::test]
#[ignore = "Run through tests/loopback.py"]
async fn loopback_zip_and_direct_transfers() -> Result<()> {
    let host = Host {
        id: uid(),
        name: "loopback".into(),
        addr: "127.0.0.1".into(),
        port: std::env::var("TERO_TEST_PORTS")?
            .split(',')
            .next()
            .unwrap()
            .parse()?,
        user: "test".into(),
        secret: "local-fixture".into(),
        ..Host::default()
    };
    let pins = [(host.endpoint(), std::env::var("TERO_TEST_KEY")?)].into();
    let link = Arc::new(Session::connect(&[host], &pins, false).await?);
    let s = link.sftp().await?;
    let dir = tempfile::tempdir()?;
    let recv = tempfile::tempdir()?;
    let names: Vec<_> = (0..10).map(|i| format!("file{i}.txt")).collect();
    for name in &names {
        std::fs::write(dir.path().join(name), name.as_bytes())?
    }
    let (tx, _rx) = mpsc::channel(24);
    let local = || batch::Source {
        root: dir.path().to_owned(),
        remote: "/".into(),
        download: false,
    };
    let remote = || batch::Source {
        root: recv.path().to_owned(),
        remote: "/".into(),
        download: true,
    };
    let plan = local().plan(None, names.clone()).await?;
    assert!(plan.ask());
    plan.run(link.clone(), false, &tx, 1).await?;
    assert_eq!(s.metadata("/file1.txt").await?.len(), 9);
    remote()
        .plan(Some(&s), names.clone())
        .await?
        .run(link.clone(), true, &tx, 2)
        .await?;
    let mut zip = zip::ZipArchive::new(std::fs::File::open(recv.path().join("Tero.zip"))?)?;
    assert_eq!(zip.len(), 10);
    assert_eq!(zip.by_name("file2.txt")?.size(), 9);
    remote()
        .plan(Some(&s), vec![names[0].clone()])
        .await?
        .run(link.clone(), false, &tx, 3)
        .await?;
    assert_eq!(
        std::fs::read_to_string(recv.path().join("file0.txt"))?,
        "file0.txt"
    );
    local()
        .plan(None, names)
        .await?
        .run(link, true, &tx, 4)
        .await?;
    assert!(s.metadata("/Tero.zip").await?.len() > 100);
    Ok(())
}

#[tokio::test]
async fn deleting_folder_preserves_servers_memberships_and_sessions() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let (tx, _) = mpsc::channel(8);
    let db = Store::open(std::path::Path::new(":memory:"))?;
    let mut c = Catalog {
        groups: vec!["one".into(), "two".into(), "empty".into()],
        ..Default::default()
    };
    c.folder_styles.insert("one".into(), Default::default());
    for (id, primary, extra) in [
        ("a", "one", None),
        ("b", "one", Some("two")),
        ("c", "two", Some("one")),
    ] {
        c.hosts.push(Host {
            id: id.into(),
            name: id.into(),
            group: primary.into(),
            extra_groups: extra.into_iter().map(String::from).collect(),
            favorite: id == "a",
            ..Default::default()
        });
    }
    db.save(&c)?;
    let mut app = State::new(Some(db), c, tx);
    let tab = views::offline_tab(&mut app, &ui, "a", false);
    app.act(&ui, "nav", "g:one")?;
    app.act(&ui, "folder-style", "g:one")?;
    app.act(&ui, "folder-delete", "")?;
    assert!(ui.get_warning());
    app.act(&ui, "cancel", "")?;
    assert_eq!(app.nav, "g:one");
    assert_eq!(ui.get_hosts().row_count(), 3);
    assert!(app.c.folder_styles.contains_key("one"));

    app.act(&ui, "folder-style", "g:one")?;
    app.act(&ui, "folder-delete", "")?;
    app.act(&ui, "submit", "")?;
    assert_eq!(app.nav, "all");
    assert_eq!(ui.get_hosts().row_count(), 3);
    assert_eq!(app.tabs[0].id, tab);
    assert!(app.act(&ui, "folder-style", "g:one").is_err());
    let saved = app.db.as_ref().unwrap().load()?.unwrap();
    assert_eq!(saved.groups, ["two", "empty"]);
    assert!(!saved.folder_styles.contains_key("one"));
    assert!(saved.hosts.iter().all(|h| !h.in_group("one")));
    assert!(saved.host("a")?.group.is_empty() && saved.host("a")?.favorite);
    assert_eq!(saved.host("b")?.group, "two");
    assert_eq!(saved.host("c")?.group, "two");

    app.act(&ui, "nav", "fav")?;
    app.act(&ui, "folder-style", "g:empty")?;
    app.act(&ui, "folder-delete", "")?;
    app.act(&ui, "submit", "")?;
    assert_eq!(app.nav, "fav");
    assert_eq!(app.c.groups, ["two"]);
    assert_eq!(app.c.hosts.len(), 3);
    Ok(())
}

#[test]
fn catalog_and_palette_use_existing_profiles() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let (tx, _) = mpsc::channel(8);
    let mut c = Catalog::default();
    c.hosts.push(Host {
        id: "a".into(),
        name: "node-192.0.2.1".into(),
        addr: "192.0.2.1".into(),
        user: "dev".into(),
        port: 22,
        os: "ubuntu".into(),
        group: "one".into(),
        ..Host::default()
    });
    c.prefs.mask = true;
    c.groups.push("one".into());
    let mut app = State::new(None, c, tx);
    app.render(&ui);
    app.act(&ui, "group", "")?;
    app.dialog.values[0] = "two".into();
    app.act(&ui, "field", "1")?;
    app.act(&ui, "submit", "")?;
    assert!(app.c.hosts[0].in_group("two") && app.c.hosts[0].in_group("one"));
    app.act(&ui, "nav", "all")?;
    assert_eq!(ui.get_hosts().row_count(), 1);
    assert_eq!(ui.get_folders().row_count(), 2);
    assert_eq!(ui.get_folders().row_data(0).unwrap().count, 1);
    app.act(&ui, "folder-style", "g:one")?;
    app.dialog.values = vec!["123".into(), "star".into()];
    assert!(app.act(&ui, "submit", "").is_err());
    app.dialog.values[0] = "#ade9fc".into();
    app.act(&ui, "submit", "")?;
    let restored: Catalog = serde_json::from_slice(&serde_json::to_vec(&app.c)?)?;
    assert_eq!(restored.folder_styles["one"].color, "#ADE9FC");
    assert_eq!(restored.folder_styles["one"].icon, "star");
    app.act(&ui, "members", "g:two")?;
    assert_eq!(app.dialog.values[0], "1");
    app.act(&ui, "cancel", "")?;
    app.act(&ui, "folder-toggle", "")?;
    assert_eq!(ui.get_folders().row_count(), 0);
    app.act(&ui, "nav", "fav")?;
    app.act(&ui, "members", "")?;
    app.act(&ui, "field", "0")?;
    app.act(&ui, "submit", "")?;
    assert_eq!(app.c.hosts.len(), 1);
    assert!(app.c.hosts[0].favorite);
    app.act(&ui, "palette", "")?;
    app.act(&ui, "palette-filter", "ubuntu")?;
    let item = ui.get_results().row_data(0).unwrap();
    assert!(!item.title.contains("192.0.2.1") && !item.subtitle.contains("192.0.2.1"));
    assert!(item.pic.size().width > 0);
    app.act(&ui, "cancel", "")?;
    app.act(&ui, "zoom", "+")?;
    assert_eq!(ui.get_pt(), 16);
    app.act(&ui, "zoom", "0")?;
    assert_eq!(ui.get_pt(), 15);
    app.act(&ui, "style-theme", "4")?;
    assert_eq!(ui.global::<Studio>().get_title(), "Tokyo Night");
    Ok(())
}

#[tokio::test]
#[ignore = "Run through tests/loopback.py"]
async fn nested_terminal_workspace() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    ui.window().set_size(slint::LogicalSize::new(1200., 760.));
    let (tx, mut rx) = mpsc::channel(128);
    let mut c = Catalog::default();
    let host = Host {
        id: uid(),
        name: "loopback".into(),
        addr: "127.0.0.1".into(),
        port: std::env::var("TERO_TEST_PORTS")?
            .split(',')
            .next()
            .unwrap()
            .parse()?,
        user: "test".into(),
        secret: "local-fixture".into(),
        ..Host::default()
    };
    let id = host.id.clone();
    c.pins
        .insert(host.endpoint(), std::env::var("TERO_TEST_KEY")?);
    c.hosts.push(host);
    let mut app = State::new(None, c, tx);
    app.render(&ui);
    app.connect(&ui, &id, false)?;
    wait_for_phase(&mut app, &ui, &mut rx, 0).await?;
    let first = ui.get_focused();
    app.act(&ui, "split-default", &first)?;
    let second = ui.get_focused();
    app.act(&ui, "split-y", &second)?;
    let third = ui.get_focused();
    tokio::time::timeout(Duration::from_secs(8), async {
        while app.tabs.iter().any(|t| t.link.is_none()) {
            app.handle(&ui, rx.recv().await.context("SSH")?)?;
        }
        Ok::<(), anyhow::Error>(())
    })
    .await??;
    app.paint(&ui);
    let tiles = ui.get_tiles();
    assert_eq!(tiles.row_count(), 3);
    assert_eq!(ui.get_dividers().row_count(), 2);
    assert!(tiles.row_data(0).unwrap().h > tiles.row_data(2).unwrap().h);
    app.act(&ui, "tile-focus", "up")?;
    assert_eq!(ui.get_focused(), second);
    app.act(&ui, "tile-max", "")?;
    app.paint(&ui);
    assert_eq!(ui.get_tiles().row_count(), 1);
    app.act(&ui, "tile-max", "")?;
    app.act(&ui, "home", "")?;
    app.act(&ui, "tab", &third)?;
    app.paint(&ui);
    assert_eq!(ui.get_tiles().row_count(), 3);
    app.act(&ui, "tile-detach", "")?;
    app.paint(&ui);
    assert_eq!(ui.get_tiles().row_count(), 1);
    app.act(&ui, "tab", &first)?;
    app.activate_tab(&ui, &third, true)?;
    assert_eq!(ui.get_focused(), third);
    assert!(app.tiling.together(&first, &third));
    assert!(!app.tiling.together(&second, &third));
    assert!(app.tab(&second)?.link.is_some());
    app.act(&ui, "tile-focus", "")?;
    assert_eq!(ui.get_focused(), first);
    app.activate_tab(&ui, &second, true)?;
    assert!(app.tiling.together(&first, &second));
    app.act(&ui, "tab", &first)?;
    app.act(&ui, "tile-join", &third)?;
    app.act(&ui, "close", &second)?;
    app.paint(&ui);
    assert_eq!(ui.get_tiles().row_count(), 2);
    assert_eq!(ui.get_focused(), third);
    app.act(&ui, "lua", "")?;
    let draft = ui.global::<LuaUi>();
    assert!(draft.get_valid());
    assert_eq!(draft.get_panes().row_count(), 3);
    let sample = draft.get_source();
    draft.set_source("return {workspace={panes=0}}".into());
    assert!(app.act(&ui, "lua-check", "").is_err());
    assert!(!draft.get_valid());
    draft.set_source(sample.clone());
    app.act(&ui, "lua-check", "")?;
    app.act(&ui, "lua-current", "")?;
    assert_eq!(draft.get_panes().row_count(), 2);
    app.act(&ui, "cancel", "")?;
    assert_eq!(app.dialog.kind, "discard-lua");
    app.act(&ui, "submit", "")?;
    assert!(!ui.get_lua_active());
    app.style = profile::Style::parse(&sample, 0)?;
    app.act(&ui, "tile-restore", "")?;
    tokio::time::timeout(Duration::from_secs(8), async {
        while app.tabs.iter().any(|t| t.link.is_none()) {
            app.handle(&ui, rx.recv().await.context("SSH")?)?;
        }
        Ok::<(), anyhow::Error>(())
    })
    .await??;
    app.paint(&ui);
    assert_eq!(ui.get_tiles().row_count(), 3);
    app.act(&ui, "tile-rotate", "")?;
    app.act(&ui, "tile-balance", "")?;
    let added = app
        .tabs
        .iter()
        .find(|t| first != t.id && third != t.id)
        .unwrap()
        .id
        .clone();
    app.act(&ui, "close", &added)?;
    app.act(&ui, "tab", &third)?;
    let actions = Rc::new(RefCell::new(Vec::new()));
    let recorded = actions.clone();
    ui.global::<Bus>()
        .on_act(move |op, _| recorded.borrow_mut().push(op.to_string()));
    use slint::platform::{Key, WindowEvent};
    for (letter, action) in [
        ("L", "lua"),
        ("X", "tile-rotate"),
        ("G", "tile-balance"),
        ("P", "prompt"),
    ] {
        let keys: [slint::SharedString; 3] =
            [Key::Control.into(), Key::Shift.into(), letter.into()];
        for text in keys.iter().cloned() {
            ui.window().dispatch_event(WindowEvent::KeyPressed { text });
        }
        for text in keys.into_iter().rev() {
            ui.window()
                .dispatch_event(WindowEvent::KeyReleased { text });
        }
        assert_eq!(actions.borrow().last().map(String::as_str), Some(action));
    }
    app.act(&ui, "prompt", "")?;
    app.act(&ui, "prompt-style", "2")?;
    app.act(&ui, "prompt-flag", "5")?;
    assert!(
        !ui.global::<PromptUi>()
            .get_command()
            .contains("symbolic-ref")
    );
    assert!(app.c.host(&id)?.bash.is_none());
    ui.global::<PromptUi>().set_saved(true);
    app.act(&ui, "prompt-open", "")?;
    assert_eq!(app.tabs.len(), 3);
    assert_ne!(ui.get_focused(), third);
    assert_eq!(
        app.c.host(&id)?.bash.unwrap().style,
        tero_core::PromptStyle::Frame
    );
    assert!(app.c.portable().host(&id)?.bash.is_none());
    assert!(app.tab(&third)?.link.is_some());
    assert!(app.tab(&third)?.bash.is_none());
    Ok(())
}

#[tokio::test]
#[ignore = "Run through tests/loopback.py"]
async fn saved_workspaces_and_graphics() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    ui.window().set_size(slint::LogicalSize::new(1024., 720.));
    let (tx, mut rx) = mpsc::channel(128);
    let mut c = Catalog::default();
    for (n, p) in std::env::var("TERO_TEST_PORTS")?
        .split(',')
        .take(2)
        .enumerate()
    {
        let h = Host {
            id: uid(),
            name: format!("local-{n}"),
            addr: "127.0.0.1".into(),
            port: p.parse()?,
            user: "test".into(),
            secret: "local-fixture".into(),
            ..Host::default()
        };
        c.pins.insert(h.endpoint(), std::env::var("TERO_TEST_KEY")?);
        c.hosts.push(h);
    }
    let id = c.hosts[0].id.clone();
    let mut app = State::new(None, c, tx);
    app.render(&ui);
    app.act(&ui, "desk-new", "")?;
    app.dialog.values[0] = "grid".into();
    app.dialog.values[1] = "1".into();
    app.dialog.values[2] = "1".into();
    app.act(&ui, "submit", "")?;
    assert_eq!(app.tabs.len(), 2);
    assert_eq!(app.c.workspaces["grid"].count(), 2);
    assert!(app.c.portable().workspaces.is_empty());
    tokio::time::timeout(Duration::from_secs(8), async {
        while app.tabs.iter().any(|t| t.link.is_none()) {
            app.handle(&ui, rx.recv().await.context("SSH")?)?;
        }
        Ok::<(), anyhow::Error>(())
    })
    .await??;
    let first = app.tabs[0].id.clone();
    let next = app.tabs[1].id.clone();
    app.paint(&ui);
    let source = ui.get_tiles().row_data(0).unwrap();
    let dest = ui.get_tiles().row_data(1).unwrap();
    app.swap_panes(&ui, &first, dest.x + 1 - source.x, dest.y + 1 - source.y);
    assert_eq!(ui.get_tiles().row_data(0).unwrap().id, next);
    app.swap_panes(&ui, &first, source.x + 1 - dest.x, source.y + 1 - dest.y);
    assert_eq!(ui.get_tiles().row_data(0).unwrap().id, first);
    app.act(&ui, "tab", &next)?;
    app.act(&ui, "tile-rotate", "")?;
    app.act(&ui, "tile-size", "down")?;
    app.act(&ui, "desk-all", "")?;
    app.dialog.values[0] = "custom".into();
    app.act(&ui, "submit", "")?;
    let saved = &app.c.workspaces["custom"];
    assert_eq!(saved.focus, 1);
    let shape = saved.groups[0].steps.clone();
    let store = Store::open(std::path::Path::new(":memory:"))?;
    store.save(&app.c)?;
    assert_eq!(
        store.load()?.unwrap().workspaces["custom"].groups[0].steps,
        shape
    );
    app.act(&ui, "desk-view", "custom")?;
    app.act(&ui, "submit", "")?;
    assert_eq!(app.tabs.len(), 4);
    assert_eq!(ui.get_focused(), app.tabs[3].id);
    assert_eq!(app.tiling.snapshot(&ui.get_focused()), shape);
    app.act(&ui, "tab", &first)?;
    app.act(&ui, "gfx-vnc", &id)?;
    app.dialog.values[0] = std::env::var("TERO_TEST_VNC")?;
    app.act(&ui, "submit", "")?;
    let tid = ui.get_focused().to_string();
    assert_eq!(app.tiling.siblings(&tid).len(), 3);
    tokio::time::timeout(Duration::from_secs(8), async {
        let mut frames = 0;
        loop {
            let e = rx.recv().await.context("VNC")?;
            if let Event::Picture(_, f, _) = &e {
                frames += 1;
                assert_eq!((f.width, f.height), (480, 300));
                if frames == 2 {
                    assert_eq!(&f.pixels[..4], &[222, 111, 12, 255]);
                }
            }
            if let Event::Graphic(_, false) = &e {
                bail!("VNC closed")
            }
            app.handle(&ui, e)?;
            app.paint(&ui);
            if frames == 2 {
                break;
            }
            if frames == 1 {
                let view = app.tab(&tid)?.graphic.as_ref().unwrap();
                view.pointer(1, 11, 11);
                view.pointer(0, 11, 11);
                view.key(0, "a");
            }
        }
        Ok::<(), anyhow::Error>(())
    })
    .await??;
    assert!(
        ui.get_tiles()
            .iter()
            .any(|t| t.vnc && t.picture.size().width == 480)
    );
    app.act(&ui, "close", &tid)?;
    assert!(app.tab(&first)?.link.is_some());
    let link = app.tab(&first)?.link.clone().unwrap();
    // A disposable display validates both the preflight and the forwarded setup.
    tokio::time::timeout(Duration::from_secs(10), async {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut local = None;
        for i in (50..100).rev() {
            if let Ok(listener) = tokio::net::TcpListener::bind(("127.0.0.1", 6000 + i)).await {
                local = Some((listener, i));
                break;
            }
        }
        let (listener, display) = local.context("Display")?;
        let mut data = vec![1, 0, 0, 0, 0, 2];
        data.extend(display.to_string().as_bytes());
        data.extend([0, 18]);
        data.extend(b"MIT-MAGIC-COOKIE-1");
        data.extend([0, 16]);
        data.extend([9; 16]);
        let auth = tempfile::NamedTempFile::new()?;
        std::fs::write(auth.path(), data)?;
        let local = async {
            for _ in 0..2 {
                let (mut client, _) = listener.accept().await?;
                let mut packet = [0; 48];
                client.read_exact(&mut packet).await?;
                assert_eq!(&packet[32..], &[9; 16]);
                client.write_u8(1).await?;
            }
            Ok::<(), anyhow::Error>(())
        };
        let remote = async {
            let (mut shell, _permit) = link.x11_shell(display, auth.path()).await?;
            while let Some(m) = shell.wait().await {
                if let tero_ssh::Message::Data { data } = m
                    && String::from_utf8_lossy(&data).contains("X11-OK")
                {
                    return Ok::<(), anyhow::Error>(());
                }
            }
            bail!("No X11 reply")
        };
        tokio::try_join!(local, remote)?;
        Ok::<(), anyhow::Error>(())
    })
    .await??;
    Ok(())
}

#[test]
fn independent_file_search_and_mcp_tab() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let (tx, _) = mpsc::channel(8);
    let mut app = State::new(None, Catalog::default(), tx);
    ui.set_focused("test-tab".into());
    app.file_preview(&ui);
    let remote = ui.get_remote_files().row_count();
    app.act(&ui, "fs-filter", "lMAIN.PY")?;
    assert_eq!(ui.get_local_files().row_count(), 2);
    assert_eq!(ui.get_remote_files().row_count(), remote);
    let py = ui.get_local_files().row_data(1).unwrap();
    assert!(py.pic.size().width > 0);
    app.act(&ui, "fs-all", "l")?;
    assert_eq!(ui.get_local_picked(), 1);
    app.act(&ui, "fs-filter", "r.js")?;
    assert_eq!(ui.get_remote_files().row_count(), 2);
    assert_eq!(ui.get_local_picked(), 1);
    app.act(&ui, "agents", "")?;
    assert!(!ui.get_browser() && ui.get_mcp_active());
    app.act(&ui, "cancel", "")?;
    assert!(ui.get_browser() && !ui.get_mcp_active());
    assert_eq!(ui.get_local_picked(), 1);
    app.act(&ui, "fs-filter", "l")?;
    assert_eq!(ui.get_local_picked(), 0);
    assert!(ui.get_local_files().row_count() > 2);
    assert_eq!(ui.get_remote_files().row_count(), 2);
    Ok(())
}

#[test]
fn workspace_tabs_keep_separate_drafts_and_overlays() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let (tx, _) = mpsc::channel(8);
    let mut app = State::new(None, Catalog::default(), tx);
    app.act(&ui, "appearance", "")?;
    let prefs = ui.global::<Draft>();
    prefs.set_font("Draft font".into());
    prefs.set_dirty(true);
    app.act(&ui, "lua", "")?;
    let editor = ui.global::<LuaUi>();
    assert!(editor.get_resume() && ui.get_lua_active() && !ui.get_prefs_active());
    assert!(!editor.get_dirty() && ui.get_dialog().is_empty());
    let source = "return { workspace = { panes = 2 } }";
    editor.set_source(source.into());
    app.act(&ui, "agents", "")?;
    assert!(!ui.get_lua_active() && ui.get_mcp_active());
    app.act(&ui, "cancel", "")?;
    assert!(!ui.get_mcp_active() && ui.get_lua_active());
    app.act(&ui, "cycle", "prev")?;
    assert!(ui.get_prefs_active() && !ui.get_lua_active());
    assert_eq!(prefs.get_font(), "Draft font");
    app.act(&ui, "cycle", "next")?;
    assert!(ui.get_lua_active() && !ui.get_prefs_active());
    assert_eq!(editor.get_source(), source);
    app.act(&ui, "lua-close", "")?;
    assert_eq!(app.dialog.kind, "discard-lua");
    app.act(&ui, "cancel", "")?;
    assert!(ui.get_lua_active() && editor.get_dirty());
    app.act(&ui, "lua-close", "")?;
    app.act(&ui, "submit", "")?;
    assert!(ui.get_prefs_active() && !editor.get_resume() && prefs.get_dirty());
    app.act(&ui, "home", "")?;
    app.act(&ui, "lua", "")?;
    app.act(&ui, "close-prefs", "")?;
    app.act(&ui, "submit", "")?;
    assert!(ui.get_lua_active() && ui.get_page().is_empty());
    app.act(&ui, "lua-close", "")?;
    assert!(!ui.get_lua_active() && !ui.get_prefs_active());
    Ok(())
}

#[test]
fn sidebar_navigation_preserves_tabs_and_filters() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    ui.window().set_size(slint::LogicalSize::new(1160., 700.));
    let (tx, _) = mpsc::channel(8);
    let mut app = State::new(None, Catalog::default(), tx);
    let mcp = ui.global::<Mcp>();
    let editor = ui.global::<LuaUi>();
    for collapsed in [false, true] {
        let w = ui.get_surface_w();
        app.act(&ui, "lua", "")?;
        editor.set_source("return { size = 17 }".into());
        app.act(&ui, "agents", "")?;
        app.act(&ui, "agent-search", "lua")?;
        assert!(ui.get_mcp_active() && ui.get_mcp_open() && !ui.get_lua_active());
        assert_eq!(w, ui.get_surface_w());
        app.act(&ui, "nav", "fav")?;
        assert!(!ui.get_mcp_active() && ui.get_mcp_open());
        assert_eq!(ui.get_category(), "fav");
        app.act(&ui, "cycle", "prev")?;
        assert!(ui.get_mcp_active());
        assert_eq!(mcp.get_query(), "lua");
        app.act(&ui, "cycle", "prev")?;
        assert!(ui.get_lua_active() && !ui.get_mcp_active());
        assert_eq!(editor.get_source(), "return { size = 17 }");
        app.act(&ui, "agent-close", "")?;
        assert!(!ui.get_mcp_open() && ui.get_lua_active());
        assert_eq!(ui.get_sidebar_collapsed(), collapsed);
        assert_eq!(w, ui.get_surface_w());
        ui.invoke_toggle_sidebar();
        assert_ne!(w, ui.get_surface_w());
    }
    Ok(())
}

#[test]
fn window_placement_is_explicit() -> Result<()> {
    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    let (tx, _) = mpsc::channel(8);
    let mut app = State::new(None, Catalog::default(), tx);
    for (action, expected) in [
        ("new", Presentation::Inspector),
        ("agent-edit", Presentation::Inspector),
        ("menu", Presentation::Menu),
        ("fs-info", Presentation::Menu),
        ("agent-confirm", Presentation::Wide),
        ("fs-save", Presentation::Wide),
        ("delete", Presentation::Modal),
        ("style", Presentation::Modal),
        ("discard-prefs", Presentation::Modal),
        ("fs-create", Presentation::Modal),
    ] {
        app.sheet(&ui, action, "", "Test", "", "", vec![]);
        assert_eq!(ui.get_presentation(), expected, "{action}");
        app.dismiss(&ui);
    }
    Ok(())
}

#[tokio::test]
async fn drag_mixed_tabs_and_restore_sidebar() -> Result<()> {
    use slint::platform::{PointerEventButton, WindowEvent};

    i_slint_backend_testing::init_no_event_loop();
    let ui = App::new()?;
    ui.window().set_size(slint::LogicalSize::new(1440., 800.));
    let (tx, _) = mpsc::channel(8);
    let state = Rc::new(RefCell::new(State::new(None, Catalog::default(), tx)));
    bind_tab_order(&ui, &state);
    ui.invoke_toggle_sidebar();
    let mut app = state.borrow_mut();
    let a = views::offline_tab(&mut app, &ui, "a", false);
    let b = views::offline_tab(&mut app, &ui, "b", false);
    assert_eq!(ui.get_surface_w(), 1440);
    app.file_preview(&ui);
    assert_eq!(ui.get_surface_w(), 1440);
    app.act(&ui, "lua", "")?;
    assert_eq!(ui.get_surface_w(), 1380);
    app.act(&ui, "agents", "")?;
    app.act(&ui, "tab", &b)?;
    drop(app);
    let drag = |from: i32, to: i32| {
        // At this width, slots are 178 dp wide after the pinned Servers button.
        let at = |i| slint::LogicalPosition::new(160. + i as f32 * 178., 26.);
        let button = PointerEventButton::Left;
        ui.window().dispatch_event(WindowEvent::PointerPressed {
            position: at(from),
            button,
        });
        ui.window()
            .dispatch_event(WindowEvent::PointerMoved { position: at(to) });
        ui.window().dispatch_event(WindowEvent::PointerReleased {
            position: at(to),
            button,
        });
    };
    let ids = || {
        ui.get_tabs()
            .iter()
            .map(|t| t.id.to_string())
            .collect::<Vec<_>>()
    };
    drag(2, 0);
    assert_eq!(ids(), ["sftp", &a, &b, "lua", "agents"]);
    drag(4, 2);
    drag(1, 4);
    let mut app = state.borrow_mut();
    app.render(&ui);
    assert_eq!(ids(), ["sftp", "agents", &b, "lua", &a]);
    assert_eq!(ui.get_session_count(), 2);
    assert_eq!(ui.get_active_tab(), b);
    assert_eq!(app.tabs[0].id, b);
    app.act(&ui, "cycle", "prev")?;
    assert!(ui.get_mcp_active());
    app.act(&ui, "cycle", "prev")?;
    assert!(ui.get_browser());
    assert_eq!(ui.get_surface_w(), 1440);
    app.act(&ui, "cycle", "prev")?;
    assert_eq!(ui.get_active_tab(), "");
    assert!(ui.get_sidebar_collapsed());
    assert_eq!(ui.get_surface_w(), 1380);
    ui.invoke_toggle_sidebar();
    let expanded = ui.get_surface_w();
    app.act(&ui, "tab", "sftp")?;
    assert_eq!(ui.get_surface_w(), 1440);
    app.act(&ui, "home", "")?;
    assert_eq!(ui.get_surface_w(), expanded);
    app.act(&ui, "close", "sftp")?;
    app.act(&ui, "agent-close", "")?;
    assert_eq!(ids(), [b.as_str(), "lua", &a]);
    Ok(())
}
