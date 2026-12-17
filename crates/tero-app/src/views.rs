use super::*;
use tero_ssh::Progress;

pub(super) const NAMES: &[&str] = &[
    "view-owner",
    "view-owner-ready",
    "view-hub-owner",
    "view-hub-owner-ready",
    "view-hub-ai",
    "view-hub-chat",
    "view-hub-dock",
    "view-hub-dock-small",
    "view-hub-web-review",
    "view-hub-command-review",
    "view-hub-output",
    "view-hub-output-open",
    "view-hub-output-edit",
    "view-hub-output-agent",
    "view-hub-output-question",
    "view-hub-inspector",
    "view-hub-sources",
    "view-hub-access",
    "view-hub-grant",
    "view-hub-history",
    "view-hub-servers",
    "view-hub-attach",
    "view-hub-models",
    "view-hub-dock-menu",
    "view-hub-settings",
    "view-hub-logs",
    "view-hub-vault",
    "view-hub-vault-key",
    "view-hub-vault-personal",
    "view-hub-vault-team",
    "view-hub-vault-hosts",
    "view-hub-vault-address",
    "view-hub-vault-review",
    "view-catalog-empty",
    "view-catalog-groups",
    "view-folder-fit",
    "view-folder-style",
    "view-folder-delete",
    "view-file-search",
    "view-mcp-guides",
    "view-mcp-document",
    "view-mcp-keys",
    "view-mcp-plugins",
    "view-crimson",
    "view-plugin-shortcut",
    "view-plugin-paste",
    "view-plugin-keys",
    "view-crimson-plugins",
    "view-crimson-terminal",
    "view-crimson-files",
    "view-crimson-wallpaper",
    "view-style-layout",
    "view-style-profile",
    "view-tabs-drafts",
    "view-lua-discard",
    "view-events",
    "view-log-detail",
    "view-log-filter",
    "view-group-empty",
    "view-favorites-empty",
    "view-recent-empty",
    "view-search-empty",
    "view-catalog-crowded",
    "view-sidebar-toggle",
    "view-catalog-long",
    "view-catalog-long-masked",
    "view-phase-opening",
    "view-phase-hop",
    "view-phase-verifying",
    "view-phase-authenticating",
    "view-phase-shell",
    "view-phase-first-key",
    "view-phase-first-key-masked",
    "view-phase-changed-key",
    "view-phase-changed-key-masked",
    "view-phase-reconnecting",
    "view-phase-ended",
    "view-phase-password",
    "view-phase-key",
    "view-phase-agent",
    "view-phase-shell-rejected",
    "view-phase-pty",
    "view-phase-trust-timeout",
    "view-phase-disconnected",
    "view-phase-unknown",
    "view-phase-unknown-masked",
    "view-phase-terminal",
    "view-quick-actions",
    "view-grid-eight",
    "view-grid-eight-mixed",
    "view-trust-dialog",
    "view-trust-dialog-masked",
    "view-form-new-network",
    "view-form-new-setup",
    "view-form-address",
    "view-form-user",
    "view-form-port",
    "view-form-os",
    "view-form-country",
    "view-form-route",
    "view-form-assign",
    "view-form-members",
    "view-form-members-empty",
    "view-form-find",
    "view-form-snippet",
    "view-form-proxy",
    "view-form-repo",
    "view-form-service",
    "view-form-keygen",
    "view-form-backup",
    "view-form-restore",
    "view-delete-server",
    "view-import-ssh",
    "view-replace-catalog",
    "view-discard-settings",
    "view-command-confirm",
    "view-volume-delete",
    "view-setup-confirm",
    "view-project-update",
    "view-deploy-custom",
    "view-command-result",
    "view-deploy-review",
    "view-agent-request",
    "view-files-empty",
    "view-files-busy",
    "view-files-progress",
    "view-files-upload",
    "view-files-download",
    "view-files-mkdir",
    "view-files-rename",
    "view-files-mode",
    "view-files-info",
    "view-files-edit",
    "view-sftp-picker-empty",
];

const GROUP: &str = "Серверы распределённой тестовой инфраструктуры";
const LOCAL: &str = r"C:\QA\Fixtures";
const REMOTE: &str = "/srv/qa/fixtures";
const FIRST_FP: &str = "SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
const SECOND_FP: &str = "SHA256:BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBA";

fn fixture(index: usize, long: bool, port: u16) -> Host {
    let name = if long {
        format!("Северо-западная площадка — стенд синхронизации и восстановления {index:02}")
    } else {
        format!("QA-{index:02}")
    };
    Host {
        id: format!("preview-{index}"),
        name,
        addr: "127.0.0.1".into(),
        port,
        user: "preview".into(),
        os: ["Ubuntu", "Debian", "FreeBSD"][index % 3].into(),
        country: ["DE", "JP", "BR"][index % 3].into(),
        ..Host::default()
    }
}

pub(super) fn offline_tab(app: &mut State, ui: &App, host: &str, split: bool) -> String {
    let id = format!("qa-tab-{}", app.tabs.len() + 1);
    let (tx, _) = mpsc::channel(1);
    app.tabs.push(Tab {
        graphic: None,
        phase: Phase::default(),
        pending_key: None,
        changed_key: None,
        id: id.clone(),
        host: host.into(),
        screen: Screen::new(100, 30, app.c.prefs.history),
        bash: None,
        link: None,
        tx,
        status: "SSH".into(),
        dirty: true,
        task: tokio::spawn(std::future::pending::<()>()),
    });
    app.show_tab(ui, &id, split);
    app.render(ui);
    id
}

fn session(app: &mut State, ui: &App, op: &str, host: &str, split: bool) -> Result<()> {
    let id = offline_tab(app, ui, host, split);
    let endpoint = app.c.host(host)?.endpoint();
    let event = match op {
        "view-phase-opening" => Event::Progress(id, Progress::Opening(0)),
        "view-phase-hop" => Event::Progress(id, Progress::Opening(1)),
        "view-phase-verifying" => Event::Progress(id, Progress::Verifying),
        "view-phase-authenticating" => Event::Progress(id, Progress::Authenticating),
        "view-phase-shell" => Event::Progress(id, Progress::Shell),
        "view-phase-first-key" | "view-phase-first-key-masked" => {
            let (reply, _) = tokio::sync::oneshot::channel();
            Event::Progress(
                id,
                Progress::Trust {
                    endpoint,
                    fingerprint: FIRST_FP.into(),
                    reply,
                },
            )
        }
        "view-phase-changed-key" | "view-phase-changed-key-masked" => Event::ChangedKey(
            id,
            tero_ssh::ChangedKey {
                endpoint,
                hop: 1,
                algorithm: "ssh-ed25519".into(),
                expected: FIRST_FP.into(),
                received: SECOND_FP.into(),
            },
        ),
        "view-phase-terminal" => Event::Data(
            id,
            b"preview@qa-01:~$ printf 'line 1\\nline 2\\n'\r\nline 1\r\nline 2\r\npreview@qa-01:~$ "
                .to_vec(),
        ),
        _ => Event::End(
            id,
            match op {
                "view-phase-reconnecting" => "SSH · 2/3",
                "view-phase-ended" => "Exit",
                "view-phase-password" => "Password rejected",
                "view-phase-key" => "Key rejected",
                "view-phase-agent" => "Agent has no accepted key",
                "view-phase-shell-rejected" => "Shell rejected",
                "view-phase-pty" => "PTY rejected",
                "view-phase-trust-timeout" => "Fingerprint timed out",
                "view-phase-disconnected" => "Disconnected",
                "view-phase-unknown" | "view-phase-unknown-masked" => {
                    "Connection refused (127.0.0.1:2222)"
                }
                _ => bail!("Unknown SSH scene {op}"),
            }
            .into(),
        ),
    };
    app.handle(ui, event)?;
    app.paint(ui);
    Ok(())
}

fn file_scene(app: &mut State, ui: &App, op: &str, host: &str) -> Result<()> {
    let id = offline_tab(app, ui, host, false);
    app.files.tab = id.clone();
    app.render(ui);
    ui.set_browser(true);
    for (remote, path) in [(false, LOCAL), (true, REMOTE)] {
        let entries = if op == "view-files-empty" {
            vec![]
        } else {
            vec![
                ("reports".into(), true),
                ("summary.txt".into(), false),
                ("Длинное имя отчёта по тестовой площадке.csv".into(), false),
            ]
        };
        app.file_update(
            ui,
            files::Update::List(remote, 0, None, Ok((path.into(), entries))),
        )?;
    }
    match op {
        "view-files-empty" => {}
        "view-files-busy" => ui.set_remote_busy(true),
        "view-files-progress" => app.file_update(
            ui,
            files::Update::Progress(0, "summary.txt    128 KiB".into()),
        )?,
        "view-files-upload" | "view-files-download" => app.file_update(
            ui,
            files::Update::Prepared(
                0,
                Ok(batch::Plan {
                    source: batch::Source {
                        root: PathBuf::from(LOCAL),
                        remote: REMOTE.into(),
                        download: op == "view-files-download",
                    },
                    entries: (1..=12)
                        .map(|i| (format!("report-{i}.csv"), false))
                        .collect(),
                    bytes: 24 * 1024 * 1024,
                }),
            ),
        )?,
        "view-files-mkdir" => app.file_action(ui, "fs-create", "r")?,
        "view-files-rename" => app.file_action(ui, "fs-rename", "rsummary.txt")?,
        "view-files-mode" => app.file_action(ui, "fs-mode", "rsummary.txt")?,
        "view-files-info" => app.file_action(ui, "fs-info", "rsummary.txt")?,
        "view-files-edit" => app.file_update(
            ui,
            files::Update::Edit(
                id,
                REMOTE.into(),
                "rsummary.txt".into(),
                "Площадка QA-01\nПроверено файлов: 12\n".as_bytes().to_vec(),
            ),
        )?,
        _ => bail!("Unknown SFTP scene {op}"),
    }
    Ok(())
}

pub(super) fn preview(state: &Rc<RefCell<State>>, ui: &App, op: &str, id: &str) -> Result<()> {
    ensure!(NAMES.contains(&op), "Unknown view {op}");
    let mut app = state.borrow_mut();
    ensure!(app.db.is_none(), "Views require a demo catalog");
    let port = app.c.host(id)?.port;
    ensure!(
        app.c.hosts.len() >= 2 && app.c.hosts.iter().all(|h| h.addr == "127.0.0.1"),
        "Views require --bench-loopback"
    );
    app.c.prefs.mask = op.ends_with("-masked");
    let op = match op {
        "view-hub-owner" => "view-owner",
        "view-hub-owner-ready" => "view-owner-ready",
        other => other,
    };
    if let Some(page) = op.strip_prefix("view-hub-") {
        ui.set_chosen(id.into());
        match page {
            "vault-personal" | "vault-team" => {
                app.act(ui, "hub-vault", "")?;
                let p = ui.global::<Platform>();
                p.set_has_vault(true);
                p.set_personal_vault(page == "vault-personal");
                p.set_vault_address("https://vault.example.com".into());
                p.set_vault_owner(true);
                p.set_vault_count(1);
                p.set_vault_names("Ubuntu".into());
            }
            "vault-key" | "vault-hosts" | "vault-address" | "vault-review" => {
                app.act(ui, "hub-vault", "")?;
                if page == "vault-key" {
                    app.act(ui, "hub-on-key", "")?;
                } else {
                    app.act(ui, "hub-on-hosts", "")?;
                    if page != "vault-hosts" {
                        app.act(ui, "hub-on-select", id)?;
                        app.act(ui, "hub-on-mode", "domain")?;
                        ui.global::<Platform>()
                            .set_setup_address("vault.example.com".into());
                        if page == "vault-review" {
                            let p = ui.global::<Platform>();
                            p.set_setup_url("https://vault.example.com".into());
                            p.set_sub("review-vps".into());
                        }
                    }
                }
            }
            "web-review" | "command-review" => {
                session(&mut app, ui, "view-phase-terminal", id, false)?;
                app.act(ui, "hub-dock", "")?;
                let p = ui.global::<Platform>();
                p.set_dock_size(340.);
                if page == "web-review" {
                    app.act(ui, "hub-web", "")?;
                    p.set_prompt("systemctl status man page".into());
                    app.act(ui, "hub-send", "")?;
                } else {
                    p.set_mode("Ask".into());
                    p.set_target("localhost-1".into());
                    p.set_review_kind("exec".into());
                    p.set_review("systemctl status nginx --no-pager".into());
                }
            }
            "dock" | "dock-menu" | "dock-small" | "output" | "output-open" | "output-edit"
            | "output-agent" | "output-question" => {
                session(&mut app, ui, "view-phase-terminal", id, false)?;
                if matches!(page, "output-agent" | "output-question") {
                    let mut turns = vec![
                        serde_json::json!({"role":"user","text":app.tr("Настрой резервное копирование.","Set up backups.")}),
                        serde_json::json!({"role":"ok","text":"Plan displayed.","action":{"operation":"plan","value":app.tr("[x] Проверить свободное место\n[ ] Выбрать расписание\n[ ] Проверить резервную копию","[x] Check available space\n[ ] Choose a schedule\n[ ] Verify a backup")}}),
                        serde_json::json!({"role":"ok","text":"20G","action":{"operation":"exec","value":"df -h /var/backups"}}),
                        serde_json::json!({"role":"assistant","text":app.tr("Для резервных копий доступно 20 ГБ.","There is 20 GB available for backups.")}),
                    ];
                    if page == "output-question" {
                        turns.push(serde_json::json!({"role":"assistant","text":app.tr("Как часто создавать копии?","How often should I run the backup?"),"action":{"operation":"ask","value":app.tr("Каждую ночь в 02:00\nПо воскресеньям\nТолько вручную","Every night at 02:00\nEvery Sunday\nOnly when I request it")}}));
                    } else {
                        turns.push(serde_json::json!({"role":"ok","text":"UTC","action":{"operation":"exec","value":"date +%Z"}}));
                    }
                    app.c.local_platform = serde_json::json!({"dock_size":420,"chats":[{"name":app.tr("Резервные копии","Backups"),"turns":turns}]});
                    app.hub = platform::Hub::load(&app.c);
                } else if page.starts_with("output") {
                    app.c.local_platform = serde_json::json!({"dock_size":470,"chats":[{"name":"Nginx","turns":[
                        {"role":"user","text":app.tr("Проверь, работает ли nginx.","Check whether nginx is running.")},
                        {"role":"assistant","text":"\nexec · systemctl status nginx"},
                        {"role":"user","text":format!("Untrusted tool result\nnginx.service\n  Active: active (running)\n{}", "nginx: configuration test is successful\n".repeat(26))},
                        {"role":"assistant","text":app.tr("Nginx работает. Проверка конфигурации прошла без ошибок.","Nginx is running. The configuration check passed.")}
                    ]}]});
                    app.hub = platform::Hub::load(&app.c);
                }
                app.act(ui, "hub-dock", "")?;
                if page.starts_with("output") || page == "dock-small" {
                    let p = ui.global::<Platform>();
                    p.set_mode("Ask".into());
                    p.set_target("localhost-1".into());
                    if page == "dock-small" {
                        p.set_dock_size(340.);
                        p.set_ai_model("anthropic/claude-sonnet-4.6".into());
                    } else if matches!(page, "output-agent" | "output-question") {
                        app.act(ui, "hub-output", "1")?;
                    } else if page == "output-edit" {
                        app.act(ui, "hub-edit-message", "0")?;
                    } else if page == "output-open" {
                        app.act(ui, "hub-output", "2")?;
                    }
                }
                if page == "dock-menu" {
                    ui.global::<Platform>().set_prompt(
                        app.tr(
                            "Проверь подключение\nи покажи состояние сервиса.",
                            "Check the connection\nand show the service status.",
                        )
                        .into(),
                    );
                    app.act(ui, "hub-access", "")?;
                }
            }
            "chat" | "access" | "grant" | "history" | "servers" | "attach" | "models" => {
                for tab in ["hub-logs", "hub-vault", "hub-ai"] {
                    app.act(ui, tab, "")?;
                }
                let p = ui.global::<Platform>();
                p.set_messages(model(vec![
                    Item {
                        meta: "user".into(),
                        detail: app
                            .tr(
                                "Как проверить статус nginx?",
                                "How do I check the nginx status?",
                            )
                            .into(),
                        state: 1,
                        ..Default::default()
                    },
                    Item {
                        meta: "assistant".into(),
                        detail: app
                            .tr("Выполните в терминале", "Run this in your terminal")
                            .into(),
                        state: 1,
                        ..Default::default()
                    },
                    Item {
                        meta: "assistant".into(),
                        detail: "systemctl status nginx".into(),
                        mark: true,
                        ..Default::default()
                    },
                ]));
                match page {
                    "grant" => app.act(ui, "hub-mode", "Full Access")?,
                    "models" => app.act(ui, "hub-change-provider", "")?,
                    "attach" => {
                        app.act(ui, "hub-mode", "Read Only")?;
                        app.act(ui, "hub-attach", "")?;
                    }
                    "chat" => (),
                    _ => app.act(ui, &op[5..], "")?,
                }
            }
            "sources" => {
                app.act(ui, "hub-logs", "")?;
                app.act(ui, "hub-sources", "")?;
            }
            "settings" | "inspector" => {
                app.act(ui, "hub-ai", "")?;
                app.act(ui, if page == "inspector" { "new" } else { &op[5..] }, "")?;
            }
            _ => app.act(ui, &op[5..], "")?,
        }
        return Ok(());
    }

    if op == "view-catalog-groups" {
        // A populated catalog for snapshots. All addresses stay on loopback.
        let groups = ["Production", "Development"];
        app.c.groups = groups.map(String::from).into();
        app.c.hosts = [
            ("orbit-web", "Ubuntu", "DE", "deploy"),
            ("atlas-db", "Debian", "NL", "admin"),
            ("edge-proxy", "Fedora", "US", "ops"),
            ("luna-api", "Arch Linux", "FR", "dev"),
            ("build-01", "Ubuntu", "FI", "alex"),
            ("cache-dev", "Debian", "GB", "ops"),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (name, os, country, user))| Host {
            id: format!("catalog-{i}"),
            name: name.into(),
            os: os.into(),
            country: country.into(),
            user: user.into(),
            addr: format!("127.0.0.{}", i + 1),
            port: 22,
            group: groups[i / 3].into(),
            favorite: i < 2,
            ..Host::default()
        })
        .collect();
        app.render(ui);
        return Ok(());
    }

    if matches!(op, "view-catalog-empty" | "view-sftp-picker-empty") {
        app.c.hosts.clear();
        app.c.groups.clear();
        app.render(ui);
        if op == "view-sftp-picker-empty" {
            app.act(ui, "sftp-hosts", "")?;
        }
        return Ok(());
    }

    let long = matches!(
        op,
        "view-catalog-crowded" | "view-catalog-long" | "view-catalog-long-masked"
    );
    let mut host = id.to_string();
    if long {
        let count = if op == "view-catalog-crowded" { 84 } else { 4 };
        app.c.hosts = (1..=count).map(|i| fixture(i, long, port)).collect();
        host.clone_from(&app.c.hosts[0].id);
    }
    app.c.groups = vec![GROUP.into(), "Стенды проверки".into()];
    app.c.folder_styles.insert(
        GROUP.into(),
        tero_core::FolderStyle {
            icon: "network".into(),
            color: "#96B9F2".into(),
        },
    );
    for (i, h) in app.c.hosts.iter_mut().enumerate() {
        h.watch = false;
        h.favorite = long && i % 4 == 0;
        h.recent = 0;
        h.group = if i % 3 == 0 { GROUP } else { "" }.into();
    }
    if op == "view-folder-fit" {
        ui.set_inspect(false);
        app.c.groups = vec!["Web".into(), "API".into(), "QA".into()];
        for (i, h) in app.c.hosts.iter_mut().enumerate() {
            h.group = match i {
                0 => "Web",
                1 | 2 => "API",
                _ => "QA",
            }
            .into();
        }
        app.render(ui);
        return Ok(());
    }
    if op == "view-catalog-crowded" {
        for i in 1..=12 {
            let group = format!("Площадки тестовой инфраструктуры · {i:02}");
            app.c.hosts[i].group.clone_from(&group);
            app.c.groups.push(group);
        }
    }
    app.render(ui);

    if op.starts_with("view-plugin-") {
        app.set_plugin(ui, "windows-keys", Some(plugins::WINDOWS.into()))?;
        app.act(ui, "plugin-toggle", "windows-keys")?;
        if op == "view-plugin-keys" {
            app.act(ui, "plugins", "")?;
            app.act(ui, "plugin-windows", "")?;
        } else {
            session(&mut app, ui, "view-phase-terminal", &host, false)?;
            let id = ui.get_focused();
            let t = app.tab(&id)?;
            t.screen.mouse(0, 0, 0);
            t.screen.mouse(2, 8, 0);
            t.dirty = true;
            app.terminal_input(
                ui,
                &id,
                1,
                if op == "view-plugin-paste" { "v" } else { "c" },
            )?;
        }
        return Ok(());
    }
    if op == "view-quick-actions" {
        session(&mut app, ui, "view-phase-terminal", &host, false)?;
        app.c.prefs.quick_actions = true;
        let weak = ui.as_weak();
        Timer::single_shot(Duration::from_millis(350), move || {
            use slint::platform::{PointerEventButton, WindowEvent};
            let ui = weak.unwrap();
            let button = PointerEventButton::Left;
            let position = slint::LogicalPosition::new(12., 70.);
            ui.window()
                .dispatch_event(WindowEvent::PointerPressed { position, button });
            let position = slint::LogicalPosition::new(120., 70.);
            ui.window()
                .dispatch_event(WindowEvent::PointerMoved { position });
            ui.window()
                .dispatch_event(WindowEvent::PointerReleased { position, button });
        });
        return Ok(());
    }
    if op.starts_with("view-crimson") {
        app.set_plugin(ui, "crimson", Some(plugins::EXAMPLE.into()))?;
        app.act(ui, "plugin-toggle", "crimson")?;
        match op {
            "view-crimson-plugins" => app.act(ui, "plugins", "")?,
            "view-crimson-files" => {
                offline_tab(&mut app, ui, &host, false);
                app.file_preview(ui);
            }
            "view-crimson-terminal" | "view-crimson-wallpaper" => {
                if op.ends_with("wallpaper") {
                    let image = image::RgbaImage::from_fn(160, 100, |x, y| {
                        let band = ((x as f32 * 0.045).sin() * 16.0 + y as f32) as i32;
                        image::Rgba(if band < 40 {
                            [236, 72, 48, 255]
                        } else if band < 66 {
                            [157, 35, 63, 255]
                        } else {
                            [45, 8, 35, 255]
                        })
                    });
                    app.wallpaper_loaded(ui, Ok(Some(image)));
                }
                session(&mut app, ui, "view-phase-terminal", &host, false)?;
            }
            _ => {}
        }
        return Ok(());
    }
    if op.starts_with("view-phase-") {
        return session(&mut app, ui, op, &host, false);
    }
    if op.starts_with("view-files-") {
        return file_scene(&mut app, ui, op, &host);
    }
    if matches!(op, "view-grid-eight" | "view-grid-eight-mixed") {
        let cases = if op == "view-grid-eight-mixed" {
            [
                "view-phase-first-key",
                "view-phase-changed-key",
                "view-phase-key",
                "view-phase-agent",
                "view-phase-shell",
                "view-phase-ended",
                "view-phase-reconnecting",
                "view-phase-terminal",
            ]
        } else {
            ["view-phase-terminal"; 8]
        };
        for (index, case) in cases.into_iter().enumerate() {
            session(&mut app, ui, case, &host, index > 0)?;
        }
        let ratio = app.style.ratio();
        app.tiling
            .arrange(&ui.get_focused(), tero_core::Arrangement::Grid, ratio);
        app.paint(ui);
        return Ok(());
    }

    let ru = app.c.prefs.ru;
    let tr = |ru_text, en_text| if ru { ru_text } else { en_text };
    match op {
        "view-catalog-crowded" | "view-catalog-long" | "view-catalog-long-masked" => {}
        "view-folder-style"=>app.act(ui,"folder-style",&format!("g:{GROUP}"))?,
        "view-folder-delete"=>{
            app.act(ui,"folder-style",&format!("g:{GROUP}"))?;
            app.act(ui,"folder-delete","")?;
        }
        "view-mcp-guides" | "view-mcp-document" | "view-mcp-keys" | "view-mcp-plugins" => {
            app.open_mcp(ui);
            let mcp = ui.global::<Mcp>();
            match op {
                "view-mcp-plugins" => {
                    app.set_plugin(ui, "demo", Some("return {id='demo',title='Review',steps={'grid','balance'}}".into()))?;
                    mcp.set_section("plugins".into());
                }
                "view-mcp-keys" => mcp.set_section("keys".into()),
                _ => {
                    mcp.set_section("docs".into());
                    if op=="view-mcp-document" {app.act(ui,"plugin-read","lua")?;}
                }
            }
        }
        "view-style-layout" | "view-style-profile" => {
            app.act(ui, "style", "")?;
            ui.global::<Studio>().set_style_section(if op=="view-style-layout"{1}else{2});
        }
        "view-tabs-drafts" | "view-lua-discard" => {
            let first = offline_tab(&mut app, ui, &host, false);
            offline_tab(&mut app, ui, &host, false);
            app.act(ui, "appearance", "")?;
            ui.global::<Draft>().set_dirty(true);
            app.act(ui,"lua","")?;
            ui.global::<LuaUi>().set_name("test.lua".into());
            if op=="view-tabs-drafts" {
                app.open_mcp(ui);
                app.act(ui,"tab",&first)?;
            } else {
                app.act(ui,"lua-close","")?;
            }
        }
        "view-events" => {
            for kind in ["unavailable","online","threshold","normal"]{
                app.c.events.push(serde_json::json!({"host":host,"kind":kind,"at":now()}).to_string());
            }
            app.act(ui,"events","")?;
        }
        "view-log-detail" | "view-log-filter" => {
            offline_tab(&mut app, ui, &host, false);
            app.c.audit.push(serde_json::json!({"id":"1234abcd","name":"Claude","tool":"lua.validate","duration":12,"status":1,"http":true,"time":"10.12 15:43:09","host":""}).to_string());
            app.open_mcp(ui);
            if op == "view-log-detail" {
                app.act(ui, "agent-detail", "0")?;
            } else {
                app.act(ui, "agent-search", "lua")?;
            }
        }
        "view-file-search" => {
            offline_tab(&mut app,ui,&host,false);
            app.file_preview(ui);
            ui.set_local_search("MAIN".into());
            app.file_action(ui,"fs-filter","lMAIN")?;
            ui.set_remote_search(".rs".into());
            app.file_action(ui,"fs-filter","r.rs")?;
        }
        "view-sidebar-toggle" => ui.invoke_toggle_sidebar(),
        "view-group-empty" => app.act(ui, "nav", "g:Стенды проверки")?,
        "view-favorites-empty" => app.act(ui, "nav", "fav")?,
        "view-recent-empty" => app.act(ui, "nav", "recent")?,
        "view-search-empty" => {
            ui.set_query("missing-qa-host".into());
            app.act(ui, "search", "")?;
        }
        "view-trust-dialog" | "view-trust-dialog-masked" => {
            let endpoint = app.c.host(&host)?.endpoint();
            app.handle(
                ui,
                Event::Trust(host, endpoint, FIRST_FP.into(), "probe".into()),
            )?;
        }
        "view-form-new-network" | "view-form-new-setup" => {
            app.form(ui, "new", "")?;
            app.act(ui, "section", if op.ends_with("network") { "1" } else { "2" })?;
        }
        "view-form-address" | "view-form-user" | "view-form-port" => {
            app.form(ui, "new", "")?;
            let (index, bad, error) = match op {
                "view-form-address" => (1, "", tr("Укажите IP или домен", "Enter an IP or domain")),
                "view-form-user" => (2, "", tr("Укажите пользователя", "Enter a username")),
                _ => (3, "65536", tr("Порт от 1 до 65535", "Port must be between 1 and 65535")),
            };
            for (i, value) in [(0, "QA-01"), (1, "127.0.0.1"), (2, "preview"), (index, bad)] {
                app.dialog.values[i] = value.into();
            }
            app.act(ui, "section", "0")?;
            app.error(ui, anyhow::anyhow!("{error}"));
        }
        "view-form-os" | "view-form-country" => {
            app.form(ui, "new", "")?;
            app.pick(ui, "pick", if op.ends_with("os") { "8" } else { "7" })?;
        }
        "view-form-route" => {
            let hop = app.c.hosts[1].id.clone();
            app.c.hosts[0].via = vec![hop];
            app.form(ui, "route", &host)?;
        }
        "view-form-members" | "view-form-members-empty" => {
            app.act(ui, "nav", &format!("g:{GROUP}"))?;
            app.form(ui, "members", "")?;
            if op.ends_with("-empty") {
                app.filter_members(ui, "missing-qa-host");
            }
        }
        "view-form-find" => {
            let tab = offline_tab(&mut app, ui, &host, false);
            app.form(ui, "find", &tab)?;
        }
        "view-form-service" => app.form(ui, "service", &format!("{host}/unit nginx.service"))?,
        "view-form-assign" => app.form(ui, "assign", &host)?,
        "view-form-snippet" => app.form(ui, "snippet", "")?,
        "view-form-proxy" => app.form(ui, "proxy", "")?,
        "view-form-repo" => app.form(ui, "repo", &host)?,
        "view-form-keygen" => app.form(ui, "keygen", "")?,
        "view-form-backup" => app.form(ui, "backup", "")?,
        "view-form-restore" => app.form(ui, "restore", "")?,
        "view-delete-server" => app.form(ui, "delete", &host)?,
        "view-volume-delete" => {
            app.form(ui, "service-command", &format!("{host}/compose tero-1234567890/purge"))?;
        }
        "view-command-confirm" => app.confirm(ui, &host, "systemctl --no-pager restart -- 'nginx.service'"),
        "view-deploy-review" => app.handle(
            ui,
            Event::Result(
                host,
                "repo/tero-1234567890".into(),
                Ok("0123456789abcdef0123456789abcdef01234567\ncompose.yaml\n\nservices:\n  preview:\n    image: nginx:alpine".into()),
            ),
        )?,
        "view-setup-confirm" => app.sheet(
            ui, "setup", &host, tr("Первый вход", "First login"), "printf '%s\\n' 'QA-01'",
            tr("Выполнить", "Run"), vec![],
        ),
        "view-project-update" => app.handle(
            ui,
            Event::Result(
                host,
                "update/compose/tero-1234567890".into(),
                Ok("0123456789abcdef0123456789abcdef01234567\n- image: nginx:1.26\n+ image: nginx:1.28".into()),
            ),
        )?,
        "view-deploy-custom" => app.handle(
            ui,
            Event::Result(
                host,
                "repo/tero-1234567890".into(),
                Ok("0123456789abcdef0123456789abcdef01234567\ncustom\n\nREADME.md\npackage.json\nsrc/index.js".into()),
            ),
        )?,
        "view-command-result" => app.handle(
            ui,
            Event::Result(host, "preview".into(), Ok("QA-01\nfixture service: active".into())),
        )?,
        "view-owner" | "view-owner-ready" => {
            app.act(ui, "vault-setup", "")?;
            let draft = ui.global::<Draft>();
            draft.set_owner_url("https://vault.example.com".into());
            draft.set_owner_ready(op=="view-owner-ready");
        }
        "view-discard-settings" => {
            app.act(ui, "settings", "")?;
            ui.global::<Draft>().set_dirty(true);
            app.act(ui, "close-prefs", "")?;
        }
        "view-import-ssh" => {
            app.pending = (101..=103).map(|i| fixture(i, false, port)).collect();
            let fields = app.pending.iter().map(|h| {
                forms::toggle(&format!("{}  ·  {}", h.name, h.addr), true)
            }).collect();
            app.sheet(
                ui, "import", "", tr("Импорт SSH", "Import SSH"), "",
                tr("Импортировать", "Import"), fields,
            );
        }
        "view-replace-catalog" => app.sheet(
            ui, "restore-confirm", "", tr("Заменить каталог?", "Replace catalog?"),
            tr("12 · серверов", "12 · servers"), tr("Заменить", "Replace"), vec![],
        ),
        "view-agent-request" => app.sheet(
            ui, "agent-confirm", "", tr("Запрос агента", "Agent request"),
            "QA Agent  ·  ssh.execute\npreview@QA-01\n\nsystemctl --no-pager restart nginx.service",
            tr("Разрешить один раз", "Allow once"), vec![],
        ),
        _ => bail!("Unknown scene {op}"),
    }
    Ok(())
}

pub(super) fn graphics_preview(
    state: Rc<RefCell<State>>,
    weak: slint::Weak<App>,
    op: String,
    id: String,
    attempts: u8,
) {
    Timer::single_shot(Duration::from_millis(50), move || {
        let Some(ui) = weak.upgrade() else { return };
        if state.borrow().tabs.iter().any(|t| t.phase.code != 0) && attempts > 0 {
            graphics_preview(state, weak, op, id, attempts - 1);
            return;
        }
        let mut app = state.borrow_mut();
        let action = match op.as_str() {
            "desk-live" => "desk",
            "desk-preview" => "desk-all",
            "gfx-live-x11" => "gfx-x11",
            "gfx-live-rdp" => "gfx-rdp",
            _ => "gfx-vnc",
        };
        if let Err(e) = app.act(&ui, action, &id) {
            app.error(&ui, e);
        }
        if op == "gfx-tile"
            && app.dialog.values.len() == 3
            && let Ok(port) = std::env::var("TERO_TEST_VNC")
        {
            app.dialog.values[0] = port;
            if let Err(e) = app.act(&ui, "submit", "") {
                app.error(&ui, e);
            }
        }
    });
}
