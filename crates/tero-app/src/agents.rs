use super::*;
use forms::{button, entry, toggle};
use serde_json::json;
use tero_mcp::{LocalServer, key_id};

#[derive(Default)]
enum ReturnTo {
    #[default]
    Workspace,
    Preferences,
    Lua,
    Files,
}

#[derive(Default)]
pub(super) struct Runtime {
    back: ReturnTo,
    pub server: Option<LocalServer>,
    pub started: u64,
    pub filter: String,
    pub query: String,
    pub failed_only: bool,
    pub queue: agent_requests::Queue,
    relay: Option<tokio::task::JoinHandle<()>>,
}
impl State {
    pub(super) fn endpoint(&self) -> String {
        format!("http://127.0.0.1:{}/mcp", self.c.mcp.port)
    }
    pub(super) fn open_mcp(&mut self, ui: &App) {
        if !self.dialog.kind.is_empty() {
            self.dismiss(ui)
        }

        if !ui.get_mcp_active() {
            self.mcp.back = if ui.get_lua_active() {
                ReturnTo::Lua
            } else if ui.get_prefs_active() {
                ReturnTo::Preferences
            } else if ui.get_browser() {
                ReturnTo::Files
            } else {
                ReturnTo::Workspace
            };
        }
        ui.set_browser(false);
        ui.set_prefs_active(false);
        ui.set_lua_active(false);
        ui.set_mcp_open(true);
        self.render_tabs(ui);
        ui.set_mcp_active(true);
        self.plugin_list(ui);
        self.render_mcp(ui);
        ui.invoke_take_focus();
    }
    pub(super) fn init_mcp(&mut self, ui: &App) {
        self.sync_listeners();
        if self.c.mcp.autostart
            && let Err(e) = self.start_http(self.c.mcp.port)
        {
            self.error(ui, e)
        }
    }
    fn start_http(&mut self, port: u16) -> Result<()> {
        ensure!(port >= 1024, "Port 1024–65535");
        let (tx, mut rx) = mpsc::channel(32);
        let server = LocalServer::bind(port, tx)
            .context(self.tr("Не удалось открыть порт MCP", "Could not bind MCP port"))?;
        server.set_keys(self.c.agents.keys());
        let events = self.tx.clone();
        let relay = tokio::spawn(async move {
            while let Some(req) = rx.recv().await {
                if events.send(Event::Agent(req)).await.is_err() {
                    break;
                }
            }
        });
        if let Some(task) = self.mcp.relay.replace(relay) {
            task.abort()
        }
        self.count_denied();
        self.mcp.server = Some(server);
        self.mcp.started = now();
        Ok(())
    }
    fn stop_http(&mut self, ui: &App) {
        self.count_denied();
        self.mcp.server = None;
        if let Some(task) = self.mcp.relay.take() {
            task.abort()
        }
        self.cancel_agent_work(ui, |a| a.http);
    }
    pub(super) fn stop_mcp(&mut self, ui: &App) {
        self.stop_http(ui);
        for (_, t) in self.listeners.drain() {
            t.abort();
        }
        self.cancel_agent_work(ui, |_| true);
        self.mcp = Default::default();
    }
    pub(super) fn sync_listeners(&mut self) {
        if let Some(http) = &self.mcp.server {
            http.set_keys(self.c.agents.keys())
        }
        self.listeners.retain(|key, task| {
            if !self.c.mcp.stdio || !self.c.agents.contains_key(key) || task.is_finished() {
                task.abort();
                false
            } else {
                true
            }
        });
        if !self.c.mcp.stdio {
            return;
        }
        for key in self.c.agents.keys() {
            if self.listeners.contains_key(key) {
                continue;
            }
            let key = key.clone();
            let events = self.tx.clone();
            self.listeners.insert(key.clone(),tokio::spawn(async move{
                let (tx,mut rx)=mpsc::channel(10);
                tokio::select!{
                    _=async{while let Some(req)=rx.recv().await{if events.send(Event::Agent(req)).await.is_err(){break}}}=>{},
                    _=tero_mcp::listen(key,tx)=>{let _=events.send(Event::Notice("MCP stdio offline".into())).await;}
                }
            }));
        }
    }
    fn credential(&self, id: &str) -> Result<String> {
        self.c
            .agents
            .keys()
            .find(|k| key_id(k) == id)
            .cloned()
            .context("Revoked")
    }
    fn save_grant(&mut self, ui: &App, key: String, grant: Option<tero_core::Grant>) -> Result<()> {
        let fingerprint = key_id(&key);
        let old = self.c.agents.remove(&key);
        if let Some(g) = grant {
            self.c.agents.insert(key.clone(), g);
        }
        if let Some(db) = &self.db
            && let Err(e) = db.save(&self.c)
        {
            self.c.agents.remove(&key);
            if let Some(g) = old {
                self.c.agents.insert(key, g);
            }
            return Err(e);
        }
        if old.is_some() {
            self.cancel_agent_work(ui, |a| a.id == fingerprint)
        }
        self.sync_listeners();
        if !self.c.agents.contains_key(&key) {
            self.mcp.filter.clear()
        }
        self.render_mcp(ui);
        Ok(())
    }
    pub(super) fn agent_action(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        match op {
            "agent-close" => {
                ui.set_mcp_open(false);
                self.render_tabs(ui);
                if ui.get_mcp_active() {
                    ui.set_mcp_active(false);
                    match std::mem::take(&mut self.mcp.back) {
                        ReturnTo::Preferences if !ui.get_page().is_empty() => {
                            self.preferences(ui, "resume-prefs")?
                        }
                        ReturnTo::Lua if ui.global::<LuaUi>().get_resume() => {
                            self.lua_action(ui, "lua")?
                        }
                        ReturnTo::Files if !self.files.tab.is_empty() => {
                            ui.set_browser(true);
                            self.archive_question(ui);
                        }
                        _ => {}
                    }
                    ui.invoke_take_focus();
                    self.changes = true;
                }
            }
            "agent-server" => {
                if self.mcp.server.as_ref().is_some_and(LocalServer::running) {
                    self.stop_http(ui)
                } else {
                    self.start_http(self.c.mcp.port)?
                }
                self.render_mcp(ui)
            }
            "agent-search" => {
                self.mcp.query = id.chars().take(100).collect();
                self.render_mcp(ui);
            }
            "agent-failures" => {
                self.mcp.failed_only = !self.mcp.failed_only;
                self.render_mcp(ui);
            }
            "agent-detail" => {
                let m = ui.global::<Mcp>();
                let row = m.get_activity().row_data(id.parse()?).context("Activity")?;
                let key = row.id.as_str();
                let mut fields = Vec::new();
                if self.c.agents.keys().any(|k| key_id(k) == key) {
                    fields.push(button(
                        self.tr("Права и настройки ключа", "Key and permissions"),
                        "agent-view",
                        key,
                    ));
                }
                let description = format!(
                    "{}  ·  {}\n{}  ·  {}\n\n{}",
                    row.title, row.user, row.detail, row.meta, row.subtitle
                );
                self.sheet(
                    ui,
                    op,
                    id,
                    self.tr("Действие агента", "Agent activity"),
                    &description,
                    "",
                    fields,
                );
            }
            "agent-filter" => {
                self.mcp.filter = if self.mcp.filter == id {
                    String::new()
                } else {
                    id.into()
                };
                self.render_mcp(ui)
            }
            "agent-url" => {
                arboard::Clipboard::new()?.set_text(self.endpoint())?;
                self.notify(ui, self.tr("Адрес скопирован", "URL copied"))
            }
            "agent-settings" => {
                let p = &self.c.mcp;
                let f = vec![
                    entry(self.tr("Порт localhost", "Localhost port"), p.port),
                    entry(
                        self.tr("Параллельные команды (1–16)", "Parallel commands (1–16)"),
                        p.parallel,
                    ),
                    entry(
                        self.tr("Таймаут команды, с (5–110)", "Command timeout, s (5–110)"),
                        p.timeout,
                    ),
                    toggle(
                        self.tr("Запускать HTTP вместе с Tero", "Start HTTP with Tero"),
                        p.autostart,
                    ),
                    toggle(self.tr("Разрешить stdio", "Enable stdio"), p.stdio),
                ];
                self.sheet(
                    ui,
                    op,
                    "",
                    self.tr("Настройки MCP", "MCP settings"),
                    self.tr(
                        "HTTP доступен только на этом компьютере.",
                        "HTTP is only available on this computer.",
                    ),
                    self.tr("Сохранить", "Save"),
                    f,
                )
            }
            "agent-add" | "agent-edit" => {
                let grant = if op == "agent-edit" {
                    self.c.agents[&self.credential(id)?].clone()
                } else {
                    tero_core::Grant {
                        read_only: true,
                        ..Default::default()
                    }
                };
                let mut f = vec![
                    entry(self.tr("Имя агента", "Agent name"), grant.name),
                    toggle(self.tr("Только чтение", "Read only"), grant.read_only),
                ];
                let mut lua = toggle(self.tr("Профили Lua", "Lua profiles"), grant.lua);
                lua.section = self.tr("Права в Tero", "Tero permissions").into();
                f.push(lua);
                f.push(toggle(self.tr("Плагины", "Plugins"), grant.plugins));
                f.push(toggle(
                    self.tr("Выделенный текст терминала", "Terminal selection"),
                    grant.selection,
                ));
                for h in &self.c.hosts {
                    f.push(toggle(&h.name, grant.hosts.contains(&h.id)))
                }
                for (n, c) in &self.c.snippets {
                    let mut field = toggle(n, grant.presets.contains(&format!("{n}\n{c}")));
                    if f.len() == 5 + self.c.hosts.len() {
                        field.section = self
                            .tr(
                                "Без подтверждения при доступе к командам",
                                "Auto-approved when commands are enabled",
                            )
                            .into();
                    }
                    f.push(field)
                }
                self.sheet(ui,op,id,if op=="agent-add"{self.tr("Новый ключ Tero","New Tero key")}else{self.tr("Права агента","Agent permissions")},self.tr("Для команд, установки плагинов и изменения Lua отключите «Только чтение». Для Lua и плагинов сервер не нужен.","Turn off Read only for commands, plugin changes and Lua edits. Lua and plugins work without a host."),if op=="agent-add"{self.tr("Создать ключ","Create key")}else{self.tr("Сохранить","Save")},f)
            }
            "agent-view" => {
                let k = self.credential(id)?;
                let grant = self.c.agents[&k].clone();
                let names = grant
                    .hosts
                    .iter()
                    .filter_map(|s| self.c.host(s).ok())
                    .filter(|_| !self.c.prefs.mask)
                    .map(|h| h.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut actions = vec![
                    button(
                        self.tr("Копировать ключ Tero", "Copy Tero key"),
                        "agent-key",
                        id,
                    ),
                    button(
                        self.tr("Скопировать настройки HTTP", "Copy HTTP config"),
                        "agent-http",
                        id,
                    ),
                ];
                if self.c.mcp.stdio {
                    actions.push(button(
                        self.tr("Скопировать настройки stdio", "Copy stdio config"),
                        "agent-copy",
                        id,
                    ))
                }
                actions.extend([
                    button(
                        self.tr("Изменить права", "Edit permissions"),
                        "agent-edit",
                        id,
                    ),
                    button(
                        self.tr("Отозвать доступ", "Revoke access"),
                        "agent-revoke",
                        id,
                    ),
                ]);
                let msg=format!("{}  ·  {}\n{names}\n\n{}",self.tr("Ключ","Key"),&id[..8],self.tr("Конфигурация содержит ключ. Вставьте её в настройки MCP, не в чат.","Configurations include your key. Store it in client settings and keep it out of chat."));
                self.sheet(ui, op, id, &grant.name, &msg, "", actions)
            }
            "agent-key" | "agent-copy" | "agent-http" => {
                let key = self.credential(id)?;
                let value = match op {
                    "agent-key" => key,
                    "agent-http" => serde_json::to_string_pretty(
                        &json!({"mcpServers":{"tero":{"type":"http","url":self.endpoint(),"headers":{"Authorization":format!("Bearer {key}")}}}}),
                    )?,
                    _ => serde_json::to_string_pretty(
                        &json!({"mcpServers":{"tero":{"command":std::env::current_exe()?.with_file_name("tero-mcp.exe"),"env":{"TERO_AGENT_TOKEN":key}}}}),
                    )?,
                };
                arboard::Clipboard::new()?.set_text(value)?;
                self.notify(
                    ui,
                    self.tr(
                        "Скопировано. В буфере есть ключ доступа.",
                        "Copied. Clipboard contains a secret.",
                    ),
                )
            }
            "agent-revoke" => {
                let name = &self.c.agents[&self.credential(id)?].name;
                self.sheet(
                    ui,
                    op,
                    id,
                    self.tr("Отозвать ключ?", "Revoke key?"),
                    &format!(
                        "{name}\n{}",
                        self.tr(
                            "Агент потеряет доступ ко всем выбранным серверам.",
                            "The agent will lose access to all assigned servers."
                        )
                    ),
                    self.tr("Отозвать", "Revoke"),
                    vec![],
                )
            }
            _ => bail!("Unknown MCP action"),
        }
        Ok(())
    }
    pub(super) fn agent_submit(
        &mut self,
        ui: &App,
        op: &str,
        id: &str,
        v: &[String],
    ) -> Result<()> {
        match op {
            "agent-settings" => {
                let p = tero_core::McpSettings {
                    port: v[0].trim().parse()?,
                    parallel: v[1].trim().parse()?,
                    timeout: v[2].trim().parse()?,
                    autostart: v[3] == "1",
                    stdio: v[4] == "1",
                };
                ensure!(
                    p.port >= 1024
                        && (1..=16).contains(&p.parallel)
                        && (5..=110).contains(&p.timeout),
                    "{}",
                    self.tr(
                        "Порт 1024–65535, команды 1–16, таймаут 5–110 с",
                        "Port 1024–65535, commands 1–16, timeout 5–110 s"
                    )
                );
                let restart = self.mcp.server.is_some() && self.c.mcp.port != p.port;
                let old = std::mem::replace(&mut self.c.mcp, p);
                if let Err(e) = (|| -> Result<()> {
                    if let Some(db) = &self.db {
                        db.save(&self.c)?
                    }
                    if restart {
                        self.start_http(self.c.mcp.port)?
                    }
                    Ok(())
                })() {
                    self.c.mcp = old;
                    if let Some(db) = &self.db {
                        db.save(&self.c)?
                    }
                    return Err(e);
                }
                if restart {
                    self.cancel_agent_work(ui, |a| a.http)
                }
                if !self.c.mcp.stdio {
                    self.cancel_agent_work(ui, |a| !a.http)
                }
                self.sync_listeners();
            }
            "agent-add" | "agent-edit" => {
                ensure!(v.len() >= 5 + self.c.hosts.len(), "Grant");
                let name = v[0].trim();
                ensure!(
                    !name.is_empty()
                        && name.chars().count() <= 40
                        && !name.chars().any(char::is_control),
                    "{}",
                    self.tr(
                        "Введите имя до 40 символов",
                        "Enter a name up to 40 characters"
                    )
                );
                ensure!(
                    !self
                        .c
                        .agents
                        .iter()
                        .any(|(k, a)| a.name.eq_ignore_ascii_case(name) && key_id(k) != id),
                    "{}",
                    self.tr("Имя уже занято", "Name in use")
                );
                let hosts = self
                    .c
                    .hosts
                    .iter()
                    .zip(&v[5..])
                    .filter(|(_, s)| *s == "1")
                    .map(|(h, _)| h.id.clone())
                    .collect::<Vec<_>>();
                let (lua, plugins, selection) = (v[2] == "1", v[3] == "1", v[4] == "1");
                ensure!(
                    !hosts.is_empty() || lua || plugins,
                    "{}",
                    self.tr(
                        "Выберите сервер, Lua или плагины",
                        "Choose a host, Lua or plugins"
                    )
                );
                let read_only = v[1] == "1";
                let presets = self
                    .c
                    .snippets
                    .iter()
                    .zip(&v[5 + self.c.hosts.len()..])
                    .filter(|(_, s)| !read_only && *s == "1")
                    .map(|((n, c), _)| format!("{n}\n{c}"))
                    .collect();
                let key = if op == "agent-edit" {
                    self.credential(id)?
                } else {
                    tero_mcp::new_key()
                };
                let public = key_id(&key);
                self.save_grant(
                    ui,
                    key,
                    Some(tero_core::Grant {
                        name: name.into(),
                        hosts,
                        presets,
                        read_only,
                        lua,
                        plugins,
                        selection,
                    }),
                )?;
                return self.agent_action(ui, "agent-view", &public);
            }
            "agent-revoke" => self.save_grant(ui, self.credential(id)?, None)?,
            "agent-confirm" => return self.approve_agent(ui),
            _ => bail!("Unknown MCP action"),
        }
        self.dismiss(ui);
        self.render_mcp(ui);
        Ok(())
    }
}
