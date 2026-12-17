#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use anyhow::{Context, Result, bail, ensure};
use slint::{Color, ComponentHandle, Image, Model, ModelRc, Timer, TimerMode, VecModel};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tero_core::{Catalog, Host};
use tero_monitor::Sample;
use tero_ssh::Session;
use tero_storage::Store;
use tero_terminal::Screen;
use tokio::sync::mpsc::{self, Sender};
use uuid::Uuid;
slint::include_modules!();
mod agent_requests;
mod agents;
mod assistant;
mod batch;
mod brands;
mod design;
mod desktop;
mod files;
mod folders;
mod forms;
mod glass;
mod graphics;
mod latency;
mod layouts;
#[cfg(test)]
mod mcp_tests;
mod panes;
mod picker;
mod platform;
mod plugins;
mod preferences;
mod profile;
mod prompt;
#[cfg(test)]
mod session_tests;
mod sessions;
mod tiling;
mod views;
mod vnc;
mod wallpaper;
mod workspace;
fn model<T: 'static + Clone>(items: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(items)).into()
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn uid() -> String {
    Uuid::new_v4().simple().to_string()
}
fn icon(name: &str) -> Image {
    macro_rules! images{($($i:literal),*)=>{match name{$($i=>include_bytes!(concat!("../../../assets/icons/",$i,".svg")).as_slice(),)*_=>include_bytes!("../../../assets/icons/server.svg").as_slice()}}}
    Image::load_from_svg_data(images!(
        "grid",
        "star",
        "clock",
        "folder",
        "terminal",
        "pulse",
        "edit",
        "network",
        "settings",
        "key",
        "command",
        "ai",
        "logs",
        "vault",
        "upload",
        "download",
        "plus",
        "close",
        "arrow",
        "eye",
        "split",
        "copy",
        "reload",
        "branch",
        "file-document",
        "display",
        "lua"
    ))
    .unwrap_or_default()
}
enum Event {
    Platform(Box<platform::Update>),
    Progress(String, tero_ssh::Progress),
    ChangedKey(String, tero_ssh::ChangedKey),
    Ready(String, Arc<Session>),
    Data(String, Vec<u8>),
    End(String, String),
    Trust(String, String, String, String),
    Result(String, String, Result<String>),
    Metrics(String, Result<(Sample, u64)>),
    Files(files::Update),
    Agent(tero_mcp::Request),
    AgentDone(u128, bool),
    Notice(String),
    Wallpaper(Result<Option<wallpaper::Pixels>>),
    Graphic(String, bool),
    Picture(String, vnc::Frame, tokio::sync::oneshot::Sender<()>),
}
enum Input {
    Data(Vec<u8>),
    Size(u32, u32),
}
struct PendingKey {
    endpoint: String,
    fingerprint: String,
    reply: tokio::sync::oneshot::Sender<bool>,
}
struct Tab {
    graphic: Option<graphics::Surface>,
    phase: Phase,
    pending_key: Option<PendingKey>,
    changed_key: Option<tero_ssh::ChangedKey>,
    id: String,
    host: String,
    screen: Screen,
    bash: Option<tero_core::Prompt>,
    link: Option<Arc<Session>>,
    tx: Sender<Input>,
    status: String,
    dirty: bool,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Tab {
    fn drop(&mut self) {
        self.task.abort()
    }
}
#[derive(Default)]
struct Dialog {
    shortcut: Option<plugins::PendingShortcut>,
    kind: String,
    id: String,
    values: Vec<String>,
    actions: Vec<(String, String)>,
}
#[derive(Default)]
struct Health {
    sample: Option<Sample>,
    ping: Option<u64>,
    last: u64,
    busy: bool,
    failed: bool,
    history: Vec<u32>,
}
struct State {
    hub: platform::Hub,
    extensions: plugins::Registry,
    wallpaper: wallpaper::Loader,
    style: profile::Style,
    tiling: tiling::Tiling,
    prompt_draft: tero_core::Prompt,
    pending_sftp: String,
    graphics: graphics::Manager,
    sorted: bool,
    only_live: bool,
    db: Option<Store>,
    c: Catalog,
    nav: String,
    selected: Vec<String>,
    over: String,
    icons: HashMap<String, Image>,
    dialog: Dialog,
    pending: Vec<Host>,
    tabs: Vec<Tab>,
    health: HashMap<String, Health>,
    tx: Sender<Event>,
    toast: Instant,
    changes: bool,
    files: files::Browser,
    mcp: agents::Runtime,
    listeners: HashMap<String, tokio::task::JoinHandle<()>>,
    waiting: HashSet<String>,
    last: u64,
    plans: HashMap<String, String>,
}
impl State {
    fn new(db: Option<Store>, mut c: Catalog, tx: Sender<Event>) -> Self {
        let extensions = plugins::registry(&c);
        let mut seen = HashSet::new();
        c.plugin_layers
            .retain(|id| extensions.contains_key(id) && seen.insert(id.clone()));
        let icons = [
            "server", "clock", "star", "terminal", "folder", "branch", "grid", "split", "network",
            "settings", "lua", "command", "pulse", "display", "ai", "logs", "vault",
        ]
        .map(|s| (s.into(), icon(s)))
        .into();
        Self {
            hub: platform::Hub::load(&c),
            extensions,
            wallpaper: Default::default(),
            tiling: Default::default(),
            prompt_draft: Default::default(),
            style: Default::default(),
            pending_sftp: String::new(),
            graphics: Default::default(),
            sorted: false,
            only_live: false,
            db,
            c,
            nav: "all".into(),
            selected: vec![],
            over: String::new(),
            icons,
            dialog: Dialog::default(),
            pending: vec![],
            tabs: vec![],
            health: HashMap::new(),
            tx,
            toast: Instant::now(),
            changes: false,
            files: Default::default(),
            mcp: Default::default(),
            listeners: Default::default(),
            waiting: Default::default(),
            last: 0,
            plans: Default::default(),
        }
    }
    fn tr<'a>(&self, ru: &'a str, en: &'a str) -> &'a str {
        if self.c.prefs.ru { ru } else { en }
    }
    fn notify(&mut self, ui: &App, t: &str) {
        self.toast = Instant::now();
        ui.set_toast(t.into())
    }
    fn error(&mut self, ui: &App, e: anyhow::Error) {
        let msg = if self.c.prefs.mask {
            self.tr(
                "Операция не выполнена. Подробности скрыты.",
                "Operation failed. Details hidden.",
            )
            .into()
        } else {
            format!("{e:#}")
        };
        if ui.get_lua_active() && !ui.get_mcp_active() && ui.get_dialog().is_empty() {
            ui.global::<LuaUi>().set_error(msg.into());
        } else if ui.get_dialog().is_empty() {
            self.notify(ui, &msg)
        } else {
            ui.set_problem(msg.into())
        }
    }
    fn save(&mut self, ui: &App) -> Result<()> {
        if let Some(db) = &self.db {
            db.save(&self.c)?
        }
        self.render(ui);
        Ok(())
    }
    fn visible(&self, h: &Host) -> bool {
        match self.nav.as_str() {
            "all" => true,
            "fav" => h.favorite,
            "recent" => h.recent > 0,
            g => g.strip_prefix("g:").is_some_and(|g| h.in_group(g)),
        }
    }
    fn render(&mut self, ui: &App) {
        self.apply_plugins(ui);
        let p = &self.c.prefs;
        ui.global::<Theme>().set_ru(p.ru);
        ui.set_masked(p.mask);
        self.preference_items(ui);
        self.render_mcp(ui);
        self.style.apply(ui, p);
        ui.set_sorted(self.sorted);
        ui.set_only_live(self.only_live);
        for h in &self.c.hosts {
            let logo = brands::os(&h.os).0;
            self.icons
                .entry(logo.into())
                .or_insert_with(|| brands::load(logo));
            let (_, code, bytes) = brands::country(&h.country, p.ru);
            if !code.is_empty() {
                self.icons
                    .entry(format!("flag:{code}"))
                    .or_insert_with(|| Image::load_from_svg_data(bytes).unwrap_or_default());
            }
        }
        let mut nav = Vec::new();
        for (id, name, pic, n) in [
            (
                "all",
                self.tr("Все серверы", "All servers"),
                "grid",
                self.c.hosts.len(),
            ),
            (
                "fav",
                self.tr("Избранное", "Favorites"),
                "star",
                self.c.hosts.iter().filter(|h| h.favorite).count(),
            ),
            (
                "recent",
                self.tr("Недавние", "Recent"),
                "clock",
                self.c.hosts.iter().filter(|h| h.recent > 0).count(),
            ),
        ] {
            nav.push(Item {
                id: id.into(),
                title: name.into(),
                pic: self.icons[pic].clone(),
                meta: n.to_string().into(),
                ..Default::default()
            });
        }
        for g in &self.c.groups {
            let (pic, tint) = self.folder_mark(g);
            nav.push(Item {
                id: format!("g:{g}").into(),
                title: g.into(),
                pic,
                tint,
                meta: self
                    .c
                    .hosts
                    .iter()
                    .filter(|h| h.in_group(g))
                    .count()
                    .to_string()
                    .into(),
                ..Default::default()
            })
        }
        if nav.len() == 3 {
            nav.push(Default::default())
        }
        ui.set_caption(
            nav.iter()
                .find(|i| i.id.as_str() == self.nav)
                .unwrap_or(&nav[0])
                .title
                .clone(),
        );
        ui.set_nav(model(nav));
        ui.set_category(self.nav.as_str().into());
        let q = ui.get_query();
        let mut items = Vec::new();
        let mut hosts = self
            .c
            .hosts
            .iter()
            .filter(|h| {
                self.visible(h)
                    && (!self.only_live
                        || self.tabs.iter().any(|t| t.host == h.id && t.link.is_some()))
                    && (h.matches(&q)
                        || brands::country(&h.country, p.ru)
                            .0
                            .to_lowercase()
                            .contains(&q.to_lowercase())
                        || brands::os(&h.os)
                            .1
                            .to_lowercase()
                            .contains(&q.to_lowercase()))
            })
            .collect::<Vec<_>>();
        if self.nav == "recent" {
            hosts.sort_by_key(|h| std::cmp::Reverse(h.recent))
        }
        if self.sorted {
            hosts.sort_by_cached_key(|h| h.name.to_lowercase());
        }
        ui.set_flat(self.c.flat_catalog);
        ui.set_folders(self.organize(&mut hosts, q.is_empty() && !self.only_live));
        for h in hosts {
            items.push(self.host_item(h))
        }
        ui.set_count(items.len() as i32);
        self.selected.retain(|id| items.iter().any(|h| h.id == *id));
        if self.selected.is_empty()
            && let Some(h) = items.first_mut()
        {
            h.chosen = true;
            self.selected.push(h.id.to_string());
        }
        ui.set_overview(
            items
                .iter()
                .find(|h| Some(h.id.as_str()) == self.selected.last().map(String::as_str))
                .cloned()
                .unwrap_or_default(),
        );
        ui.set_chosen(self.selected.last().cloned().unwrap_or_default().into());
        ui.set_host_index(
            items
                .iter()
                .position(|h| h.id == ui.get_chosen())
                .unwrap_or_default() as i32,
        );
        ui.set_hosts(model(items));
        self.render_tabs(ui);
        if ui.get_lua_active() {
            self.lua_context(ui);
        }
    }

    fn render_tabs(&self, ui: &App) {
        ui.set_session_count(self.tabs.len() as i32);
        let mut tabs = self
            .tabs
            .iter()
            .map(|t| {
                let mut item = self
                    .c
                    .host(&t.host)
                    .map(|h| self.host_item(h))
                    .unwrap_or_default();
                item.id = t.id.as_str().into();
                if t.host.starts_with("gateway/") {
                    item.title = t.host.trim_start_matches("gateway/").into();
                    item.pic = self.icons["terminal"].clone();
                }
                if let Some(g) = &t.graphic {
                    item.title = format!("{} · {}", g.protocol(), item.title).into();
                } else if t.bash.is_some() {
                    item.title = format!("{} · Bash", item.title).into();
                }
                item.state = t.phase.code;
                item
            })
            .collect::<Vec<_>>();
        if let Some(t) = tabs.iter().find(|t| t.id == self.files.tab) {
            let mut file = t.clone();
            file.id = "sftp".into();
            file.title = format!("SFTP · {}", t.title).into();
            tabs.push(file)
        }
        let mut tool = |id: &str, title: &str, glyph: &str| {
            tabs.push(Item {
                id: id.into(),
                title: title.into(),
                pic: self.icons[glyph].clone(),
                ..Default::default()
            });
        };
        if !ui.get_page().is_empty() {
            tool("resume-prefs", self.tr("Настройки", "Settings"), "settings");
        }
        if ui.global::<LuaUi>().get_resume() {
            tool("lua", "Lua", "lua");
        }
        if ui.get_mcp_open() {
            tool("agents", "MCP", "network");
        }
        let platform = ui.global::<Platform>();
        if platform.get_ai_tab() {
            tool("hub-ai", "Tero AI", "ai");
        }
        if platform.get_logs_tab() {
            tool("hub-logs", self.tr("Журналы", "Logs"), "logs");
        }
        if platform.get_vault_tab() {
            tool("hub-vault", "Vault", "vault");
        }
        // Keep the visual order across status updates. New tabs follow the existing ones.
        let order: HashMap<_, _> = ui
            .get_tabs()
            .iter()
            .enumerate()
            .map(|(i, t)| (t.id, i))
            .collect();
        tabs.sort_by_key(|t| order.get(&t.id).copied().unwrap_or(usize::MAX));
        ui.set_tabs(model(tabs));
    }

    fn reorder_tab(&mut self, ui: &App, id: &str, offset: i32) {
        let mut tabs: Vec<_> = ui.get_tabs().iter().collect();
        let Some(index) = tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let target = (index as i32)
            .saturating_add(offset)
            .clamp(0, tabs.len() as i32 - 1) as usize;
        if target != index {
            let item = tabs.remove(index);
            tabs.insert(target, item);
            // Saved workspaces and the next session after close follow the strip.
            let order: HashMap<_, _> = tabs
                .iter()
                .enumerate()
                .map(|(i, t)| (t.id.as_str(), i))
                .collect();
            self.tabs
                .sort_by_key(|tab| order.get(tab.id.as_str()).copied().unwrap_or(usize::MAX));
            ui.set_tabs(model(tabs));
        }
    }
    fn act(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        ui.global::<Theme>().set_tooltip("".into());
        ui.global::<Bus>().set_quick_pane("".into());
        if op.starts_with("hub") {
            return self.hub_action(ui, op, id);
        }
        if !ui.global::<Platform>().get_page().is_empty()
            && matches!(
                op,
                "home"
                    | "new"
                    | "edit"
                    | "nav"
                    | "keys"
                    | "quick"
                    | "graphics"
                    | "desk"
                    | "sftp-hosts"
                    | "style"
                    | "tab"
                    | "connect"
                    | "settings"
                    | "vault-setup"
                    | "agents"
                    | "lua"
                    | "files"
                    | "resume-prefs"
                    | "jump"
            )
        {
            self.hub_action(ui, "hub-hide", "")?;
        }
        let was_browser = ui.get_browser();
        if matches!(op, "tab" | "jump") && id == "sftp" {
            self.dismiss(ui);
            let tab = self.files.tab.clone();
            return self.file_action(ui, "files", &tab);
        }
        if op == "close" && id == "sftp" {
            return self.close_files(ui);
        }
        if ui.get_browser()
            && matches!(
                op,
                "home"
                    | "tab"
                    | "connect"
                    | "jump"
                    | "settings"
                    | "appearance"
                    | "commands"
                    | "split-x"
                    | "split-y"
                    | "resume-prefs"
            )
        {
            ui.set_browser(false);
        }
        match op {
            _ if op == "desk" || op.starts_with("desk-") => self.layout_action(ui, op, id)?,
            _ if op == "graphics" || op.starts_with("gfx-") => self.graphics_action(ui, op, id)?,
            _ if op == "lua" || op.starts_with("lua-") => self.lua_action(ui, op)?,
            "style-edit" | "style-copy" | "zoom" | "density" | "style-load" | "style-dir"
            | "style-theme" | "style-cursor" | "style-reload" | "style-reset" => {
                self.styling(ui, op, id)?
            }
            "folder-toggle" => {
                self.c.flat_catalog = !self.c.flat_catalog;
                if let Err(e) = self.save(ui) {
                    self.c.flat_catalog = !self.c.flat_catalog;
                    return Err(e);
                }
            }
            "members-filter" => self.filter_members(ui, id),
            "sort" => {
                self.sorted = !self.sorted;
                self.render(ui)
            }
            "only-live" => {
                self.only_live = !self.only_live;
                self.render(ui)
            }
            "palette" | "sftp-hosts" | "palette-filter" | "sftp-pick" | "style" | "quick"
            | "prompt" | "next-host" | "prev-host" => self.workspace(ui, op, id)?,
            "window" => desktop::chrome(ui, id),
            "agents" => self.open_mcp(ui),
            "owner-create" | "owner-copy" | "owner-open" | "owner-changed" => {
                self.owner_action(ui, op)?
            }
            "vault-setup" => {
                self.preferences(ui, op)?;
                self.owner_settings(ui)?;
            }
            "settings" | "monitor" | "appearance" | "keys" | "data" | "commands" | "events"
            | "save-prefs" | "reset-prefs" | "geo-file" | "resume-prefs" | "close-prefs" => {
                self.preferences(ui, op)?
            }
            "cycle" => {
                let mut ids = vec![String::new()];
                ids.extend(ui.get_tabs().iter().map(|t| t.id.to_string()));
                let current = ui.get_active_tab().to_string();
                let index = ids.iter().position(|v| v == &current).unwrap_or_default();
                let next = if id == "prev" {
                    (index + ids.len() - 1) % ids.len()
                } else {
                    (index + 1) % ids.len()
                };
                if !ui.global::<Platform>().get_page().is_empty() {
                    self.hub_action(ui, "hub-hide", "")?;
                }
                match ids[next].as_str() {
                    op @ ("hub-ai" | "hub-logs" | "hub-vault") => self.hub_action(ui, op, "")?,
                    "agents" => self.open_mcp(ui),
                    "lua" => self.lua_action(ui, "lua")?,
                    "resume-prefs" => self.preferences(ui, "resume-prefs")?,
                    "sftp" => self.act(ui, "tab", "sftp")?,
                    "" => self.act(ui, "home", "")?,
                    key => self.show_tab(ui, key, false),
                }
            }
            "approve-key" => self.approve_key(ui, id)?,
            "accept-changed-key" => self.accept_changed_key(ui, id)?,
            "edit-session" => {
                let host = self.tab(id)?.host.clone();
                self.form(ui, "edit", &host)?;
            }
            "retry" => {
                let t = self.tab(id)?;
                let host = t.host.clone();
                if let Some(g) = &t.graphic {
                    let action = g.action();
                    self.focus_tile(ui, id);
                    return self.graphics_action(ui, action, &host);
                }
                self.focus_tile(ui, id);
                self.connect(ui, &host, false)?
            }
            "layout" | "search" => {
                if op == "search" {
                    self.selected.clear()
                }
                self.render(ui)
            }
            "nav" | "home" => {
                self.tiling.maximized = false;
                ui.set_browser(false);
                ui.set_mcp_active(false);
                ui.set_prefs_active(false);
                ui.set_lua_active(false);
                ui.set_tab("".into());
                ui.set_focused("".into());
                if op == "nav" {
                    self.only_live = false;
                    self.nav = id.into();
                    self.selected.clear();
                    ui.set_query("".into());
                }
                self.render(ui);
                ui.invoke_take_focus()
            }
            "over" => self.over = id.into(),
            "drop" => {
                if let Some(g) = self.over.strip_prefix("g:") {
                    for h in &mut self.c.hosts {
                        if h.id == id || self.selected.contains(&h.id) {
                            h.set_group(g, true)
                        }
                    }
                    self.selected.clear();
                    self.save(ui)?
                }
            }
            "select" => {
                if !ctrl() {
                    self.selected.clear()
                }
                if self.selected.iter().any(|s| s == id) {
                    self.selected.retain(|s| s != id)
                } else {
                    self.selected.push(id.into())
                }
                let rows = ui.get_hosts();
                let mut selected = Item::default();
                for (i, mut h) in rows.iter().enumerate() {
                    if Some(h.id.as_str()) == self.selected.last().map(String::as_str) {
                        selected = h.clone();
                        ui.set_host_index(i as i32);
                    }
                    let chosen = self.selected.iter().any(|key| key == h.id.as_str());
                    if h.chosen != chosen {
                        h.chosen = chosen;
                        rows.set_row_data(i, h)
                    }
                }
                ui.set_overview(selected);
                ui.set_chosen(self.selected.last().cloned().unwrap_or_default().into());
                ui.invoke_take_focus()
            }
            "first" => {
                let first = ui.get_hosts().row_data(0);
                if let Some(item) = first {
                    self.connect(ui, &item.id, false)?
                }
            }
            "fav" | "watch" => {
                for h in &mut self.c.hosts {
                    if h.id == id
                        || (self.selected.iter().any(|key| key == id)
                            && self.selected.contains(&h.id))
                    {
                        if op == "fav" {
                            h.favorite = !h.favorite
                        } else {
                            h.watch = !h.watch
                        }
                    }
                }
                self.dismiss(ui);
                self.save(ui)?
            }
            "mask" => {
                self.c.prefs.mask = !self.c.prefs.mask;
                ui.global::<Draft>().set_mask(self.c.prefs.mask);
                self.changes = true;
                self.save(ui)?
            }
            "cancel" if !ui.get_picker().is_empty() => self.pick(ui, "pick-close", "")?,
            _ if op == "pick" || op.starts_with("pick-") => self.pick(ui, op, id)?,
            "cancel" if self.dialog.kind.is_empty() && ui.get_mcp_active() => {
                self.agent_action(ui, "agent-close", "")?
            }
            "cancel" if self.dialog.kind.is_empty() && ui.get_lua_active() => {
                self.lua_action(ui, "lua-close")?
            }
            "cancel" if self.dialog.kind.is_empty() && ui.get_prefs_active() => {
                self.preferences(ui, "close-prefs")?
            }
            "cancel" if self.dialog.kind == "fs-archive" => {
                self.file_action(ui, "fs-cancel", "")?
            }
            "cancel" => {
                if self.dialog.kind.is_empty() {
                    self.selected.clear();
                    self.render(ui)
                } else {
                    self.dismiss(ui)
                }
            }
            "jump"
                if matches!(
                    id,
                    "resume-prefs" | "lua" | "agents" | "hub-ai" | "hub-logs" | "hub-vault"
                ) =>
            {
                self.dismiss(ui);
                self.act(ui, id, "")?;
            }
            "jump" => {
                self.tab(id)?;
                self.dismiss(ui);
                self.show_tab(ui, id, false)
            }
            "tab" => self.activate_tab(ui, id, !was_browser && ctrl())?,
            "connect" => self.connect(ui, id, false)?,
            "split-x" | "split-y" | "split-default" => self.tile_action(ui, op, id)?,
            _ if op.starts_with("tile-") => self.tile_action(ui, op, id)?,
            _ if op.starts_with("prompt-") => self.prompt_action(ui, op, id)?,
            "close" => {
                let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
                    return Ok(());
                };
                if self.files.tab == id {
                    self.close_files(ui)?;
                }
                if self
                    .graphics
                    .pending
                    .as_ref()
                    .is_some_and(|(key, _)| key == id)
                {
                    self.graphics.pending = None;
                }
                if self.pending_sftp == id {
                    self.pending_sftp.clear();
                }
                let focused = ui.get_focused();
                let together = self.tiling.together(&focused, id);
                let related = self.tiling.siblings(id);
                self.tiling.detach(id);
                self.tabs.remove(pos);
                if together {
                    let lua = ui.get_lua_active();
                    let prefs = ui.get_prefs_active();
                    let mcp = ui.get_mcp_active();
                    let browser = ui.get_browser();
                    let next = if focused != id {
                        focused.to_string()
                    } else {
                        related
                            .into_iter()
                            .find(|k| k != id)
                            .or_else(|| {
                                self.tabs
                                    .get(pos.min(self.tabs.len().saturating_sub(1)))
                                    .map(|t| t.id.clone())
                            })
                            .unwrap_or_default()
                    };
                    self.tiling.maximized = false;
                    self.show_tab(ui, &next, false);
                    ui.set_browser(browser);
                    ui.set_lua_active(lua);
                    if lua {
                        ui.invoke_take_focus();
                    }
                    if mcp {
                        ui.set_mcp_active(true);
                        ui.invoke_take_focus();
                    }
                    if prefs {
                        ui.set_prefs_active(true);
                        ui.invoke_take_focus();
                    }
                }
                self.render(ui)
            }
            "focus" => {
                self.focus_tile(ui, id);
            }
            "terminal-menu" if self.c.prefs.quick_actions => {
                let t = self.tab(id)?;
                if ui.get_focused() == id && t.phase.code == 0 && t.graphic.is_none() {
                    ui.global::<Bus>().set_quick_copy(t.screen.has_selection());
                    ui.global::<Bus>().set_quick_pane(id.into());
                }
            }
            "select-all" => {
                let t = self.tab(id)?;
                t.screen.select_all();
                t.dirty = true;
                self.paint(ui);
            }
            "copy" | "copy-selection" => {
                let t = self.tab(id)?;
                let text = t.screen.selected();
                if !text.is_empty() {
                    arboard::Clipboard::new()?.set_text(text)?;
                }
                if op == "copy-selection" {
                    t.screen.clear_selection();
                    t.dirty = true;
                    self.paint(ui);
                }
            }
            "paste" | "terminal-menu" => {
                let text = arboard::Clipboard::new()?.get_text()?;
                ensure!(text.len() < 1_048_576, "Clipboard too large");
                let t = self.tab(id)?;
                t.tx.try_send(Input::Data(t.screen.paste(&text).into_bytes()))
                    .map_err(|_| anyhow::anyhow!("Session busy"))?
            }
            "session-info" => {
                let h = self.tab(id)?.host.clone();
                self.form(ui, "overview", &h)?
            }
            "field" => {
                let i: usize = id.parse()?;
                let (a, b) = self.dialog.actions.get(i).context("Field")?.clone();
                if a == "toggle" {
                    let v = &mut self.dialog.values[i];
                    *v = if v == "1" { "0" } else { "1" }.into();
                    let m = ui.get_fields();
                    let mut f = m.row_data(i).unwrap();
                    f.value = v.as_str().into();
                    m.set_row_data(i, f);
                    if matches!(self.dialog.kind.as_str(), "members" | "group") {
                        let rows = ui.get_results();
                        if let Some((index, mut row)) =
                            rows.iter().enumerate().find(|(_, r)| r.id == id)
                        {
                            row.chosen = v == "1";
                            rows.set_row_data(index, row);
                        }
                        ui.set_members_count(
                            m.iter()
                                .filter(|f| f.kind == "toggle" && f.value == "1")
                                .count() as i32,
                        );
                    }
                } else if a == "submit" {
                    self.submit(ui)?
                } else {
                    self.act(ui, &a, &b)?
                }
            }
            "section" if matches!(self.dialog.kind.as_str(), "new" | "edit") => {
                let section: i32 = id.parse()?;
                ensure!((0..=2).contains(&section), "Section");
                let fields = ui.get_fields();
                // Restore edits when the section's text inputs are recreated.
                for (i, value) in self.dialog.values.iter().enumerate() {
                    if let Some(mut f) = fields.row_data(i)
                        && f.value.as_str() != value
                    {
                        f.value = value.as_str().into();
                        f.brand = picker::field_logo(&f);
                        fields.set_row_data(i, f);
                    }
                }
                ui.set_section(section);
            }
            "save-connect" if matches!(self.dialog.kind.as_str(), "new" | "edit") => {
                self.submit(ui)?;
                let saved = self.selected.last().cloned().context("Server")?;
                self.connect(ui, &saved, false)?;
            }
            "submit" if self.dialog.kind == "plugin-edit" => {
                let src = self.dialog.values[0].clone();
                let p = plugins::Plugin::parse(&src)?;
                ensure!(
                    if self.dialog.id.is_empty() {
                        !self.c.plugins.contains_key(&p.id)
                    } else {
                        self.dialog.id == p.id
                    },
                    "{}",
                    self.tr(
                        "Выберите свободный ID. При изменении сохраните исходный ID.",
                        "Use a unique ID. Keep the existing ID when editing."
                    )
                );
                self.set_plugin(ui, &p.id, Some(src))?;
                self.dismiss(ui);
                self.plugin_action(ui, "plugin-view", &p.id)?
            }
            "submit" if self.dialog.kind == "plugin-delete" => {
                let plugin = self.dialog.id.clone();
                self.set_plugin(ui, &plugin, None)?;
                self.dismiss(ui);
                self.plugin_action(ui, "plugins", "")?
            }
            _ if op == "plugins" || op.starts_with("plugin-") => self.plugin_action(ui, op, id)?,
            "submit" if self.dialog.kind.starts_with("desk-") => self.layout_submit(ui)?,
            "submit" if self.dialog.kind.starts_with("gfx-") => self.graphics_submit(ui)?,
            "submit" => self.submit(ui)?,
            _ if op.starts_with("fs-") || op == "files" => self.file_action(ui, op, id)?,
            _ if op.starts_with("agent-") => self.agent_action(ui, op, id)?,
            _ => self.form(ui, op, id)?,
        }
        Ok(())
    }
}
fn bind_tab_order(ui: &App, state: &Rc<RefCell<State>>) {
    let weak = ui.as_weak();
    let s = state.clone();
    ui.global::<Bus>()
        .on_tab_index(|tabs, id| tabs.iter().position(|t| t.id == id).unwrap_or_default() as i32);
    ui.global::<Bus>().on_reorder(move |id, offset| {
        if let Some(ui) = weak.upgrade()
            && let Ok(mut app) = s.try_borrow_mut()
        {
            app.reorder_tab(&ui, &id, offset);
        }
    });
}

fn ctrl() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetKeyState(key: i32) -> i16;
    }
    unsafe { GetKeyState(17) < 0 }
}
fn main() {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--check-profile") {
        let path = args.next().map(PathBuf::from);
        match path
            .as_deref()
            .context("Tero --check-profile FILE")
            .and_then(profile::check_file)
        {
            Ok(n) => println!("OK · {n} pane(s)"),
            Err(e) => {
                eprintln!("{e:#}");
                std::process::exit(2)
            }
        }
        return;
    }
    if let Err(e) = run() {
        if std::env::args_os().any(|arg| arg == "--snapshot") {
            eprintln!("{e:#}");
            std::process::exit(2);
        }
        rfd::MessageDialog::new()
            .set_title("Tero")
            .set_description(format!("{e:#}"))
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}
fn run() -> Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()?;
    let _guard = rt.enter();
    let args: Vec<_> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--snapshot")
        && let Some(view) = args.get(pos + 2)
        && view.starts_with("view-")
    {
        ensure!(
            views::NAMES.contains(&view.as_str()),
            "Unknown snapshot scene"
        );
    }
    let demo_mode = args.iter().any(|a| a == "--demo");
    let db = if demo_mode {
        None
    } else {
        let root = dirs::data_local_dir().context("LOCALAPPDATA")?.join("Tero");
        std::fs::create_dir_all(&root)?;
        Some(Store::open(&root.join("tero.db"))?)
    };
    let mut c = match &db {
        Some(db) => db.load()?.unwrap_or_else(|| {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetUserDefaultUILanguage() -> u16;
            }
            let mut c = Catalog::default();
            c.prefs.ru = unsafe { GetUserDefaultUILanguage() } & 1023 == 25;
            c
        }),
        None => Catalog::default(),
    };
    if args.iter().any(|a| a == "--reset-plugins") {
        c.plugin_layers.clear();
        c.plugin_shortcuts.clear();
        if let Some(db) = &db {
            db.save(&c)?;
        }
    }
    if args.iter().any(|a| a == "--en") {
        c.prefs.ru = false
    }
    if args.iter().any(|a| a == "--ru") {
        c.prefs.ru = true
    }
    let bench = demo_mode && args.iter().any(|a| a == "--bench-loopback");
    let snapshot = args.iter().position(|a| a == "--snapshot");
    let ntabs = if bench && snapshot.is_none() {
        std::env::var("TERO_TEST_TABS")?.parse::<usize>()?.min(5)
    } else {
        0
    };
    if bench {
        let port = std::env::var("TERO_TEST_PORTS")?
            .split(',')
            .next()
            .context("port")?
            .parse::<u16>()?;
        // The memory benchmark measures twenty profiles on the temporary SSH endpoint.
        c.hosts = (1..=20)
            .map(|n| Host {
                id: uid(),
                name: format!("localhost-{n}"),
                os: "Ubuntu".into(),
                addr: "127.0.0.1".into(),
                port,
                user: "test".into(),
                secret: "local-fixture".into(),
                ..Host::default()
            })
            .collect();
        if std::env::var_os("TERO_TEST_FIRST_LOGIN").is_none() {
            c.pins
                .insert(c.hosts[0].endpoint(), std::env::var("TERO_TEST_KEY")?);
        }
    }
    let ui = App::new()?;
    glass::bind(&ui);
    let (tx, mut rx) = mpsc::channel(256);
    let state = Rc::new(RefCell::new(State::new(db, c, tx.clone())));
    {
        let mut app = state.borrow_mut();
        match profile::Style::load(&app.c.prefs.profile, app.c.prefs.theme) {
            Ok(style) => app.style = style,
            Err(_) => {
                let msg = app.tr(
                    "Не удалось прочитать профиль Lua. Используются настройки Tero.",
                    "Could not load Lua profile. Using Tero settings.",
                );
                app.notify(&ui, msg)
            }
        }
        app.render(&ui);
    }
    let s = state.clone();
    let weak = ui.as_weak();
    ui.global::<Bus>().on_folder_row(folders::visible_row);
    ui.global::<Bus>().on_act(move |op, id| {
        if let (Some(ui), Ok(mut app)) = (weak.upgrade(), s.try_borrow_mut()) {
            if let Err(e) = app.act(&ui, &op, &id) {
                app.error(&ui, e)
            }
            if app.changes {
                app.paint(&ui);
            }
        }
    });
    let weak = ui.as_weak();
    let s_tiles = state.clone();
    ui.global::<Bus>().on_swap_panes(move |from, dx, dy| {
        if let Some(ui) = weak.upgrade()
            && let Ok(mut app) = s_tiles.try_borrow_mut()
        {
            app.swap_panes(&ui, &from, dx, dy);
        }
    });
    let weak = ui.as_weak();
    let s_tiles = state.clone();
    ui.global::<Bus>().on_divide(move |index, ratio| {
        if let Some(ui) = weak.upgrade()
            && let Ok(mut app) = s_tiles.try_borrow_mut()
        {
            app.tiling.drag(&ui.get_focused(), index, ratio);
            app.paint(&ui);
        }
    });
    let weak = ui.as_weak();
    let mut last_scroll = None::<Instant>;
    ui.global::<Bus>().on_wheel(move |delta| {
        if delta != 0.
            && last_scroll.is_none_or(|t| t.elapsed() >= Duration::from_millis(100))
            && let Some(ui) = weak.upgrade()
        {
            last_scroll = Some(Instant::now());
            ui.global::<Bus>().invoke_act(
                "cycle".into(),
                if delta > 0. { "prev" } else { "next" }.into(),
            );
        }
    });
    bind_tab_order(&ui, &state);
    // Slint can replace a delegate after selection. Track clicks across delegate lifetimes.
    let pending_click = RefCell::new(None::<(String, Instant, i32, i32)>);
    let weak = ui.as_weak();
    ui.global::<Bus>().on_select_card(move |id, x, y| {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetDoubleClickTime() -> u32;
        }
        let interval = Duration::from_millis(unsafe { GetDoubleClickTime() } as u64);
        if let Some(ui) = weak.upgrade() {
            let mut last = pending_click.borrow_mut();
            let double = last.as_ref().is_some_and(|(key, time, a, b)| {
                key == id.as_str()
                    && time.elapsed() <= interval
                    && (x - a).abs() <= 5
                    && (y - b).abs() <= 5
            }) && !ctrl()
                && ui.get_chosen() == id;
            *last = if double {
                None
            } else {
                Some((id.to_string(), Instant::now(), x, y))
            };
            ui.global::<Bus>()
                .invoke_act(if double { "connect" } else { "select" }.into(), id);
        }
    });
    let s = state.clone();
    ui.global::<Bus>().on_change(move |i, v| {
        if let Ok(mut app) = s.try_borrow_mut()
            && let Some(x) = app.dialog.values.get_mut(i as usize)
        {
            *x = v.to_string();
        }
    });
    let s = state.clone();
    ui.global::<Bus>().on_pointer(move |id, buttons, x, y| {
        if let Ok(t) = s.borrow_mut().tab(&id)
            && let Some(view) = &t.graphic
        {
            view.pointer(buttons, x, y);
        }
    });
    let s = state.clone();
    let weak = ui.as_weak();
    ui.global::<Bus>().on_input(move |id, m, key| {
        let Some(ui) = weak.upgrade() else { return };
        let mut app = s.borrow_mut();
        if let Err(e) = app.terminal_input(&ui, &id, m, &key) {
            app.error(&ui, e);
        }
    });
    let s = state.clone();
    let weak = ui.as_weak();
    ui.global::<Bus>().on_mouse(move |id, k, x, y| {
        if let Some(ui) = weak.upgrade() {
            s.borrow_mut().terminal_mouse(&ui, &id, k, x, y);
        }
    });
    if !demo_mode {
        state.borrow_mut().init_mcp(&ui)
    }
    let events_state = state.clone();
    let events_ui = ui.as_weak();
    // Tokio wakes Slint on arrival. Bound each burst so paint and input remain schedulable.
    let mut latency = (bench && ntabs == 1 && args.iter().any(|arg| arg == "--bench-latency"))
        .then(latency::Latency::default);
    let events = slint::spawn_local(async move {
        while let Some(first) = rx.recv().await {
            {
                let Some(ui) = events_ui.upgrade() else { break };
                let mut app = events_state.borrow_mut();
                let start = Instant::now();
                for e in std::iter::once(first)
                    .chain(std::iter::from_fn(|| rx.try_recv().ok()))
                    .take(48)
                {
                    if let Err(e) = app.handle(&ui, e) {
                        app.error(&ui, e)
                    }
                    if start.elapsed() >= Duration::from_millis(3) {
                        break;
                    }
                }
                app.paint(&ui);
                drop(app);
                if let Some(probe) = latency.as_mut() {
                    probe.observe(&ui);
                }
            }
            if !rx.is_empty() {
                let (ready, wait) = tokio::sync::oneshot::channel();
                slint::Timer::single_shot(Duration::from_millis(1), move || {
                    let _ = ready.send(());
                });
                let _ = wait.await;
            }
        }
    })?;
    let tray = if snapshot.is_none() {
        desktop::tray()
    } else {
        None
    };
    let mut hidden = false;
    let mut marked = false;
    let mut trust_visible = false;
    let args_trust = args.iter().any(|a| a == "--bench-trust");
    let timer = Timer::default();
    let weak = ui.as_weak();
    let s = state.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(80), move || {
        let Some(ui) = weak.upgrade() else { return };
        let mut app = s.borrow_mut();
        if tray.is_some() {
            desktop::update(&ui, &mut hidden)
        }
        if app.toast.elapsed() > Duration::from_secs(4) && !ui.get_toast().is_empty() {
            ui.set_toast("".into())
        }
        app.service_agents(&ui, hidden);
        app.tick(&ui);
        app.archive_question(&ui);
        if bench && args_trust && !trust_visible && matches!(ui.get_left_phase().code, 5 | 7) {
            trust_visible = true;
            let _ = std::fs::write(
                std::env::temp_dir().join(format!("tero-bench-{}.trust", std::process::id())),
                b"visible",
            );
        }
        if bench && !marked && app.tabs.iter().filter(|t| t.link.is_some()).count() == ntabs {
            marked = true;
            let _ = std::fs::write(
                std::env::temp_dir().join(format!("tero-bench-{}.ready", std::process::id())),
                b"ready",
            );
        }
    });
    if snapshot.is_some() {
        ui.window()
            .set_position(slint::PhysicalPosition::new(-30000, -30000));
    }
    ui.show()?;
    if bench {
        let hosts = state
            .borrow()
            .c
            .hosts
            .iter()
            .take(ntabs)
            .map(|h| h.id.clone())
            .collect::<Vec<_>>();
        for id in hosts {
            state.borrow_mut().connect(&ui, &id, false)?
        }
    }
    if snapshot.is_none()
        && args
            .iter()
            .any(|a| a == "--ai" || (demo_mode && a == "--bench-ai"))
    {
        state.borrow_mut().act(&ui, "hub-ai", "")?;
    }
    if snapshot.is_none() && args.iter().any(|a| a == "--vault") {
        state.borrow_mut().act(&ui, "hub-vault", "")?;
    }
    if snapshot.is_none()
        && let Some(i) = args.iter().position(|a| a == "--vault-setup")
    {
        state.borrow_mut().act(&ui, "vault-setup", "")?;
        if let Some(url) = args
            .get(i + 1)
            .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
        {
            ui.global::<Draft>().set_owner_url(url.as_str().into());
            state.borrow_mut().act(&ui, "owner-changed", "")?;
        }
    }
    if let Some(i) = snapshot {
        let path = args.get(i + 1).context("Snapshot path")?.clone();
        let weak = ui.as_weak();
        if demo_mode
            && let Ok(size) = std::env::var("TERO_PREVIEW_SIZE")
            && let Some((w, h)) = size.split_once('x')
        {
            ui.window()
                .set_size(slint::LogicalSize::new(w.parse()?, h.parse()?));
        }
        if let Some(op) = args.get(i + 2) {
            ensure!(demo_mode, "Snapshot actions require --demo");
            let id = state
                .borrow()
                .c
                .hosts
                .first()
                .map(|h| h.id.clone())
                .unwrap_or_default();
            match op.as_str() {
                key if key.starts_with("view-") && bench => views::preview(&state, &ui, op, &id)?,
                "desk" | "desk-new" | "gfx-rdp" | "gfx-vnc" | "gfx-x11" => {
                    state.borrow_mut().act(&ui, op, &id)?
                }
                "plugin-edit" => {
                    let mut app = state.borrow_mut();
                    app.act(&ui, "plugins", "")?;
                    app.act(&ui, "plugin-edit", "")?;
                }
                "plugins" | "lua" | "new" | "appearance" | "style" | "group" | "quick"
                | "settings" | "keys" | "monitor" | "agents" | "palette" | "data" | "events"
                | "commands" => state.borrow_mut().act(&ui, op, "")?,
                "lua-invalid" | "lua-preview" | "style-bottom" => {
                    let mut app = state.borrow_mut();
                    if op == "style-bottom" {
                        app.act(&ui, "style", "")?;
                        ui.global::<Studio>().set_show_end(true);
                    } else {
                        app.act(&ui, "lua", "")?;
                        if op == "lua-invalid" {
                            ui.global::<LuaUi>()
                                .set_source("return { workspace = { panes = 10 } }".into());
                            if let Err(e) = app.act(&ui, "lua-check", "") {
                                app.error(&ui, e)
                            }
                        }
                    }
                }
                "mcp-settings" | "mcp-add" => {
                    let mut app = state.borrow_mut();
                    app.open_mcp(&ui);
                    let action = if op == "mcp-settings" {
                        "agent-settings"
                    } else {
                        "agent-add"
                    };
                    app.agent_action(&ui, action, "")?;
                }
                _ if id.is_empty() => {
                    bail!("This snapshot requires --bench-loopback via tests/loopback.py")
                }
                "tabs" | "tab-key" | "tab-back" => {
                    let ids = state
                        .borrow()
                        .c
                        .hosts
                        .iter()
                        .take(4)
                        .map(|h| h.id.clone())
                        .collect::<Vec<_>>();
                    for id in ids {
                        state.borrow_mut().connect(&ui, &id, false)?
                    }
                    if op != "tabs" {
                        let weak = ui.as_weak();
                        let reverse = op == "tab-back";
                        Timer::single_shot(Duration::from_millis(220), move || {
                            use slint::platform::{Key, WindowEvent};
                            let ui = weak.unwrap();
                            let mut keys = vec![Key::Control];
                            if reverse {
                                keys.push(Key::Shift)
                            }
                            keys.push(Key::Tab);
                            for key in &keys {
                                ui.window().dispatch_event(WindowEvent::KeyPressed {
                                    text: (*key).into(),
                                });
                            }
                            for key in keys.into_iter().rev() {
                                ui.window()
                                    .dispatch_event(WindowEvent::KeyReleased { text: key.into() });
                            }
                        });
                    }
                }
                "mcp-live" | "mcp-view" | "mcp-confirm" => {
                    let mut app = state.borrow_mut();
                    app.open_mcp(&ui);
                    for (i, name) in ["Codex", "Claude"].iter().enumerate() {
                        let only_read = op != "mcp-confirm" || i != 0;
                        let mut v = vec![
                            name.to_string(),
                            u8::from(only_read).to_string(),
                            "0".into(),
                            "0".into(),
                            "0".into(),
                        ];
                        v.extend(
                            (0..app.c.hosts.len())
                                .map(|n| if i == n { "1".into() } else { "0".into() }),
                        );
                        app.agent_submit(&ui, "agent-add", "", &v)?;
                    }
                    if matches!(op.as_str(), "mcp-live" | "mcp-confirm") {
                        app.dismiss(&ui);
                        app.c.mcp.port = std::net::TcpListener::bind(("127.0.0.1", 0))?
                            .local_addr()?
                            .port();
                        app.agent_action(&ui, "agent-server", "")?;
                        for (key, grant) in &app.c.agents {
                            let key = key.clone();
                            let host = grant.hosts[0].clone();
                            tokio::spawn(async move {
                                tokio::time::sleep(Duration::from_millis(80)).await;
                                for op in ["servers.list", "events.list", "ssh.execute"] {
                                    let _ = tero_mcp::invoke(
                                        &key,
                                        op,
                                        if op == "ssh.execute" {
                                            serde_json::json!({"host":host,"command":"uptime"})
                                        } else {
                                            serde_json::json!({})
                                        },
                                    )
                                    .await;
                                }
                            });
                        }
                    }
                }
                "gfx-live-vnc" | "gfx-live-rdp" | "gfx-live-x11" | "gfx-tile" | "desk-live"
                | "desk-preview"
                    if bench =>
                {
                    let mut app = state.borrow_mut();
                    app.connect(&ui, &id, false)?;
                    if op == "desk-preview" || op == "desk-live" {
                        app.connect(&ui, &id, true)?;
                    }
                    views::graphics_preview(state.clone(), ui.as_weak(), op.clone(), id, 46);
                }
                "prompt" | "lua-live" | "split-preview" | "tiles-preview" | "profile-preview" => {
                    let mut app = state.borrow_mut();
                    app.connect(&ui, &id, false)?;
                    if op == "profile-preview" {
                        app.style = profile::Style::example()?;
                        app.c.prefs.profile = "tero.lua".into();
                        app.render(&ui);
                        app.changes = true;
                    } else if op == "tiles-preview" {
                        app.connect(&ui, &id, true)?;
                        app.tiling.stacked = true;
                        app.connect(&ui, &id, true)?;
                    } else if op == "split-preview" {
                        app.connect(&ui, &id, true)?;
                    } else {
                        let key = ui.get_focused().to_string();
                        let editor = if op == "lua-live" { "lua" } else { "prompt" };
                        let weak = ui.as_weak();
                        let s = state.clone();
                        Timer::single_shot(Duration::from_millis(1230), move || {
                            if let Some(ui) = weak.upgrade() {
                                let _ = s.borrow_mut().act(&ui, editor, &key);
                            }
                        });
                    }
                }
                "file-view" => {
                    let mut app = state.borrow_mut();
                    app.connect(&ui, &id, false)?;
                    app.file_preview(&ui);
                }
                "double-click" => {
                    for (n, ms) in [120, 175, 252, 297].into_iter().enumerate() {
                        let weak = ui.as_weak();
                        Timer::single_shot(Duration::from_millis(ms), move || {
                            use slint::platform::{PointerEventButton, WindowEvent};
                            let ui = weak.unwrap();
                            let position = slint::LogicalPosition::new(330., 194.);
                            let button = PointerEventButton::Left;
                            ui.window().dispatch_event(if n % 2 == 0 {
                                WindowEvent::PointerPressed { position, button }
                            } else {
                                WindowEvent::PointerReleased { position, button }
                            });
                        });
                    }
                }
                "connecting" | "wrong-password" => {
                    let mut app = state.borrow_mut();
                    app.connect(&ui, &id, false)?;
                    let tab = ui.get_tab();
                    if op == "connecting" {
                        app.handle(
                            &ui,
                            Event::Progress(tab.to_string(), tero_ssh::Progress::Verifying),
                        )?;
                    } else {
                        app.handle(&ui, Event::End(tab.to_string(), "Password rejected".into()))?;
                    }
                }
                "network" | "setup" => {
                    let mut app = state.borrow_mut();
                    app.form(&ui, "edit", &id)?;
                    app.act(&ui, "section", if op == "network" { "1" } else { "2" })?;
                }
                "os" | "country" => {
                    let mut app = state.borrow_mut();
                    app.form(&ui, "edit", &id)?;
                    app.pick(&ui, "pick", if op == "os" { "8" } else { "7" })?
                }
                "connect" | "menu" | "overview" | "services" | "edit" | "select" => {
                    state.borrow_mut().act(&ui, op, &id)?
                }
                _ => bail!("Unknown preview"),
            }
        }
        Timer::single_shot(
            Duration::from_millis(
                if args.get(i + 2).is_some_and(|op| op.starts_with("view-")) {
                    480
                } else if bench
                    && args
                        .get(i + 2)
                        .is_some_and(|op| op.starts_with("gfx-") || op.starts_with("desk-"))
                {
                    3200
                } else if bench {
                    1650
                } else {
                    700
                },
            ),
            move || {
                let ui = weak.unwrap();
                if let Ok(img) = ui.window().take_snapshot() {
                    let mut bytes =
                        format!("P6\n{} {}\n255\n", img.width(), img.height()).into_bytes();
                    for p in img.as_slice() {
                        bytes.extend([p.r, p.g, p.b])
                    }
                    let _ = std::fs::write(path, bytes);
                }
                let _ = slint::quit_event_loop();
            },
        );
    }
    slint::run_event_loop()?;
    events.abort();
    state.borrow_mut().cancel_agent_work(&ui, |_| true);
    state.borrow_mut().flush_audit(&ui);
    Ok(())
}
