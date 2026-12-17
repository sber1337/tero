use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tero_ai::{Action, Config, PROVIDERS, Reply, Turn};
use tero_policy::{Decision, Mode};
use tero_protocol::Frame;
use tero_vault::{Connection, Delta, Objects};
use tokio::task::JoinHandle;
mod chat;
mod logs;
mod owner;
mod setup;
#[cfg(test)]
mod tests;
mod vault;
#[derive(Clone, Default, Serialize, Deserialize)]
struct Conversation {
    name: String,
    turns: Vec<Turn>,
    #[serde(default)]
    recipient: String,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    ai: Config,
    dock_size: u16,
    chats: Vec<Conversation>,
    vaults: Vec<Connection>,
    active_device: String,
    admin_device: String,
    paused: bool,
}
pub(super) enum Update {
    Text(u64, String),
    Done(u64, Result<Reply>),
    Tool(u64, Result<chat::Outcome>),
    Models(u64, Result<Vec<String>>),
    Log(u64, bool, Result<String>),
    Vault(String, Result<Box<vault::Synced>>),
    Owner(String, Result<()>),
    Setup(setup::EventResult),
    Socket(String, Frame),
    Disconnected(String),
    Export(bool),
    Refresh(String, bool),
    KeyFile(String, Result<Option<Value>>),
}
async fn emit(tx: &Sender<Event>, e: Update) {
    let _ = tx.send(Event::Platform(Box::new(e))).await;
}
fn choice(op: &str, id: &str, label: &str, sub: &str) -> Item {
    Item {
        id: id.into(),
        meta: op.into(),
        title: label.into(),
        subtitle: sub.into(),
        ..Default::default()
    }
}
#[derive(Default)]
pub(super) struct Hub {
    saved: Saved,
    chat: usize,
    prompt_edit: Option<chat::PromptEdit>,
    expanded_output: Option<usize>,
    models: Vec<String>,
    model_id: u64,
    model_task: Option<JoinHandle<()>>,
    server: String,
    team: Option<String>,
    terminal: String,
    generation: u64,
    work: Option<JoinHandle<()>>,
    pending: Option<Action>,
    active: Option<Action>,
    opening: Option<Instant>,
    requested_mode: Option<String>,
    attachment: String,
    steps: u8,
    tokens: u64,
    undo: Option<chat::Edit>,
    edit: Option<chat::Edit>,
    logs: String,
    log_server: String,
    log_id: u64,
    log_task: Option<JoinHandle<()>>,
    log_due: u64,
    vault: usize,
    remote: Value,
    syncs: std::collections::BTreeMap<String, vault::Sync>,
    owner_task: Option<JoinHandle<()>>,
    setup: setup::Wizard,
    archive: bool,
    channels: std::collections::BTreeMap<String, vault::Channel>,
}
impl Drop for Hub {
    fn drop(&mut self) {
        for c in self.channels.values() {
            c.stop();
        }
        for job in [
            &self.work,
            &self.model_task,
            &self.log_task,
            &self.owner_task,
            &self.setup.task,
        ]
        .into_iter()
        .flatten()
        {
            job.abort()
        }
    }
}
impl Hub {
    pub(super) fn load(c: &Catalog) -> Self {
        let mut saved: Saved = serde_json::from_value(c.local_platform.clone()).unwrap_or_default();
        if saved.ai.provider.is_empty() {
            let first = &PROVIDERS[0];
            saved.ai = Config {
                provider: first.name.into(),
                url: first.url.into(),
                model: first.models[0].into(),
                ..Default::default()
            }
        }
        if saved.chats.is_empty() {
            saved.chats.push(Conversation::default())
        }
        let vault = saved
            .vaults
            .iter()
            .position(|v| v.device == saved.active_device)
            .unwrap_or_default();
        if let Some(selected) = saved.vaults.get_mut(vault) {
            selected.paused |= saved.paused;
            saved.paused = selected.paused;
            saved.active_device.clone_from(&selected.device);
        }
        let mut hub = Self::default();
        hub.saved = saved;
        hub.vault = vault;
        hub
    }
    fn stop(&mut self, p: &Platform) {
        self.generation += 1;
        if p.get_answering() {
            self.draw_answers(p);
        }
        if let Some(task) = self.work.take() {
            task.abort()
        }
        self.pending = None;
        self.active = None;
        self.opening = None;
        p.set_opening(false);
        p.set_activity("".into());
        p.set_review_kind("".into());
        p.set_server_fault(false);
        self.edit = None;
        p.set_busy(false);
        p.set_review("".into());
    }
    fn revoke(&mut self, p: &Platform) {
        self.stop(p);
        p.set_web(false);
        self.expanded_output = None;
        self.requested_mode = None;
        self.attachment.clear();
        self.undo = None;
        p.set_undo(false);
        p.set_attachment("".into());
        p.set_mode("Chat".into());
    }
    fn stop_logs(&mut self, p: &Platform) {
        self.log_id += 1;
        p.set_live(false);
        if let Some(t) = self.log_task.take() {
            t.abort()
        }
    }
}
impl State {
    fn persist_hub(&mut self) -> Result<()> {
        self.c.local_platform = serde_json::to_value(&self.hub.saved)?;
        if let Some(db) = &self.db {
            db.save(&self.c)?
        }
        Ok(())
    }
    fn set_target(&mut self, ui: &App, id: &str) {
        self.hub.team = None;
        let p = ui.global::<Platform>();
        let label = self
            .c
            .host(id)
            .map(|h| {
                if self.c.prefs.mask && h.name.contains(&h.addr) {
                    "SSH"
                } else {
                    &h.name
                }
            })
            .unwrap_or("");
        p.set_target(label.into());
        self.hub.server = id.into();
        self.hub.terminal = self
            .tabs
            .iter()
            .filter(|t| t.host == id && t.graphic.is_none() && t.link.is_some())
            .max_by_key(|t| t.id == ui.get_focused().as_str())
            .map(|t| t.id.clone())
            .unwrap_or_default();
        if p.get_page() == "Logs" && self.hub.log_server != id {
            self.hub.log_server = id.into();
            self.hub.logs.clear();
            p.set_sources(model(vec![]));
            p.set_selected("".into());
            p.set_lines(model(vec![]));
        }
    }
    pub(super) fn hub_action(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        let p = ui.global::<Platform>();
        if self.hub.model_task.is_some()
            && !matches!(op, "hub-filter-models" | "hub-copy" | "hub-resized")
        {
            self.hub.model_id += 1;
            if let Some(task) = self.hub.model_task.take() {
                task.abort();
            }
            p.set_loading_models(false);
        }
        match op {
            "hub-resized" => {
                let width = p.get_dock_size().round() as u16;
                if width != self.hub.saved.dock_size {
                    self.hub.saved.dock_size = width;
                    self.persist_hub()?;
                }
                self.changes = true;
            }
            "hub-dock" if ui.get_chat_width() > 0. => return self.hub_action(ui, "hub-hide", ""),
            "hub-ai" | "hub-dock" | "hub-logs" | "hub-vault" | "hub-close" | "hub-hide" => {
                let current = p.get_current();
                let page = match op {
                    "hub-ai" | "hub-dock" => {
                        p.set_ai_tab(true);
                        p.set_dock_size(self.hub.saved.dock_size.into());
                        "AI"
                    }
                    "hub-logs" => {
                        p.set_logs_tab(true);
                        "Logs"
                    }
                    "hub-vault" => {
                        p.set_vault_tab(true);
                        "Vault"
                    }
                    "hub-close" => {
                        let tab = if id.is_empty() { current.as_str() } else { id };
                        match tab {
                            "hub-ai" => {
                                self.hub.prompt_edit = None;
                                p.set_editing_prompt(false);
                                p.set_ai_tab(false);
                                p.set_prompt("".into());
                            }
                            "hub-logs" => {
                                p.set_logs_tab(false);
                                self.hub.log_server.clear();
                                p.set_sources(model(vec![]));
                                p.set_lines(model(vec![]));
                                p.set_selected("".into());
                                self.hub.logs.clear();
                            }
                            "hub-vault" => {
                                p.set_vault_tab(false);
                                p.set_access("".into());
                                self.hub.setup.close(&p);
                            }
                            _ => (),
                        }
                        if current != tab {
                            self.render_tabs(ui);
                            return Ok(());
                        }
                        ""
                    }
                    _ => "",
                };
                if !page.is_empty() && p.get_page() == page {
                    p.set_wide(op != "hub-dock");
                    self.render_tabs(ui);
                    self.changes = true;
                    return Ok(());
                }
                let initial = !page.is_empty();
                if self.hub.team.is_some() {
                    p.set_target("".into());
                }
                self.hub.revoke(&p);
                self.hub.team = None;
                self.hub.archive = false;
                self.hub.stop_logs(&p);
                p.set_setup_admin("".into());
                p.set_setup_otp("".into());
                p.set_access("".into());
                p.set_api_key("".into());
                p.set_sub("".into());
                p.set_status("".into());
                p.set_page(page.into());
                p.set_wide(op != "hub-dock" && initial);
                if initial {
                    let target = self
                        .tabs
                        .iter()
                        .find(|t| t.id == ui.get_focused().as_str())
                        .map(|t| t.host.clone())
                        .unwrap_or_else(|| ui.get_chosen().into());
                    let target = if page == "Logs" && self.c.host(&self.hub.log_server).is_ok() {
                        self.hub.log_server.clone()
                    } else if self.c.host(&target).is_ok() {
                        target
                    } else {
                        String::new()
                    };
                    self.set_target(ui, &target)
                }
                match page {
                    "AI" => self.draw_chat(&p),
                    "Logs"
                        if !self.hub.server.is_empty()
                            && self.db.is_some()
                            && p.get_sources().row_count() == 0 =>
                    {
                        self.logs_action(ui, "hub-discover", "")?;
                    }
                    "Vault" => {
                        self.vault_choices(&p);
                        if !self.hub.setup.step.is_empty() {
                            self.restore_setup(&p);
                        }
                        self.refresh_selected_vault(ui)?;
                    }
                    "" => ui.invoke_take_focus(),
                    _ => (),
                }
                self.render_tabs(ui);
                self.changes = true;
            }
            "hub-wide" => {
                p.set_wide(!p.get_wide());
                self.render_tabs(ui);
                self.changes = true
            }
            "hub-back" | "hub-dismiss" => {
                if p.get_page() == "Vault" && !self.hub.setup.step.is_empty() {
                    return self.setup_action(ui, "hub-on-back", "");
                }
                self.hub.requested_mode = None;
                if p.get_sub() == "grant" {
                    self.hub.stop(&p);
                }
                if op == "hub-back" && matches!(p.get_sub().as_str(), "providers" | "presets") {
                    p.set_sub("settings".into());
                    return Ok(());
                }
                p.set_sub("".into());
                p.set_api_key("".into());
                if p.get_page() == "Vault" {
                    self.vault_choices(&p)
                } else if p.get_page() == "AI" {
                    self.chat_labels(&p)
                }
            }
            "hub-access" => p.set_sub("access".into()),
            "hub-copy" => {
                arboard::Clipboard::new()?.set_text(id)?;
                p.set_status(self.tr("Скопировано", "Copied").into());
            }
            "hub-clear-context" => {
                self.hub.attachment.clear();
                p.set_attachment("".into())
            }
            "hub-add-vault" => {
                p.set_sub("connect".into());
                p.set_access("".into());
            }
            "hub-sources" => p.set_sub("sources".into()),
            "hub-team-target" => {
                let host = self.hub.remote["hosts"]
                    .as_array()
                    .and_then(|a| {
                        a.iter().find(|r| {
                            r["id"] == id
                                && r["rights"]
                                    .as_array()
                                    .is_some_and(|v| v.iter().any(|k| k == "ai"))
                        })
                    })
                    .context("Vault")?;
                let mode = self.hub.requested_mode.take();
                p.set_target(host["name"].as_str().unwrap_or("Vault").into());
                self.hub.revoke(&p);
                self.hub.server.clear();
                self.hub.terminal.clear();
                self.hub.team = Some(id.into());
                p.set_sub("".into());
                if let Some(mode) = mode {
                    self.chat_action(ui, "hub-mode", &mode)?;
                }
            }
            "hub-servers" => {
                p.set_sub("servers".into());
                p.set_choices(model(
                    self.c
                        .hosts
                        .iter()
                        .map(|h| {
                            let mut i = self.host_item(h);
                            i.meta = "hub-target".into();
                            i.chosen = self.hub.team.is_none() && self.hub.server == h.id;
                            i
                        })
                        .chain(
                            self.hub.remote["hosts"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter(|h| {
                                    p.get_page() == "AI"
                                        && h["rights"]
                                            .as_array()
                                            .is_some_and(|a| a.iter().any(|k| k == "ai"))
                                })
                                .map(|h| {
                                    let mut item = choice(
                                        "hub-team-target",
                                        h["id"].as_str().unwrap_or(""),
                                        h["name"].as_str().unwrap_or(""),
                                        "Vault",
                                    );
                                    item.chosen =
                                        self.hub.team.as_deref() == Some(item.id.as_str());
                                    item
                                }),
                        )
                        .collect(),
                ));
            }
            "hub-target" => {
                if p.get_page() == "AI"
                    && self.hub.server == id
                    && self.hub.team.is_none()
                    && self.hub.requested_mode.is_none()
                {
                    return self.hub_action(ui, "hub-back", "");
                }
                let mode = self.hub.requested_mode.take();
                self.hub.stop_logs(&p);
                self.hub.revoke(&p);
                self.set_target(ui, id);
                p.set_sub("".into());
                if p.get_page() == "Logs" && self.db.is_some() {
                    self.logs_action(ui, "hub-discover", "")?;
                } else if let Some(mode) = mode {
                    self.chat_action(ui, "hub-mode", &mode)?;
                }
            }
            _ if p.get_page() == "AI" => self.chat_action(ui, op, id)?,
            _ if p.get_page() == "Logs" => self.logs_action(ui, op, id)?,
            _ if p.get_page() == "Vault" && op.starts_with("hub-on-") => {
                self.setup_action(ui, op, id)?
            }
            _ if p.get_page() == "Vault" => self.vault_action(ui, op, id)?,
            _ => (),
        }
        Ok(())
    }
    pub(super) fn hub_tick(&mut self, ui: &App) {
        let p = ui.global::<Platform>();
        if self.hub.opening.is_some()
            && let Err(e) = self.check_agent_session(ui)
        {
            self.error(ui, e);
        }
        if self.hub.channels.is_empty() && !p.get_live() && self.hub.saved.vaults.is_empty() {
            return;
        }
        if p.get_live()
            && self.hub.log_task.is_none()
            && now() >= self.hub.log_due
            && let Err(e) = self.logs_action(ui, "hub-read", "")
        {
            p.set_live(false);
            self.error(ui, e)
        }
        self.vault_tick(ui);
        self.tick_rooms(ui);
    }
    pub(super) fn hub_update(&mut self, ui: &App, e: Update) -> Result<()> {
        let p = ui.global::<Platform>();
        match e {
            Update::Text(n, s) if n == self.hub.generation => {
                let i = self.hub.chat;
                if let Some(last) = self.hub.saved.chats[i].turns.last_mut() {
                    last.text.push_str(&s)
                }
                self.draw_chat(&p)
            }
            Update::Done(n, r) if n == self.hub.generation => self.chat_done(ui, r)?,
            Update::Tool(n, r) if n == self.hub.generation => self.tool_done(ui, r)?,
            Update::Models(n, result)
                if n == self.hub.model_id
                    && matches!(p.get_sub().as_str(), "models" | "presets") =>
            {
                self.hub.model_task = None;
                p.set_loading_models(false);
                if let Ok(ids) = result {
                    self.hub.models = ids;
                    self.filter_models(&p);
                } else {
                    p.set_model_error(true);
                }
            }
            Update::Log(n, discover, r) if n == self.hub.log_id => {
                self.logs_done(ui, discover, r)?
            }
            Update::Vault(device, r) => self.vault_done(ui, &device, r)?,
            Update::Owner(url, r) => self.owner_done(ui, &url, r)?,
            Update::Setup(result) => self.setup_event(ui, result)?,
            Update::Socket(tab, f) => self.room_event(ui, &tab, f)?,
            Update::Refresh(device, logs) if self.hub.subscribed(&device) => {
                if logs
                    && device == self.hub.saved.active_device
                    && self.hub.archive
                    && p.get_page() == "Logs"
                    && self.hub.log_task.is_none()
                {
                    self.logs_action(ui, "hub-archive", "")?
                }
                if !logs {
                    self.hub.schedule_vault(&device);
                }
            }
            Update::KeyFile(device, r) => {
                let ready = !self.hub.vault_busy(&device) && !self.hub.saved.paused;
                if let Some(value) = r?
                    && let Some(v) = self
                        .hub
                        .saved
                        .vaults
                        .get_mut(self.hub.vault)
                        .filter(|v| v.device == device)
                {
                    ensure!(ready && v.files.len() < 64, "Vault busy or full");
                    v.files.insert(format!("key/{}", uid()), value);
                    self.persist_hub()?;
                    self.refresh_selected_vault(ui)?;
                }
            }
            Update::Disconnected(key) => {
                if let Some(id) = self.hub.room_tab(&key) {
                    self.leave_room(ui, &id);
                    self.notify(ui, self.tr("Общий сеанс завершён", "Shared session ended"))
                }
            }
            Update::Export(ok) => p.set_status(
                if ok {
                    self.tr("Журнал сохранён", "Log saved")
                } else {
                    self.tr("Файл не сохранён", "File not saved")
                }
                .into(),
            ),
            _ => (),
        }
        Ok(())
    }
}
