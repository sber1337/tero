use super::*;
use forms::button;

impl State {
    pub(super) fn host_item(&self, h: &Host) -> Item {
        let p = &self.c.prefs;
        let (logo, label) = brands::os(&h.os);
        let (country, code, _) = brands::country(&h.country, p.ru);
        let stats = self.health.get(&h.id);
        let sample = stats.and_then(|m| m.sample.as_ref());
        let online = self.tabs.iter().any(|t| t.host == h.id && t.link.is_some());
        let title = if p.mask && !h.addr.is_empty() {
            h.name.replace(&h.addr, "••••")
        } else {
            h.name.clone()
        };
        let mut groups = Vec::new();
        if !h.group.is_empty() {
            groups.push(h.group.as_str())
        }
        groups.extend(h.extra_groups.iter().map(String::as_str));
        Item {
            tint: Default::default(),
            id: h.id.as_str().into(),
            title: title.into(),
            pic: self
                .icons
                .get(logo)
                .unwrap_or(&self.icons["server"])
                .clone(),
            flag: self
                .icons
                .get(&format!("flag:{code}"))
                .cloned()
                .unwrap_or_default(),
            country: country.into(),
            mark: h.favorite,
            chosen: self.selected.contains(&h.id),
            subtitle: if p.mask {
                "•••.•••.•••.•••"
            } else {
                h.addr.as_str()
            }
            .into(),
            user: h.user.as_str().into(),
            port: h.port.to_string().into(),
            auth: if !h.key.is_empty() {
                self.tr("SSH-ключ", "SSH key")
            } else if h.secret.is_empty() {
                "SSH"
            } else {
                self.tr("Пароль", "Password")
            }
            .into(),
            group: groups.join(", ").into(),
            meta: if !label.is_empty() {
                label
            } else if !h.os.is_empty() {
                &h.os
            } else {
                "SSH"
            }
            .into(),
            detail: sample.map(|s| s.summary()).unwrap_or_default().into(),
            state: if online {
                1
            } else if stats.is_some_and(|s| s.failed) {
                2
            } else {
                0
            },
            ping: stats
                .and_then(|m| m.ping)
                .map(|ms| format!("{} {}", ms, self.tr("мс", "ms")))
                .unwrap_or_default()
                .into(),
            cpu: sample.and_then(|s| s.cpu).map_or(-1, |v| v.min(100) as i32),
            ram: sample.and_then(|s| s.ram).map_or(-1, |v| v.min(100) as i32),
            disk: sample.map(|s| s.disk.as_str()).unwrap_or_default().into(),
        }
    }

    pub(super) fn workspace(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        let ru = self.c.prefs.ru;
        let tr = |a: &'static str, b: &'static str| if ru { a } else { b };
        match op {
            "next-host" | "prev-host" => {
                let list = ui.get_hosts();
                let i = list
                    .iter()
                    .position(|h| h.id == ui.get_chosen())
                    .unwrap_or(0);
                let step = if id == "row" {
                    ui.global::<Studio>().get_columns().max(1) as usize
                } else {
                    1
                };
                let idx = if id == "row" && ui.get_folders().row_count() > 0 {
                    folders::neighbor(ui.get_folders(), step, i, op == "next-host")
                } else if op == "next-host" {
                    (i + step).min(list.row_count().saturating_sub(1))
                } else {
                    i.saturating_sub(step)
                };
                if let Some(h) = list.row_data(idx) {
                    self.act(ui, "select", &h.id)?
                }
            }
            "style" => {
                ui.global::<Studio>().set_style_section(0);
                self.sheet(ui, op, "", tr("Терминал", "Terminal"), "", "", vec![]);
                self.style_preview(ui);
                let id = ui.get_focused();
                let candidates = self
                    .tabs
                    .iter()
                    .filter(|t| {
                        !self.tiling.together(&id, &t.id) && self.tiling.siblings(&t.id).len() == 1
                    })
                    .filter_map(|t| {
                        self.c.host(&t.host).ok().map(|h| {
                            let mut row = self.host_item(h);
                            row.id = t.id.as_str().into();
                            row
                        })
                    })
                    .collect();
                ui.global::<Studio>().set_available(model(candidates));
                ui.global::<Studio>()
                    .set_layout(self.style.layout(&self.c.prefs) as i32);
            }
            "prompt" => self.prompt_editor(ui, id)?,
            "quick" => {
                let mut fields = self
                    .c
                    .snippets
                    .iter()
                    .map(|(name, cmd)| {
                        let mut action = button(name, "snippet", name);
                        if let Some(brand) = brands::command(cmd) {
                            action.brand = brands::load(brand);
                            action.native = true;
                        }
                        action
                    })
                    .collect::<Vec<_>>();
                fields.push(button(tr("Добавить команду", "Add command"), "snippet", ""));
                fields.push(button(tr("Все команды", "Manage commands"), "commands", ""));
                self.sheet(ui, op, "", tr("Команды", "Commands"), "", "", fields);
            }
            "sftp-pick" => {
                self.dismiss(ui);
                if let Some(t) = self.tabs.iter().find(|t| t.host == id && t.link.is_some()) {
                    let key = t.id.clone();
                    self.file_action(ui, "files", &key)?;
                } else {
                    self.connect(ui, id, false)?;
                    self.pending_sftp = ui.get_focused().to_string();
                }
            }
            "palette" | "sftp-hosts" | "palette-filter" => {
                let files = op == "sftp-hosts"
                    || op == "palette-filter" && self.dialog.kind == "sftp-hosts";
                let q = if op == "palette-filter" {
                    id.trim().to_lowercase()
                } else {
                    String::new()
                };
                let kind = if files { "sftp-hosts" } else { "palette" };
                let mut results = Vec::new();
                for h in &self.c.hosts {
                    let mut row = self.host_item(h);
                    if ![&row.title, &row.subtitle, &row.meta, &row.group, &row.user]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&q))
                    {
                        continue;
                    }
                    row.detail = if files { "sftp-pick" } else { "connect" }.into();
                    results.push(row);
                }
                if !files {
                    for (a, b, action, ic, shortcut) in [
                        ("Добавить сервер", "Add server", "new", "plus", "Alt N"),
                        ("Новая папка", "New folder", "group", "folder", ""),
                        (
                            "Рабочие пространства",
                            "Workspaces",
                            "desk",
                            "grid",
                            "Ctrl Shift T",
                        ),
                        (
                            "RDP · VNC · X11",
                            "RDP · VNC · X11",
                            "graphics",
                            "network",
                            "Ctrl Shift Y",
                        ),
                        ("SFTP", "SFTP", "sftp-hosts", "folder", ""),
                        ("Темы терминала", "Terminal themes", "style", "terminal", ""),
                        (
                            "Профили Lua",
                            "Lua profiles",
                            "lua",
                            "terminal",
                            "Ctrl Shift L",
                        ),
                        ("Настройки", "Settings", "settings", "settings", "Ctrl ,"),
                        ("Ключи SSH", "SSH keys", "keys", "key", ""),
                        ("Импорт SSH", "Import SSH", "import", "download", ""),
                        (
                            "Агенты MCP",
                            "MCP agents",
                            "agents",
                            "network",
                            "Ctrl Shift M",
                        ),
                        ("Команды", "Commands", "quick", "command", ""),
                        ("Плагины", "Plugins", "plugins", "branch", ""),
                    ] {
                        if tr(a, b).to_lowercase().contains(&q) {
                            results.push(Item {
                                title: tr(a, b).into(),
                                detail: action.into(),
                                pic: icon(ic),
                                subtitle: shortcut.into(),
                                ..Default::default()
                            })
                        }
                    }
                    self.plugin_commands(ui, &q, &mut results);
                }
                if op != "palette-filter" {
                    self.sheet(
                        ui,
                        kind,
                        "",
                        if files {
                            tr("Выберите сервер для SFTP", "Choose an SFTP server")
                        } else {
                            tr("Найти сервер или действие", "Find a server or action")
                        },
                        "",
                        "",
                        vec![],
                    );
                }
                ui.set_results(model(results));
            }
            _ => bail!("workspace"),
        }
        Ok(())
    }
}
