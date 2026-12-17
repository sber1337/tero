use super::*;
use forms::button;
use mlua::{ChunkMode, LuaSerdeExt};
use serde::Deserialize;
use tero_core::Arrangement;
mod shortcuts;
pub(super) use shortcuts::PendingShortcut;
use shortcuts::Shortcut;

fn guide_source(id: &str, ru: bool) -> Option<(&'static str, &'static str)> {
    if !ru {
        return tero_mcp::document(id);
    }
    Some(match id {
        "mcp" => ("MCP.ru.md", include_str!("../../../docs/MCP.ru.md")),
        "lua" => (
            "LUA-AGENTS.ru.md",
            include_str!("../../../docs/LUA-AGENTS.ru.md"),
        ),
        "plugins" => ("PLUGINS.ru.md", include_str!("../../../docs/PLUGINS.ru.md")),
        "profiles" => ("PROFILES.ru.md", include_str!("../../../PROFILES.ru.md")),
        _ => return tero_mcp::document(id),
    })
}

// Only format the bundled guides for display. Copy and save always use the source.
pub(super) fn guide_blocks(name: &str, body: &str) -> Vec<GuideBlock> {
    let code = |text: &str| GuideBlock {
        code: true,
        content: text.into(),
        ..Default::default()
    };
    if name.ends_with(".lua") {
        return vec![code(body)];
    }
    let mut blocks = Vec::new();
    let mut snippet = None::<Vec<&str>>;
    for line in body.lines() {
        if line.starts_with("```") {
            if let Some(lines) = snippet.take() {
                blocks.push(code(&lines.join("\n")));
            } else {
                snippet = Some(Vec::new());
            }
        } else if let Some(lines) = &mut snippet {
            lines.push(line);
        } else if !line.trim().is_empty() {
            let text = line.trim_start_matches('#').trim_start();
            blocks.push(GuideBlock {
                content: text.replace("**", "").replace('`', "").into(),
                heading: line.starts_with('#'),
                ..Default::default()
            });
        }
    }
    if let Some(lines) = snippet {
        blocks.push(code(&lines.join("\n")));
    }
    blocks
}

pub(super) const MAX_PLUGINS: usize = 48;
pub(super) const MAX_SOURCE: usize = 32768;
pub(super) const EXAMPLE: &str = include_str!("../../../config/crimson.plugin.lua");
pub(super) const WINDOWS: &str = include_str!("../../../config/windows-keys.plugin.lua");

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub(super) struct Plugin {
    pub id: String,
    pub title: String,
    #[serde(default)]
    steps: Vec<Step>,
    #[serde(default)]
    actions: Vec<Action>,
    #[serde(default)]
    shortcuts: Vec<Shortcut>,
    ui: Option<design::Interface>,
    terminal: Option<design::Terminal>,
    wallpaper: Option<wallpaper::Wallpaper>,
}
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
struct Action {
    #[serde(default)]
    sidebar: bool,
    icon: Option<String>,
    title: String,
    steps: Vec<Step>,
}

#[derive(Deserialize, serde::Serialize, Debug, Clone, Copy)]
#[serde(rename_all = "kebab-case")]
enum Step {
    Copy,
    Paste,
    Find,
    ScrollTop,
    ScrollBottom,
    PageUp,
    PageDown,
    Grid,
    Columns,
    Rows,
    Master,
    Next,
    Rotate,
    Balance,
    Maximize,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    FocusLeft,
    FocusRight,
    FocusUp,
    FocusDown,
    SwapLeft,
    SwapRight,
    SwapUp,
    SwapDown,
    Servers,
    Settings,
    Appearance,
    Lua,
    Agents,
    Plugins,
    Palette,
    Style,
    Workspaces,
    Commands,
}
impl Step {
    fn page(self) -> Option<&'static str> {
        Some(match self {
            Self::Servers => "home",
            Self::Settings => "settings",
            Self::Appearance => "appearance",
            Self::Lua => "lua",
            Self::Agents => "agents",
            Self::Plugins => "plugins",
            Self::Palette => "palette",
            Self::Style => "style",
            Self::Workspaces => "desk",
            Self::Commands => "quick",
            _ => return None,
        })
    }
    fn name(self) -> String {
        serde_json::to_value(self)
            .unwrap_or_default()
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
}
fn sequence(table: &mlua::Table, key: &str, max: usize) -> mlua::Result<Option<mlua::Table>> {
    let Some(list) = table.raw_get::<Option<mlua::Table>>(key)? else {
        return Ok(None);
    };
    let n = list.raw_len();
    let err = || mlua::Error::runtime(format!("{key} · 1–{max}"));
    if !(1..=max).contains(&n) {
        return Err(err());
    }
    let mut count = 0;
    for pair in list.pairs::<mlua::Value, mlua::Value>() {
        let (index, _) = pair?;
        if !matches!(index,mlua::Value::Integer(i) if i>=1 && i<=n as i64) {
            return Err(err());
        }
        count += 1;
    }
    if count != n {
        return Err(err());
    }
    Ok(Some(list))
}
fn valid_title(title: &str) -> bool {
    !title.trim().is_empty()
        && title.chars().count() <= 56
        && title
            .chars()
            .all(|c| c.is_alphanumeric() || " ._-+·()/".contains(c))
}
fn validate_steps(steps: &[Step]) -> Result<()> {
    ensure!(
        steps.iter().all(|s| !s.terminal_only()),
        "Use terminal actions in shortcuts"
    );
    ensure!(
        steps.iter().rev().skip(1).all(|s| s.page().is_none()),
        "Navigation must be the last step"
    );
    Ok(())
}
impl Plugin {
    pub fn parse(source: &str) -> Result<Self> {
        ensure!(source.len() <= MAX_SOURCE, "32 KiB");
        let parse = || -> mlua::Result<Self> {
            let lua = profile::sandbox()?;
            let env = lua.create_table()?;
            env.set(
                "rgb",
                lua.create_function(|_, (r, g, b): (u8, u8, u8)| {
                    Ok(format!("#{r:02x}{g:02x}{b:02x}"))
                })?,
            )?;
            let table: mlua::Table = lua
                .load(source.trim_start_matches('\u{feff}'))
                .set_name("plugin")
                .set_mode(ChunkMode::Text)
                .set_environment(env)
                .eval()?;
            sequence(&table, "steps", 16)?;
            if let Some(keys) = sequence(&table, "shortcuts", 64)? {
                for key in keys.sequence_values::<mlua::Table>() {
                    sequence(&key?, "steps", 16)?;
                }
            }
            if let Some(actions) = sequence(&table, "actions", 12)? {
                for action in actions.sequence_values::<mlua::Table>() {
                    sequence(&action?, "steps", 16)?;
                }
            }
            if let Some(terminal) = table.raw_get::<Option<mlua::Table>>("terminal")? {
                sequence(&terminal, "ansi", 16)?;
            }
            lua.from_value(mlua::Value::Table(table))
        };
        let p = parse().map_err(|e| anyhow::anyhow!("{e}"))?;
        ensure!(
            (1..=32).contains(&p.id.len())
                && p.id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
            "id · a-z 0-9 -"
        );
        ensure!(valid_title(&p.title), "title · 1–56");
        ensure!(
            p.switchable() || !p.steps.is_empty(),
            "ui / terminal / wallpaper / actions / shortcuts / steps"
        );
        validate_steps(&p.steps)?;
        shortcuts::validate(&p.shortcuts)?;
        let mut names = HashSet::new();
        for action in &p.actions {
            ensure!(
                valid_title(&action.title) && names.insert(action.title.to_lowercase()),
                "actions.title"
            );
            ensure!(!action.steps.is_empty(), "actions.steps");
            validate_steps(&action.steps)?;
            ensure!(
                matches!(
                    action.icon.as_deref(),
                    None | Some(
                        "terminal"
                            | "folder"
                            | "branch"
                            | "grid"
                            | "split"
                            | "network"
                            | "settings"
                            | "lua"
                            | "command"
                            | "star"
                            | "pulse"
                            | "display"
                    )
                ),
                "actions.icon"
            );
            ensure!(
                !action.sidebar || action.steps[0].page().is_some(),
                "Sidebar actions must open a page"
            );
        }
        if let Some(v) = &p.ui {
            v.validate()?;
        }
        if let Some(v) = &p.terminal {
            v.validate()?;
        }
        if let Some(v) = &p.wallpaper {
            v.validate()?;
        }
        Ok(p)
    }
    fn switchable(&self) -> bool {
        self.ui.is_some()
            || self.terminal.is_some()
            || self.wallpaper.is_some()
            || !self.actions.is_empty()
            || !self.shortcuts.is_empty()
    }
    fn summary(&self, ru: bool) -> String {
        let mut parts = vec![];
        if !self.shortcuts.is_empty() {
            parts.push(format!(
                "{} {}",
                if ru {
                    "Сочетания"
                } else {
                    "Shortcuts"
                },
                self.shortcuts.len()
            ));
        }
        if self.ui.is_some() {
            parts.push(
                if ru {
                    "Интерфейс"
                } else {
                    "Interface"
                }
                .to_owned(),
            );
        }
        if self.terminal.is_some() {
            parts.push(if ru { "Терминал" } else { "Terminal" }.to_owned());
        }
        if self.wallpaper.is_some() {
            parts.push(if ru { "Обои" } else { "Wallpaper" }.to_owned());
        }
        if !self.actions.is_empty() {
            parts.push(format!(
                "{} {}",
                if ru { "Действия" } else { "Actions" },
                self.actions.len()
            ));
        }
        if !self.steps.is_empty() {
            parts.push(
                self.steps
                    .iter()
                    .map(|s| s.name())
                    .collect::<Vec<_>>()
                    .join(" → "),
            );
        }
        parts.join(" · ")
    }
    pub fn description(&self) -> String {
        format!("{} · {}\n{}", self.title, self.id, self.details(false))
    }
}

pub(super) type Registry = std::collections::BTreeMap<String, Plugin>;
pub(super) fn registry(c: &Catalog) -> Registry {
    c.plugins
        .iter()
        .take(MAX_PLUGINS)
        .filter_map(|(id, src)| {
            let plugin = Plugin::parse(src).ok()?;
            (plugin.id == *id).then(|| (id.clone(), plugin))
        })
        .collect()
}
impl State {
    pub(super) fn apply_plugins(&mut self, ui: &App) {
        let mut chrome = design::Interface::default();
        let mut terminal = design::Terminal::default();
        let mut wall = None;
        let mut title = None;
        let mut pins = Vec::new();
        for id in &self.c.plugin_layers {
            if let Some(plugin) = self.extensions.get(id) {
                for (index, a) in plugin.actions.iter().enumerate().filter(|(_, a)| a.sidebar) {
                    if pins.len() == 12 {
                        break;
                    }
                    pins.push(Item {
                        id: format!("{id}:{index}").into(),
                        title: a.title.as_str().into(),
                        subtitle: plugin.title.as_str().into(),
                        pic: self.icons[a.icon.as_deref().unwrap_or("branch")].clone(),
                        ..Default::default()
                    });
                }
                if let Some(v) = &plugin.ui {
                    chrome.merge(v)
                }
                if let Some(v) = &plugin.terminal {
                    title = Some(plugin.title.clone());
                    terminal.merge(v)
                }
                if let Some(v) = &plugin.wallpaper {
                    wall = Some(v)
                }
            }
        }
        if !pins.is_empty() || ui.get_plugin_pins().row_count() != 0 {
            ui.set_plugin_pins(model(pins));
        }
        chrome.apply(&ui.global::<Theme>(), self.c.prefs.motion);
        self.style.overlay = terminal;
        self.style.overlay_title = title;
        ui.global::<Mcp>()
            .set_enabled_count(self.c.plugin_layers.len() as i32);
        if let Some(v) = wall {
            v.apply(ui);
            if v.kind == "image"
                && let Err(e) = self.load_wallpaper(ui, false)
            {
                self.error(ui, e)
            }
        } else {
            ui.global::<Studio>().set_wall_opacity(0.);
            ui.global::<Studio>().set_wall_image(false);
        }
    }

    pub(super) fn set_plugin(&mut self, ui: &App, id: &str, source: Option<String>) -> Result<()> {
        let parsed = source.as_deref().map(Plugin::parse).transpose()?;
        if let Some(p) = &parsed {
            ensure!(p.id == id, "id");
            ensure!(
                self.c.plugins.contains_key(id) || self.c.plugins.len() < MAX_PLUGINS,
                "48 plugins"
            );
        }
        let old = self.c.plugins.remove(id);
        let shortcuts = self.c.plugin_shortcuts.remove(id);
        let layers = self.c.plugin_layers.clone();
        self.c.plugin_layers.retain(|v| v != id);
        if let Some(src) = source {
            self.c.plugins.insert(id.into(), src);
        }
        if let Some(db) = &self.db
            && let Err(e) = db.save(&self.c)
        {
            self.c.plugins.remove(id);
            if let Some(s) = old {
                self.c.plugins.insert(id.into(), s);
            }
            self.c.plugin_layers = layers;
            if let Some(saved) = shortcuts {
                self.c.plugin_shortcuts.insert(id.into(), saved);
            }
            return Err(e);
        }
        self.extensions.remove(id);
        if let Some(p) = parsed {
            self.extensions.insert(id.into(), p);
        }
        self.refresh_plugins(ui);
        Ok(())
    }
    fn refresh_plugins(&mut self, ui: &App) {
        self.changes = true;
        self.render(ui);
        self.plugin_list(ui);
    }
    fn switch_plugin(&mut self, ui: &App, id: &str) -> Result<()> {
        let old = self.c.plugin_layers.clone();
        let choices = self.c.plugin_shortcuts.clone();
        if id.is_empty() {
            self.c.plugin_layers.clear();
            self.c.plugin_shortcuts.clear();
        } else if old.iter().any(|v| v == id) {
            self.c.plugin_layers.retain(|v| v != id);
            self.c.plugin_shortcuts.remove(id);
        } else {
            ensure!(self.plugin(id)?.switchable(), "Plugin");
            self.c.plugin_layers.push(id.to_owned());
        }
        if let Some(db) = &self.db
            && let Err(e) = db.save(&self.c)
        {
            self.c.plugin_layers = old;
            self.c.plugin_shortcuts = choices;
            return Err(e);
        }
        self.dismiss(ui);
        self.refresh_plugins(ui);
        Ok(())
    }
    pub(super) fn plugin_list(&self, ui: &App) {
        let mut rows = self
            .extensions
            .values()
            .map(|p| {
                let layer = self.c.plugin_layers.iter().position(|v| v == &p.id);
                Item {
                    id: p.id.as_str().into(),
                    title: p.title.as_str().into(),
                    subtitle: p.summary(self.c.prefs.ru).into(),
                    chosen: layer.is_some(),
                    state: layer.map_or(0, |i| i as i32 + 1),
                    tint: p
                        .ui
                        .as_ref()
                        .and_then(|u| u.accent)
                        .or_else(|| p.terminal.as_ref().and_then(|t| t.caret))
                        .map_or(ui.global::<Theme>().get_lua(), |c| c.color()),
                    ..Default::default()
                }
            })
            .collect::<Vec<_>>();
        rows.sort_by_key(|r| (!r.chosen, r.state));
        ui.global::<Mcp>().set_plugins(model(rows));
    }
    fn plugin(&self, id: &str) -> Result<&Plugin> {
        self.extensions.get(id).context("Plugin")
    }
    pub(super) fn plugin_commands(&self, ui: &App, query: &str, rows: &mut Vec<Item>) {
        for id in &self.c.plugin_layers {
            let Some(p) = self.extensions.get(id) else {
                continue;
            };
            for (index, a) in p.actions.iter().enumerate() {
                if (ui.get_focused().is_empty() && a.steps[0].page().is_none())
                    || !format!("{} {}", p.title, a.title)
                        .to_lowercase()
                        .contains(query)
                {
                    continue;
                }
                rows.push(Item {
                    title: a.title.as_str().into(),
                    subtitle: p.title.as_str().into(),
                    pic: self.icons[a.icon.as_deref().unwrap_or("branch")].clone(),
                    id: format!("{id}:{index}").into(),
                    detail: "plugin-action".into(),
                    ..Default::default()
                });
            }
        }
    }
    fn run_steps(&mut self, ui: &App, steps: Vec<Step>) -> Result<()> {
        let focus = ui.get_focused();
        let needs_tab = steps.iter().any(|s| s.page().is_none());
        if needs_tab {
            self.tab(&focus)?;
        }
        self.dismiss(ui);
        if needs_tab {
            self.show_tab(ui, &focus, false);
        }
        for step in steps {
            if let Some(page) = step.page() {
                return self.act(ui, page, "");
            }
            match step {
                Step::Grid | Step::Rows | Step::Columns | Step::Master => {
                    let layout = match step {
                        Step::Grid => Arrangement::Grid,
                        Step::Rows => Arrangement::Rows,
                        Step::Columns => Arrangement::Columns,
                        _ => Arrangement::Master,
                    };
                    self.tiling
                        .arrange(&ui.get_focused(), layout, self.style.ratio());
                    self.tiling.maximized = false;
                    self.changes = true;
                }
                Step::Next => self.tile_action(ui, "tile-focus", "")?,
                Step::Rotate => self.tile_action(ui, "tile-rotate", "")?,
                Step::Balance => self.tile_action(ui, "tile-balance", "")?,
                Step::Maximize => self.tile_action(ui, "tile-max", "")?,
                Step::ZoomIn => self.styling(ui, "zoom", "+")?,
                Step::ZoomOut => self.styling(ui, "zoom", "-")?,
                Step::ZoomReset => self.styling(ui, "zoom", "0")?,
                other => {
                    let name = other.name();
                    let (op, dir) = name.split_once('-').context("Step")?;
                    self.tile_action(
                        ui,
                        if op == "swap" {
                            "tile-swap"
                        } else {
                            "tile-focus"
                        },
                        dir,
                    )?;
                }
            }
        }
        Ok(())
    }
    pub(super) fn plugin_action(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        let tr = |ru: &'static str, en: &'static str| if self.c.prefs.ru { ru } else { en };
        match op {
            "plugins" => {
                self.open_mcp(ui);
                ui.global::<Mcp>().set_section("plugins".into());
            }
            "plugin-read" | "plugin-copy" => {
                let (name, body) = guide_source(id, self.c.prefs.ru).context("Document")?;
                if op == "plugin-copy" {
                    arboard::Clipboard::new()?.set_text(body)?;
                    self.notify(ui, tr("Текст скопирован", "Text copied"));
                } else {
                    let m = ui.global::<Mcp>();
                    m.set_document(id.into());
                    m.set_filename(name.into());
                    m.set_blocks(model(guide_blocks(name, body)));
                }
            }
            "plugin-edit" | "plugin-windows" => {
                let template;
                let src = if op == "plugin-windows" {
                    if self.c.plugins.contains_key("windows-keys") {
                        return self.plugin_action(ui, "plugin-view", "windows-keys");
                    }
                    WINDOWS
                } else if id.is_empty() {
                    template = if self.c.plugins.contains_key("crimson") {
                        format!(
                            "return {{\n  id = \"theme-{}\", title = \"Custom\",\n  ui = {{ accent = \"#FF6585\" }},\n  wallpaper = {{ kind = \"image\", opacity = 0.3 }},\n}}",
                            &uid()[..6]
                        )
                    } else {
                        EXAMPLE.to_owned()
                    };
                    &template
                } else {
                    self.c.plugins.get(id).context("Plugin")?
                };
                let fields = vec![
                    forms::field("Lua", src, "multi"),
                    button(
                        tr("Скачать справку", "Download guide"),
                        "plugin-doc",
                        "plugins",
                    ),
                ];
                self.sheet(
                    ui,
                    "plugin-edit",
                    id,
                    tr("Плагин Tero", "Tero plugin"),
                    tr(
                        "Сохраните код и включите плагин. После правок его нужно включить заново.",
                        "Save the code and enable the plugin. Enable it again after editing.",
                    ),
                    tr("Сохранить", "Save"),
                    fields,
                );
            }
            "plugin-doc" => {
                let (name, body) = guide_source(id, self.c.prefs.ru).context("Document")?;
                if let Some(dest) = rfd::FileDialog::new().set_file_name(name).save_file() {
                    std::fs::write(dest, body)?;
                    self.notify(ui, tr("Файл сохранён", "File saved"));
                }
            }
            "plugin-view" => {
                let p = self.plugin(id)?;
                let on = self.c.plugin_layers.iter().any(|v| v == id);
                let mut fields = vec![];
                if p.switchable() {
                    fields.push(button(
                        if on {
                            tr("Отключить", "Disable")
                        } else {
                            tr("Включить", "Enable")
                        },
                        "plugin-toggle",
                        id,
                    ));
                }
                if p.wallpaper.as_ref().is_some_and(|v| v.kind == "image") {
                    fields.push(button(
                        tr("Выбрать обои для терминала", "Choose terminal wallpaper"),
                        "plugin-wallpaper",
                        "",
                    ));
                }
                let mut message = p.details(self.c.prefs.ru);
                if self.c.plugin_shortcuts.contains_key(id) {
                    fields.push(button(
                        tr("Снова спрашивать о сочетаниях", "Ask about shortcuts again"),
                        "plugin-forget",
                        id,
                    ));
                }
                if !p.steps.is_empty() {
                    if p.steps[0].page().is_some() || !ui.get_focused().is_empty() {
                        fields.push(button(tr("Запустить", "Run"), "plugin-run", id));
                    } else {
                        message.push_str(tr(
                            "\nВыберите вкладку терминала перед запуском.",
                            "\nSelect a terminal tab before running.",
                        ));
                    }
                }
                if on {
                    for (i, a) in p.actions.iter().enumerate() {
                        if a.steps[0].page().is_some() || !ui.get_focused().is_empty() {
                            fields.push(button(&a.title, "plugin-action", &format!("{id}:{i}")));
                        }
                    }
                }
                fields.push(button(tr("Изменить код", "Edit source"), "plugin-edit", id));
                fields.push(button(
                    tr("Удалить плагин", "Remove plugin"),
                    "plugin-delete",
                    id,
                ));
                let title = p.title.clone();
                self.sheet(ui, op, id, &title, &message, "", fields)
            }
            "plugin-delete" => self.sheet(
                ui,
                op,
                id,
                tr("Удалить плагин?", "Remove plugin?"),
                &self.plugin(id)?.title.clone(),
                tr("Удалить", "Remove"),
                vec![],
            ),
            "plugin-reset" => self.switch_plugin(ui, "")?,
            "plugin-forget" => {
                self.save_shortcut_choice(id, None)?;
                self.plugin_action(ui, "plugin-view", id)?;
            }
            "plugin-once" | "plugin-always" | "plugin-original" => self.resolve_shortcut(ui, op)?,
            "plugin-toggle" => {
                ensure!(!id.is_empty(), "Plugin");
                self.switch_plugin(ui, id)?;
            }
            "plugin-wallpaper" => self.load_wallpaper(ui, true)?,
            "plugin-clear-image" => self.clear_wallpaper(ui)?,

            "plugin-run" => self.run_steps(ui, self.plugin(id)?.steps.clone())?,
            "plugin-action" => {
                let (key, index) = id.split_once(':').context("Action")?;
                ensure!(self.c.plugin_layers.iter().any(|v| v == key), "Disabled");
                let steps = self
                    .plugin(key)?
                    .actions
                    .get(index.parse::<usize>()?)
                    .context("Action")?
                    .steps
                    .clone();
                self.run_steps(ui, steps)?;
            }
            _ => bail!("Plugin"),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn localized_guides_and_runnable_examples() {
        for &(id, filename, source) in tero_mcp::DOCS {
            assert_eq!(guide_source(id, false), Some((filename, source)));
            let (ru_name, ru_text) = guide_source(id, true).unwrap();
            if filename.ends_with(".lua") {
                assert_eq!((ru_name, ru_text), (filename, source));
                continue;
            }
            assert_eq!(ru_name, filename.replace(".md", ".ru.md"));
            assert!(ru_text.starts_with("# ") && ru_text != source);
            for (name, body) in [(filename, source), (ru_name, ru_text)] {
                let mut count = 0;
                for snippet in body.replace("\r\n", "\n").split("```lua\n").skip(1) {
                    let code = snippet.split_once("```").unwrap().0;
                    if id == "plugins" {
                        Plugin::parse(code).unwrap();
                    } else {
                        profile::Style::parse(code, 0).unwrap();
                    }
                    count += 1;
                }
                let expected = match id {
                    "plugins" | "profiles" => 2,
                    "lua" => 1,
                    _ => 0,
                };
                assert_eq!(count, expected, "{name}");
            }
        }
        assert!(guide_source("../private", true).is_none());
    }

    #[test]
    fn guide_preview_keeps_code_intact() {
        for (_, name, text) in tero_mcp::DOCS {
            let blocks = guide_blocks(name, text);
            if name.ends_with(".lua") {
                assert_eq!(blocks.len(), 1);
                assert!(blocks[0].code);
                assert_eq!(blocks[0].content, *text);
                continue;
            }
            assert!(!blocks.is_empty());
            for block in blocks.iter().filter(|b| b.code) {
                assert!(text.replace("\r\n", "\n").contains(block.content.as_str()));
            }
        }
    }

    #[test]
    fn only_bounded_ui_actions() {
        let good = "return {id='demo',title='Demo',steps={'zoom-in','grid'}}";
        assert!(Plugin::parse(good).is_ok());
        for attempt in [
            "while true do end",
            "return os.execute('invalid')",
            "return io.open('invalid')",
            "return require('socket')",
            "return debug.getinfo()",
            "return _G",
            "return {id='../path',title='Demo',steps={'grid'}}",
            "return {id='test',title='Test',steps={'grid'},on_start='shell'}",
            "return {id='test',title='Test',steps={'shell'}}",
            "return {id='test',title='Test',steps={ [1]='grid',[4]='next' }}",
            "return {id='test',title='Test',steps={'grid',exec='shell'}}",
            "return {id='test',title='Test',steps={'lua','grid'}}",
        ] {
            assert!(Plugin::parse(attempt).is_err(), "{attempt}");
        }
        assert!(Plugin::parse(&format!("{}{} ", good, " ".repeat(MAX_SOURCE))).is_err());
    }

    #[test]
    fn rejects_invalid_design_and_action_data() {
        for fields in [
            "wallpaper={path='private.png'}",
            "wallpaper={kind='url'}",
            "wallpaper={opacity=0/0}",
            "ui={accent='red'}",
            "ui={sidebar_width=99999}",
            "terminal={size=500}",
            "terminal={ansi={'#121212'}}",
            "actions={{title='Bad',steps={'shell'}}}",
            "actions={{title='Bad',steps={'grid'},sidebar=true}}",
            "actions={{title='Bad',steps={'agents'},icon='../../secret'}}",
            "actions={{title='Bad',steps={[2]='grid'}}}",
            "actions={{title='Bad',steps={'grid'},key='enter'}}",
        ] {
            let src = format!("return {{id='example',title='Example',{fields}}}");
            assert!(Plugin::parse(&src).is_err(), "{fields}");
        }
        let src = format!(
            "return {{id='test',title='Test',steps={{{}}}}}",
            "'grid',".repeat(17)
        );
        assert!(Plugin::parse(&src).is_err());
    }
    #[test]
    fn layers_restore_profile_and_survive_restart() -> Result<()> {
        i_slint_backend_testing::init_no_event_loop();
        let ui = App::new()?;
        let (tx, _) = mpsc::channel(8);
        let mut app = State::new(None, Catalog::default(), tx.clone());
        app.style = profile::Style::parse("return { size=17, colors={background='#000408'} }", 0)?;
        app.render(&ui);
        let theme = ui.global::<Theme>();
        let studio = ui.global::<Studio>();
        let original = theme.get_primary();
        let original_bg = studio.get_bg();
        app.set_plugin(&ui, "crimson", Some(EXAMPLE.into()))?;
        assert_eq!(theme.get_primary(), original);
        app.act(&ui, "plugin-toggle", "crimson")?;
        assert_eq!(theme.get_primary().as_argb_encoded(), 0xffff5b68);
        assert_eq!(studio.get_bg().as_argb_encoded(), 0xff11070a);
        assert_eq!(ui.get_pt(), 17);
        assert!(studio.get_wall_image());
        assert_eq!(studio.get_title(), "Crimson");
        assert_eq!(ui.get_plugin_pins().row_count(), 1);
        assert!(app.c.portable().plugin_layers.is_empty());
        app.act(&ui, "palette", "")?;
        app.act(&ui, "palette-filter", "crimson studio")?;
        let action = ui.get_results().row_data(0).context("command")?;
        app.act(&ui, &action.detail, &action.id)?;
        assert_eq!(app.dialog.kind, "style");
        app.act(&ui, "cancel", "")?;
        let other = "return {id='extra',title='Extra',ui={accent='#abcdef'},terminal={size=24},wallpaper={kind='gradient'}}";
        app.set_plugin(&ui, "extra", Some(other.into()))?;
        app.act(&ui, "plugin-toggle", "extra")?;
        assert_eq!(ui.get_pt(), 24);
        assert_eq!(theme.get_primary().as_argb_encoded(), 0xffabcdef);
        assert!(!studio.get_wall_image());
        let mut restored = State::new(None, app.c.clone(), tx);
        restored.render(&ui);
        assert_eq!(theme.get_primary().as_argb_encoded(), 0xffabcdef);
        app.set_plugin(&ui, "extra", Some(other.into()))?;
        assert_eq!(theme.get_primary().as_argb_encoded(), 0xffff5b68);
        assert_eq!(ui.get_pt(), 17);
        app.act(&ui, "plugin-reset", "")?;
        assert_eq!(studio.get_bg(), original_bg);
        assert_eq!(theme.get_primary(), original);
        assert_eq!(studio.get_wall_opacity(), 0.);
        assert_ne!(studio.get_title(), "Crimson");
        assert_eq!(ui.get_plugin_pins().row_count(), 0);
        assert!(app.act(&ui, "plugin-action", "crimson:2").is_err());
        Ok(())
    }
}
