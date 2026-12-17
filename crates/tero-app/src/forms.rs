use super::*;

pub(super) fn field(label: &str, value: &str, kind: &str) -> Field {
    Field {
        label: label.into(),
        value: value.into(),
        kind: kind.into(),
        ..Default::default()
    }
}
pub(super) fn entry(label: &str, v: impl ToString) -> Field {
    field(label, &v.to_string(), "text")
}
pub(super) fn toggle(label: &str, v: bool) -> Field {
    field(label, if v { "1" } else { "0" }, "toggle")
}
pub(super) fn button(title: &str, op: &str, id: &str) -> Field {
    let mut f = field(
        title,
        id,
        if matches!(
            op,
            "plugin-delete" | "desk-delete" | "delete" | "agent-revoke" | "fs-delete"
        ) {
            "danger"
        } else {
            "action"
        },
    );
    f.hint = op.into();
    if matches!(op, "recipe" | "service" | "repo") {
        let logo = if op == "repo" {
            "git"
        } else {
            brands::service(title)
        };
        f.brand = brands::load(logo);
    } else {
        let name = match op {
            "connect" | "jump" => "terminal",
            "overview" | "monitor" | "watch" => "pulse",
            "plugins" | "plugin-view" | "plugin-run" => "branch",
            "edit" | "snippet" | "plugin-edit" | "agent-edit" | "fs-rename" => "edit",
            "fs-mode" => "key",
            "fs-edit" => "file-document",
            "sftp-pick" | "assign" => "folder",
            "graphics" => "display",
            "lua" => "lua",
            "agents" | "agent-http" | "route" | "proxy" => "network",
            "fav" => "star",
            "delete" | "agent-revoke" | "plugin-delete" | "fs-delete" => "close",
            "services" | "desk-view" => "grid",
            "desk-capture" | "desk-all" => "split",
            "desk-new" => "plus",
            "desk-rename" => "edit",
            "desk-delete" => "close",
            "keygen" | "keys" | "agent-key" => "key",
            "settings" => "settings",
            "commands" => "command",
            "agent-copy" => "copy",
            "plugin-once" => "command",
            "plugin-always" => "star",
            "plugin-original" => "terminal",
            "plugin-forget" => "reload",
            "events" | "agent-audit" => "clock",
            "backup" => "upload",
            "restore" | "import" | "plugin-doc" => "download",
            "new" | "agent-add" => "plus",
            "group" => "folder",
            "appearance" => "terminal",
            _ => "arrow",
        };
        f.brand = icon(name);
    }
    f
}
fn number(s: &str, min: u64, max: u64) -> Result<u64> {
    let n = s.trim().parse()?;
    ensure!((min..=max).contains(&n), "{min} – {max}");
    Ok(n)
}
impl State {
    pub(super) fn filter_members(&self, ui: &App, query: &str) {
        let q = query.trim().to_lowercase();
        let rows = ui
            .get_fields()
            .iter()
            .enumerate()
            .filter(|(_, field)| {
                field.kind == "toggle"
                    && (field.label.to_lowercase().contains(&q)
                        || field.section.to_lowercase().contains(&q))
            })
            .map(|(i, f)| Item {
                id: i.to_string().into(),
                pic: f.brand,
                title: f.label,
                subtitle: f.section,
                chosen: f.value == "1",
                ..Default::default()
            })
            .collect::<Vec<_>>();
        ui.set_results(model(rows));
        ui.set_members_count(
            ui.get_fields()
                .iter()
                .filter(|f| f.kind == "toggle" && f.value == "1")
                .count() as i32,
        );
    }
    pub(super) fn dismiss(&mut self, ui: &App) {
        self.dialog = Default::default();
        ui.set_dialog("".into());
        ui.set_purpose("".into());
        ui.global::<Studio>().set_anchor_y(0.);
        ui.set_picker("".into());
        ui.set_choices(Default::default());
        ui.set_results(Default::default());
        ui.set_problem("".into());
        ui.set_fields(Default::default());
        ui.set_message("".into());
        ui.invoke_take_focus();
        self.reject_prompt(ui);
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Set the view and its form state in a single operation"
    )]
    pub(super) fn sheet(
        &mut self,
        ui: &App,
        kind: &str,
        id: &str,
        title: &str,
        msg: &str,
        ok: &str,
        mut fields: Vec<Field>,
    ) {
        self.reject_prompt(ui);
        ui.set_picker("".into());
        ui.set_choices(Default::default());
        self.dialog = Dialog {
            shortcut: None,
            kind: kind.into(),
            id: id.into(),
            values: fields.iter().map(|f| f.value.to_string()).collect(),
            actions: fields
                .iter()
                .map(|f| {
                    if f.kind == "toggle" {
                        ("toggle".into(), String::new())
                    } else {
                        (f.hint.to_string(), f.value.to_string())
                    }
                })
                .collect(),
        };
        ui.set_warning(matches!(
            kind,
            "trust"
                | "folder-delete"
                | "plugin-delete"
                | "desk-delete"
                | "delete"
                | "cmd"
                | "setup"
                | "restore-confirm"
                | "agent-confirm"
                | "agent-revoke"
                | "purge"
                | "fs-delete"
        ));
        ui.set_section(0);
        for (i, f) in fields.iter_mut().enumerate() {
            let group = match (kind, i) {
                ("services", 0) => ("Установка", "Install"),
                ("services", 5) => ("На сервере", "On this server"),
                ("agent-add" | "agent-edit", 5) if !self.c.hosts.is_empty() => {
                    ("Серверы", "Servers")
                }
                _ => continue,
            };
            f.section = self.tr(group.0, group.1).into();
        }
        ui.set_purpose(kind.into());
        ui.set_fields(model(fields));
        ui.set_dialog(title.into());
        ui.set_message(msg.into());
        ui.set_primary(ok.into());
        ui.set_problem("".into());
    }
    pub(super) fn form(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        let ru = self.c.prefs.ru;
        let t = |a: &'static str, b: &'static str| if ru { a } else { b };
        let save = t("Сохранить", "Save");
        let mut fields = Vec::new();
        let mut msg = String::new();
        let mut ok = save;
        let title = match op {
            "folder-style" => {
                let name = id.strip_prefix("g:").context("Folder")?;
                ensure!(self.c.groups.iter().any(|g| g == name), "Folder");
                let style = self.c.folder_styles.get(name).cloned().unwrap_or_default();
                fields.push(field("", &style.color, "swatch"));
                fields.push(field("", &style.icon, "glyph"));
                self.sheet(
                    ui,
                    op,
                    name,
                    t("Настройки папки", "Folder settings"),
                    name,
                    save,
                    fields,
                );
                return Ok(());
            }
            "folder-delete" => {
                ensure!(self.dialog.kind == "folder-style", "Folder");
                let name = self.dialog.id.clone();
                let message = if ru {
                    format!(
                        "Удалится только папка «{name}». Серверы останутся в разделе «Все серверы» и в других папках."
                    )
                } else {
                    format!(
                        "Only the folder “{name}” will be deleted. Its servers will stay in All servers and their other folders."
                    )
                };
                self.sheet(
                    ui,
                    op,
                    &name,
                    t("Удалить папку?", "Delete folder?"),
                    &message,
                    t("Удалить папку", "Delete folder"),
                    vec![],
                );
                return Ok(());
            }
            "group" | "members" => {
                let creating = op == "group";
                if creating {
                    fields.push(entry(t("Название", "Name"), ""));
                }
                let target = if op == "members" && id.starts_with("g:") {
                    id.to_string()
                } else {
                    self.nav.clone()
                };
                let group = target.strip_prefix("g:");
                for h in &self.c.hosts {
                    let item = self.host_item(h);
                    let mut line = toggle(
                        &item.title,
                        !creating && group.map_or(h.favorite, |g| h.in_group(g)),
                    );
                    line.brand = item.pic;
                    line.hint = h.id.as_str().into();
                    line.section = item.subtitle;
                    fields.push(line);
                }
                let heading = if creating {
                    t("Новая папка", "New folder").to_owned()
                } else {
                    group
                        .map(str::to_owned)
                        .unwrap_or_else(|| ui.get_caption().to_string())
                };
                self.sheet(ui, op, &target, &heading, "", save, fields);
                self.filter_members(ui, "");
                return Ok(());
            }
            "assign" => {
                let h = self.c.host(id)?;
                fields = self
                    .c
                    .groups
                    .iter()
                    .map(|g| toggle(g, h.in_group(g)))
                    .collect();
                if fields.is_empty() {
                    fields.push(button(t("Создать папку", "Create folder"), "group", ""));
                    ok = "";
                }
                t("Папки сервера", "Server folders")
            }
            "new" | "edit" => {
                let h = if op == "edit" {
                    self.c.host(id)?.clone()
                } else {
                    Host {
                        user: "root".into(),
                        port: 22,
                        group: self.nav.strip_prefix("g:").unwrap_or("").into(),
                        ..Default::default()
                    }
                };
                fields = vec![
                    entry(t("Название", "Name"), h.name),
                    entry(t("IP или домен", "IP or domain"), h.addr),
                    entry(t("Пользователь", "Username"), h.user),
                    entry(t("Порт", "Port"), h.port),
                    field(
                        t("Пароль или фраза ключа", "Password or key passphrase"),
                        &h.secret,
                        "secret",
                    ),
                    entry(t("Приватный ключ", "Private key"), h.key),
                    entry(t("Папка", "Folder"), h.group),
                    entry(t("Страна", "Country"), h.country),
                    entry(t("ОС", "OS"), h.os),
                    toggle(t("Следить в фоне", "Monitor in background"), h.watch),
                    entry(t("Профиль прокси", "Proxy profile"), h.proxy),
                    entry(
                        t("Промежуточные серверы", "Jump hosts"),
                        h.via
                            .iter()
                            .filter_map(|i| self.c.host(i).ok())
                            .map(|h| h.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                    field(
                        t(
                            "Первый вход · команда на строку",
                            "First login · one command per line",
                        ),
                        &h.setup,
                        "multi",
                    ),
                    field(t("SSH-туннели", "SSH tunnels"), &h.tunnels, "multi"),
                ];
                for (i, kind) in [
                    (5, "keyfile"),
                    (6, "group"),
                    (7, "country"),
                    (8, "os"),
                    (10, "proxy"),
                ] {
                    fields[i].kind = kind.into();
                    fields[i].brand = picker::field_logo(&fields[i]);
                }
                for (i, hint) in [
                    (0, t("Как адрес", "Same as address")),
                    (1, "example.com"),
                    (4, t("Необязательно", "Optional")),
                    (5, t("Выбрать файл", "Choose a file")),
                    (6, t("Без папки", "No folder")),
                    (7, t("Авто", "Auto")),
                    (8, t("Авто", "Auto")),
                    (10, t("Без прокси", "No proxy")),
                    (11, t("Имена через запятую", "Comma-separated names")),
                    (12, "uptime"),
                    (13, "L 8080 localhost:80\nD 1080"),
                ] {
                    fields[i].hint = hint.into();
                }
                if op == "new" {
                    t("Новый сервер", "New server")
                } else {
                    t("Изменить сервер", "Edit server")
                }
            }
            "menu" => {
                let h = self.c.host(id)?;
                let name = self.host_item(h).title.to_string();
                fields = vec![
                    button(t("Подключиться", "Connect"), "connect", id),
                    button("SFTP", "sftp-pick", id),
                    button("RDP · VNC · X11", "graphics", id),
                    button(t("Папки", "Folders"), "assign", id),
                    button(t("Обзор", "Overview"), "overview", id),
                    button(t("Изменить", "Edit"), "edit", id),
                    button(t("Сервисы", "Services"), "services", id),
                    button(t("Маршрут", "Route"), "route", id),
                    button(
                        if h.favorite {
                            t("Убрать из избранного", "Remove from favorites")
                        } else {
                            t("В избранное", "Add to favorites")
                        },
                        "fav",
                        id,
                    ),
                    button(
                        if h.watch {
                            t("Остановить мониторинг", "Stop monitoring")
                        } else {
                            t("Следить в фоне", "Monitor in background")
                        },
                        "watch",
                        id,
                    ),
                    button(t("Удалить из Tero", "Remove from Tero"), "delete", id),
                ];
                self.sheet(ui, op, id, &name, "", "", fields);
                return Ok(());
            }
            "route" => {
                let h = self.c.host(id)?;
                msg = h
                    .via
                    .iter()
                    .filter_map(|i| self.c.host(i).ok())
                    .map(|h| h.name.clone())
                    .chain([h.name.clone()])
                    .collect::<Vec<_>>()
                    .join("  →  ");
                for (i, key) in h.via.iter().enumerate() {
                    let n = &self.c.host(key)?.name;
                    if i > 0 {
                        fields.push(button(&format!("↑  {n}"), "up", &format!("{id}/{i}")))
                    }
                    fields.push(button(
                        &format!("−  {n}"),
                        "remove-hop",
                        &format!("{id}/{i}"),
                    ))
                }
                for host in &self.c.hosts {
                    if host.id != id && !h.via.contains(&host.id) {
                        fields.push(button(
                            &format!("+  {}", host.name),
                            "add-hop",
                            &format!("{id}/{}", host.id),
                        ))
                    }
                }
                ok = "";
                t("Маршрут", "Route")
            }
            "up" | "remove-hop" | "add-hop" => {
                let (key, index) = id.split_once('/').context("Hop")?;
                let mut c = self.c.clone();
                let h = c.hosts.iter_mut().find(|h| h.id == key).context("Host")?;
                if op == "add-hop" {
                    h.via.push(index.into())
                } else {
                    let i: usize = index.parse()?;
                    if op == "up" {
                        h.via.swap(i, i - 1)
                    } else {
                        h.via.remove(i);
                    }
                }
                c.route(key)?;
                self.c = c;
                self.save(ui)?;
                return self.form(ui, "route", key);
            }
            "delete" => {
                msg = format!(
                    "{} · {}",
                    self.c.host(id)?.name,
                    t(
                        "Файлы на сервере останутся.",
                        "Files on the server will remain."
                    )
                );
                let affected = self
                    .c
                    .workspaces
                    .values()
                    .filter(|w| {
                        w.groups
                            .iter()
                            .any(|g| g.hosts.iter().any(|host| host == id))
                    })
                    .count();
                if affected > 0 {
                    msg.push_str(&format!(
                        "\n{} {affected}",
                        t(
                            "Также будут удалены связанные раскладки. Всего",
                            "Linked layouts will also be deleted. Total"
                        )
                    ));
                }
                ok = t("Удалить", "Remove");
                t("Удалить из Tero?", "Remove from Tero?")
            }
            "keygen" => {
                fields.push(field(t("Пароль ключа", "Passphrase"), "", "secret"));
                ok = t("Создать", "Generate");
                "Ed25519"
            }
            "proxy" => {
                fields = vec![
                    entry(t("Имя", "Name"), id),
                    field(
                        "socks5://host:port · http://host:port",
                        self.c.proxies.get(id).map_or("", String::as_str),
                        "secret",
                    ),
                ];
                t("Прокси", "Proxy")
            }
            "backup" | "restore" => {
                fields.push(field(
                    t("Пароль резервной копии", "Backup password"),
                    "",
                    "secret",
                ));
                if op == "backup" {
                    t("Создать копию", "Back up")
                } else {
                    ok = t("Открыть", "Open");
                    t("Восстановить", "Restore")
                }
            }
            "import" => {
                let home = dirs::home_dir().context("Home")?;
                let Some(file) = rfd::FileDialog::new()
                    .set_directory(home.join(".ssh"))
                    .pick_file()
                else {
                    return Ok(());
                };
                self.pending = tero_core::parse_config(
                    &std::fs::read_to_string(file)?,
                    &std::env::var("USERNAME").unwrap_or_default(),
                    &home.to_string_lossy(),
                );
                ensure!(!self.pending.is_empty(), "No hosts");
                for h in &self.pending {
                    fields.push(toggle(
                        &format!(
                            "{}  ·  {}",
                            h.name,
                            if self.c.prefs.mask {
                                "•••"
                            } else {
                                &h.addr
                            }
                        ),
                        true,
                    ))
                }
                ok = t("Импортировать", "Import");
                t("Импорт SSH", "Import SSH")
            }
            "sessions" | "tabs" => {
                ok = "";
                for tab in ui.get_tabs().iter() {
                    if op == "sessions"
                        && matches!(tab.id.as_str(), "resume-prefs" | "lua" | "agents" | "sftp")
                    {
                        continue;
                    }
                    let mut f = button(&tab.title, "jump", &tab.id);
                    f.brand = tab.pic;
                    fields.push(f);
                }
                if op == "tabs" {
                    t("Все вкладки", "All tabs")
                } else {
                    t("Все подключения", "All sessions")
                }
            }
            "find" => {
                fields.push(entry(t("Текст", "Text"), ""));
                ok = t("Найти", "Find");
                t("Поиск в истории", "Search history")
            }
            "snippet" => {
                fields = vec![
                    entry(t("Название", "Name"), id),
                    field(
                        t("Команда", "Command"),
                        self.c.snippets.get(id).map_or("", String::as_str),
                        "multi",
                    ),
                ];
                if !ui.get_tab().is_empty()
                    && !ui.get_browser()
                    && !ui.get_lua_active()
                    && !ui.get_mcp_active()
                    && !ui.get_prefs_active()
                {
                    fields.push(button(
                        t("Вставить в терминал", "Insert in terminal"),
                        "insert",
                        "",
                    ))
                }
                t("Команда", "Command")
            }
            "insert" => {
                let cmd = self.dialog.values[1].clone();
                ensure!(!cmd.contains(['\n', '\r', '\x1b']), "Single line only");
                self.tab(&ui.get_focused())?
                    .tx
                    .try_send(Input::Data(cmd.into_bytes()))
                    .map_err(|_| anyhow::anyhow!("Session busy"))?;
                ui.set_prefs_active(false);
                self.dismiss(ui);
                self.changes = true;
                return Ok(());
            }
            "overview" => {
                let name = self.c.host(id)?.name.clone();
                let report = self.report(id);
                fields.push(button(t("Сервисы", "Services"), "services", id));
                fields.push(button(t("Подключиться", "Connect"), "connect", id));
                self.sheet(ui, op, id, &name, &report, "", fields);
                self.probe(id, true)?;
                return Ok(());
            }
            "services" => {
                ok = "";
                for (n, k) in [
                    ("Git", "git"),
                    ("Docker Engine + Compose", "docker"),
                    ("Gitea", "gitea"),
                    (t("Ключ для репозитория", "Repository key"), "deploy-key"),
                ] {
                    fields.push(button(n, "recipe", &format!("{id}/{k}")))
                }
                fields.push(button(
                    t("Из Git-репозитория", "From Git repository"),
                    "repo",
                    id,
                ));
                if let Some(sample) = self.health.get(id).and_then(|h| h.sample.as_ref()) {
                    for s in &sample.services {
                        fields.push(button(s, "service", &format!("{id}/{s}")))
                    }
                }
                if !self.health.contains_key(id) {
                    self.probe(id, true)?;
                }
                t("Сервисы", "Services")
            }
            "service" => {
                let (_, s) = id.split_once('/').context("Service")?;
                msg = s.into();
                ok = "";
                for (a, title) in [
                    ("status", t("Состояние", "Status")),
                    ("logs", t("Журнал", "Logs")),
                    ("start", t("Запустить", "Start")),
                    ("restart", t("Перезапустить", "Restart")),
                    ("stop", t("Остановить", "Stop")),
                ] {
                    fields.push(button(title, "service-command", &format!("{id}/{a}")))
                }
                if s.starts_with("image ") || s.starts_with("compose ") {
                    fields.push(button(
                        t("Проверить обновление", "Check for update"),
                        "service-command",
                        &format!("{id}/review"),
                    ));
                    fields.push(button(
                        t("Удалить приложение", "Remove application"),
                        "service-command",
                        &format!("{id}/remove"),
                    ));
                    if s.starts_with("compose ") {
                        fields.push(button(
                            t("Удалить вместе с томами", "Remove with volumes"),
                            "service-command",
                            &format!("{id}/purge"),
                        ));
                    }
                }
                t("Действия", "Actions")
            }
            "service-command" => {
                let (h, r) = id.split_once('/').context("Host")?;
                let (service, a) = r.rsplit_once('/').context("Action")?;
                let (kind, s) = service.split_once(' ').context("Unit")?;
                if matches!(kind, "image" | "compose") {
                    let cmd = tero_deploy::manage(s, kind, a)?;
                    if a == "review" {
                        self.execute(h, &format!("update/{kind}/{s}"), &cmd)?;
                        self.dismiss(ui);
                    } else if a == "purge" {
                        self.sheet(
                            ui,
                            "purge",
                            h,
                            t("Удалить данные?", "Delete data?"),
                            t(
                                "Docker удалит тома проекта. Это действие нельзя отменить.",
                                "Docker will remove project volumes. This cannot be undone.",
                            ),
                            t("Проверить команду", "Review command"),
                            vec![],
                        );
                        self.plans.insert("purge".into(), cmd);
                    } else {
                        self.confirm(ui, h, &cmd)
                    }
                    return Ok(());
                }
                let name = tero_deploy::quote(s);
                let cmd = match (kind, a) {
                    ("container", "status") => format!("docker inspect -- {name}"),
                    ("container", "logs") => format!("docker logs --tail 100 -- {name}"),
                    ("container", _) => format!("docker {a} -- {name}"),
                    (_, "logs") => format!("journalctl --no-pager -n 100 -u {name}"),
                    _ => format!("systemctl --no-pager {a} -- {name}"),
                };
                self.confirm(ui, h, &cmd);
                return Ok(());
            }
            "recipe" => {
                let (h, k) = id.split_once('/').context("Recipe")?;
                self.confirm(ui, h, &tero_deploy::recipe(k)?);
                return Ok(());
            }
            "repo" => {
                fields = vec![
                    entry("Git URL", ""),
                    entry(t("Ветка или тег", "Branch or tag"), ""),
                ];
                ok = t("Получить проект", "Fetch project");
                msg=t("Tero скопирует репозиторий в ~/.tero на сервере. Перед запуском вы увидите конфигурацию.","Tero will clone into ~/.tero on the server. Review the configuration before running it.").into();
                t("Развернуть проект", "Deploy project")
            }
            _ => bail!("Unknown action {op}"),
        };
        self.sheet(ui, op, id, title, &msg, ok, fields);
        Ok(())
    }
    pub(super) fn confirm(&mut self, ui: &App, id: &str, cmd: &str) {
        self.plans.insert(id.into(), cmd.into());
        let name = self.c.host(id).map(|h| h.name.clone()).unwrap_or_default();
        self.sheet(
            ui,
            "cmd",
            id,
            &name,
            cmd,
            self.tr("Выполнить", "Run"),
            vec![],
        );
    }
    pub(super) fn submit(&mut self, ui: &App) -> Result<()> {
        let id = self.dialog.id.clone();
        let v = self.dialog.values.clone();
        let op = self.dialog.kind.clone();
        let op = op.as_str();
        match op {
            "folder-style" => return self.save_folder_style(ui, id, &v),
            "folder-delete" => return self.delete_folder(ui, &id),
            "assign" => {
                let h = self
                    .c
                    .hosts
                    .iter_mut()
                    .find(|h| h.id == id)
                    .context("Host")?;
                for (g, checked) in self.c.groups.iter().zip(&v) {
                    h.set_group(g, checked == "1")
                }
            }
            "group" | "members" => {
                let first = usize::from(op == "group");
                let target = if first == 1 {
                    let n = v[0].trim();
                    ensure!(
                        !n.is_empty() && !self.c.groups.iter().any(|g| g == n),
                        "{}",
                        self.tr(
                            "Укажите уникальное название папки",
                            "Enter a unique folder name"
                        )
                    );
                    self.c.groups.push(n.into());
                    self.nav = format!("g:{n}");
                    Some(n)
                } else {
                    id.strip_prefix("g:")
                };
                for (h, checked) in self.c.hosts.iter_mut().zip(v.iter().skip(first)) {
                    if let Some(g) = target {
                        h.set_group(g, checked == "1")
                    } else if id == "fav" {
                        h.favorite = checked == "1"
                    }
                }
                self.selected.clear();
            }
            "new" | "edit" => {
                ensure!(!self.waiting.contains(&id), "Command in progress");
                let mut h = if op == "new" {
                    Host {
                        id: uid(),
                        ..Default::default()
                    }
                } else {
                    self.c.host(&id)?.clone()
                };
                h.name = v[0].trim().into();
                h.addr = v[1].trim().into();
                h.user = v[2].trim().into();
                ensure!(
                    !h.addr.is_empty(),
                    "{}",
                    self.tr("Укажите IP или домен", "Enter an IP or domain")
                );
                ensure!(
                    !h.user.is_empty(),
                    "{}",
                    self.tr("Укажите пользователя", "Enter a username")
                );
                h.port = number(&v[3], 1, 65535).map_err(|_| {
                    anyhow::anyhow!(
                        "{}",
                        self.tr("Порт от 1 до 65535", "Port must be between 1 and 65535")
                    )
                })? as u16;
                if h.name.is_empty() {
                    h.name = h.addr.clone()
                }
                h.key = v[5].trim_matches('"').into();
                h.secret = v[4].clone();
                h.group = v[6].trim().into();
                h.extra_groups.retain(|g| g != &h.group);
                h.country = v[7].clone();
                h.os = v[8].clone();
                h.watch = v[9] == "1";
                h.proxy = v[10].trim().into();
                h.via = v[11]
                    .split(',')
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(|n| {
                        self.c
                            .hosts
                            .iter()
                            .find(|h| h.name == n)
                            .map(|h| h.id.clone())
                            .context("Unknown hop")
                    })
                    .collect::<Result<_>>()?;
                if h.setup != v[12] {
                    h.step = 0
                }
                h.setup = v[12].clone();
                h.tunnels = v[13].clone();
                h.validate()?;
                if op == "edit" {
                    let old = self.c.host(&id)?;
                    if old.endpoint() != h.endpoint()
                        || old.user != h.user
                        || old.via != h.via
                        || old.proxy != h.proxy
                    {
                        ensure!(
                            !self.tabs.iter().any(|t| t.host == id),
                            "Close active sessions first"
                        );
                        h.step = 0;
                        h.bash = None;
                        self.health.remove(&id);
                        for g in self.c.agents.values_mut() {
                            g.hosts.retain(|host| host != &id)
                        }
                    }
                }
                ensure!(
                    !self.c.hosts.iter().any(|x| x.id != id && x.name == h.name),
                    "Name in use"
                );
                if h.country.is_empty()
                    && !self.c.prefs.geo.is_empty()
                    && let Ok(ip) = h.addr.parse()
                {
                    let reader = maxminddb::Reader::open_readfile(&self.c.prefs.geo)?;
                    if let Ok(Some(country)) = reader
                        .lookup(ip)
                        .and_then(|entry| entry.decode::<maxminddb::geoip2::Country>())
                    {
                        h.country = country.country.iso_code.unwrap_or_default().into()
                    }
                }
                let mut c = self.c.clone();
                if !h.group.is_empty() && !c.groups.contains(&h.group) {
                    c.groups.push(h.group.clone())
                }
                let key = h.id.clone();
                if let Some(i) = c.hosts.iter().position(|x| x.id == key) {
                    c.hosts[i] = h
                } else {
                    c.hosts.push(h)
                }
                c.route(&key)?;
                self.c = c;
                self.nav = "all".into();
                ui.set_query("".into());
                self.selected = vec![key];
            }
            "delete" => {
                ensure!(
                    !self.c.hosts.iter().any(|h| h.via.contains(&id)),
                    "Server used as a hop"
                );
                self.c.hosts.retain(|h| h.id != id);
                self.c
                    .workspaces
                    .retain(|_, w| !w.groups.iter().any(|g| g.hosts.contains(&id)));
                for t in self.tabs.iter().filter(|t| t.host == id) {
                    self.tiling.detach(&t.id);
                }
                self.tabs.retain(|t| t.host != id);
                for a in self.c.agents.values_mut() {
                    a.hosts.retain(|x| x != &id)
                }
                self.selected.clear();
                self.show_tab(ui, "", false)
            }
            "proxy" => {
                ensure!(
                    !v[0].is_empty()
                        && (v[1].starts_with("http://") || v[1].starts_with("socks5://")),
                    "Invalid proxy"
                );
                self.c.proxies.insert(v[0].clone(), v[1].clone());
            }
            "keygen" => {
                let Some(file) = rfd::FileDialog::new()
                    .set_file_name("tero_ed25519")
                    .save_file()
                else {
                    return Ok(());
                };
                ensure!(!file.exists(), "File exists");
                tero_ssh::generate(&file, &v[0])?;
                self.notify(ui, &file.display().to_string())
            }
            "import" => {
                for (mut h, selected) in self.pending.drain(..).zip(&v) {
                    if selected == "1" && !self.c.hosts.iter().any(|x| x.name == h.name) {
                        h.id = uid();
                        self.c.hosts.push(h)
                    }
                }
            }
            "backup" | "restore" => {
                ensure!(!v[0].is_empty(), "Password required");
                let picker = rfd::FileDialog::new().add_filter("Tero", &["tero"]);
                if op == "backup" {
                    let Some(path) = picker.set_file_name("Tero.tero").save_file() else {
                        return Ok(());
                    };
                    std::fs::write(path, tero_storage::export(&self.c, &v[0])?)?
                } else {
                    let Some(path) = picker.pick_file() else {
                        return Ok(());
                    };
                    ensure!(path.metadata()?.len() < 16_777_216, "Backup too large");
                    let c = tero_storage::import(&std::fs::read(path)?, &v[0])?;
                    self.plans
                        .insert("restore".into(), serde_json::to_string(&c)?);
                    self.sheet(
                        ui,
                        "restore-confirm",
                        "",
                        self.tr("Заменить каталог?", "Replace catalog?"),
                        &format!("{} · {}", c.hosts.len(), self.tr("серверов", "servers")),
                        self.tr("Заменить", "Replace"),
                        vec![],
                    );
                    return Ok(());
                }
            }
            "discard-lua" => {
                self.dismiss(ui);
                return self.lua_action(ui, "lua-discard");
            }
            "discard-prefs" => {
                self.dismiss(ui);
                return self.preferences(ui, "discard-prefs");
            }
            "restore-confirm" => {
                ensure!(self.tabs.is_empty(), "Close SSH tabs first");
                let restored =
                    serde_json::from_str(&self.plans.remove("restore").context("Backup")?)?;
                self.stop_mcp(ui);
                self.c = restored;
                self.hub = platform::Hub::load(&self.c);
                self.extensions = plugins::registry(&self.c);
                self.plugin_list(ui);
                self.style = profile::Style::default();
                self.reset_preferences(ui);
                self.sync_listeners();
                self.nav = "all".into();
                self.health.clear();
                self.selected.clear()
            }
            "snippet" => {
                ensure!(
                    !v[0].is_empty() && !v[1].is_empty(),
                    "Name and command required"
                );
                self.c.snippets.insert(v[0].clone(), v[1].clone());
            }
            "find" => {
                let tab = self.tab(&id)?;
                ensure!(!v[0].is_empty() && tab.screen.find(&v[0]), "No matches");
                tab.dirty = true
            }
            "trust" => {
                let (endpoint, fp, action) = serde_json::from_str::<(String, String, String)>(
                    &self.plans.remove("trust").context("Expired")?,
                )?;
                ensure!(!self.c.pins.contains_key(&endpoint), "Already pinned");
                self.c.pins.insert(endpoint, fp);
                self.dismiss(ui);
                self.save(ui)?;
                if action == "probe" {
                    return self.form(ui, "overview", &id);
                } else if action == "connect" {
                    return self.connect(ui, &id, false);
                } else {
                    let (kind, cmd): (String, String) = serde_json::from_str(
                        &self
                            .plans
                            .remove(&format!("pending/{id}"))
                            .context("Expired")?,
                    )?;
                    return self.execute(&id, &kind, &cmd);
                }
            }
            "purge" | "update" => {
                let cmd = self.plans.remove(op).context("Expired")?;
                self.confirm(ui, &id, &cmd);
                return Ok(());
            }
            "cmd" => {
                let cmd = self.plans.remove(&id).context("Expired")?;
                self.execute(&id, "cmd", &cmd)?;
                self.notify(ui, self.tr("Команда запущена", "Running command"));
            }
            "repo" => {
                let project = format!("tero-{}", &uid()[..10]);
                let cmd = tero_deploy::preview(&v[0], &v[1], &project)?;
                self.execute(&id, &format!("repo/{project}"), &cmd)?
            }
            "apply" => {
                let (project, sha, file) = serde_json::from_str::<(String, String, String)>(
                    self.plans.get("project").context("Expired")?,
                )?;
                let cmd = tero_deploy::apply(
                    &project,
                    &sha,
                    &file,
                    v.first().map_or("", String::as_str),
                )?;
                let cmd = tero_deploy::register(&project, &cmd, &file)?;
                self.confirm(ui, &id, &cmd);
                return Ok(());
            }
            "setup" => self.next_step(&id)?,
            _ if op.starts_with("fs-") => return self.file_submit(ui, op, &id, &v),
            _ if op.starts_with("agent-") => return self.agent_submit(ui, op, &id, &v),
            _ => return Ok(()),
        }
        self.dismiss(ui);
        self.save(ui)
    }
}
