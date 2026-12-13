use super::*;
use mlua::{ChunkMode, HookTriggers, Lua, LuaOptions, LuaSerdeExt, StdLib};
use serde::Deserialize;
use std::io::{Read, Write};
use tero_core::{Arrangement, Prompt, Settings};
use tero_terminal::{NAMES, Palette};
const TILED: &str = include_str!("../../../config/tiles.lua");
const GUIDE: &str = include_str!("../../../docs/LUA-AGENTS.md");
const SAMPLE: &str = include_str!("../../../config/tero.lua");
const MAX_SOURCE: u64 = 64 * 1024;
const MAX_MEMORY: usize = 2 * 1024 * 1024;
const MAX_INSTRUCTIONS: u32 = 100_000;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct File {
    font: Option<String>,
    size: Option<u32>,
    spacing: Option<u32>,
    padding: Option<u32>,
    theme: Option<String>,
    cursor: Option<String>,
    colors: Colors,
    workspace: Layout,
    prompt: Option<Prompt>,
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Colors {
    background: Option<String>,
    foreground: Option<String>,
    selection: Option<String>,
    cursor: Option<String>,
    ansi: Option<Vec<String>>,
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Layout {
    tiles: Vec<tiling::Step>,
    panes: Option<usize>,
    split: Option<String>,
    layout: Option<Arrangement>,
    gap: Option<u32>,
    focus: Option<String>,
    ratio: Option<f32>,
    compact: Option<bool>,
    status: Option<bool>,
}
#[derive(Default)]
pub(super) struct Style {
    file: File,
    palette: Option<Palette>,
    preset: Option<usize>,
    pub zoom: i32,
    pub overlay: design::Terminal,
    pub overlay_title: Option<String>,
}
pub(super) fn sandbox() -> mlua::Result<Lua> {
    let lua = Lua::new_with(StdLib::NONE, LuaOptions::default())?;
    lua.set_memory_limit(MAX_MEMORY)?;
    lua.set_hook(
        HookTriggers::new().every_nth_instruction(MAX_INSTRUCTIONS),
        |_, _| Err(mlua::Error::runtime("Lua instruction limit")),
    )?;
    Ok(lua)
}

fn decode(source: &str) -> mlua::Result<File> {
    let lua = sandbox()?;
    // Only lexical variables and a fresh empty environment are visible to a profile.
    let table: mlua::Table = lua
        .load(source)
        .set_name("profile")
        .set_mode(ChunkMode::Text)
        .set_environment(lua.create_table()?)
        .eval()?;
    // Lua sequence iteration stops at a missing index. Reject gaps and keyed
    // entries before deserialization so the diagram never drops a split.
    for (section, name, limit) in [
        ("workspace", "tiles", tiling::MAX_PANES - 1),
        ("colors", "ansi", 16),
        ("prompt", "accents", 4),
    ] {
        let Some(fields) = table.get::<Option<mlua::Table>>(section)? else {
            continue;
        };
        let Some(values) = fields.get::<Option<mlua::Table>>(name)? else {
            continue;
        };
        let n = values.raw_len();
        let err = || mlua::Error::runtime(format!("{section}.{name} · 1…{limit}"));
        if n == 0 || n > limit {
            return Err(err());
        }
        let mut count = 0;
        for pair in values.pairs::<mlua::Value, mlua::Value>() {
            let (key, _) = pair?;
            if !matches!(key,mlua::Value::Integer(i) if i>=1 && i<=n as i64) {
                return Err(err());
            }
            count += 1;
        }
        if count != n {
            return Err(err());
        }
    }
    lua.from_value(mlua::Value::Table(table))
}
pub(super) fn color(s: &str) -> Result<u32> {
    ensure!(
        s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|c| c.is_ascii_hexdigit()),
        "#RRGGBB"
    );
    Ok(u32::from_str_radix(&s[1..], 16)?)
}
#[cfg(test)]
pub(super) fn dir() -> Result<PathBuf> {
    thread_local! { static ROOT:tempfile::TempDir=tempfile::tempdir().expect("test config"); }
    Ok(ROOT.with(|r| r.path().to_owned()))
}
#[cfg(not(test))]
pub(super) fn dir() -> Result<PathBuf> {
    Ok(dirs::data_local_dir()
        .context("LOCALAPPDATA")?
        .join("Tero")
        .join("config"))
}
fn profile_path(name: &str) -> Result<PathBuf> {
    ensure!(
        name.len() <= 200
            && !name.contains(['/', '\\', ':'])
            && (name.ends_with(".lua") || name.ends_with(".conf")),
        ".lua / .conf"
    );
    Ok(dir()?.join(name))
}
fn read_source(path: &std::path::Path) -> Result<String> {
    ensure!(path.symlink_metadata()?.is_file(), "profile");
    let mut source = String::new();
    std::fs::File::open(path)?
        .take(MAX_SOURCE + 1)
        .read_to_string(&mut source)?;
    ensure!(source.len() <= MAX_SOURCE as usize, "64 KiB");
    Ok(source)
}
pub(super) fn check_file(path: &std::path::Path) -> Result<usize> {
    let s = Style::parse(&read_source(path)?, 0)?;
    Ok(s.pane_count())
}
fn prepare() -> Result<PathBuf> {
    let folder = dir()?;
    std::fs::create_dir_all(&folder)?;
    for (name, src) in [
        ("tero.lua", SAMPLE),
        ("tiles.lua", TILED),
        ("LUA-AGENTS.md", GUIDE),
        (
            "LUA-AGENTS.ru.md",
            include_str!("../../../docs/LUA-AGENTS.ru.md"),
        ),
    ] {
        match std::fs::File::create_new(folder.join(name)) {
            Ok(mut f) => f.write_all(src.as_bytes())?,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(folder)
}
impl Style {
    pub fn example() -> Result<Self> {
        Self::parse(SAMPLE, 0)
    }
    pub(super) fn parse(source: &str, base: usize) -> Result<Self> {
        ensure!(source.len() <= MAX_SOURCE as usize, "64 KiB");
        let file =
            decode(source.trim_start_matches('\u{feff}')).map_err(|e| anyhow::anyhow!("{}", e))?;
        tiling::validate(&file.workspace.tiles)?;
        ensure!(
            file.workspace
                .panes
                .is_none_or(|v| (1..=tiling::MAX_PANES).contains(&v)),
            "workspace.panes · 1–8"
        );
        if !file.workspace.tiles.is_empty() {
            ensure!(
                file.workspace.panes.is_none()
                    && file
                        .workspace
                        .layout
                        .is_none_or(|v| v == Arrangement::Manual),
                "workspace.tiles · manual, no panes"
            );
        }
        if let Some(font) = &file.font {
            ensure!(
                !font.trim().is_empty() && font.len() <= 128 && !font.chars().any(char::is_control),
                "font"
            )
        }
        if let Some(n) = file.size {
            ensure!((9..=40).contains(&n), "size · 9–40")
        }
        if let Some(n) = file.spacing {
            ensure!(n <= 16, "spacing · 0–16")
        }
        if let Some(n) = file.padding {
            ensure!(n <= 48, "padding · 0–48")
        }
        if let Some(gap) = file.workspace.gap {
            ensure!((2..=24).contains(&gap), "gap · 2–24")
        }
        if let Some(c) = &file.workspace.focus {
            color(c)?;
        }
        if let Some(prompt) = file.prompt {
            ensure!(
                prompt.accents.iter().all(|i| *i < 16),
                "prompt.accents · 0–15"
            )
        }
        if let Some(n) = file.workspace.ratio {
            ensure!((0.15..=0.85).contains(&n), "ratio · 0.15–0.85")
        }
        ensure!(
            matches!(
                file.workspace.split.as_deref(),
                None | Some("horizontal" | "vertical")
            ),
            "split · vertical / horizontal"
        );
        ensure!(
            matches!(
                file.cursor.as_deref(),
                None | Some("block" | "underline" | "bar")
            ),
            "cursor · block / underline / bar"
        );
        let preset = file
            .theme
            .as_ref()
            .map(|name| {
                NAMES
                    .iter()
                    .position(|t| t.eq_ignore_ascii_case(name))
                    .context("theme")
            })
            .transpose()?;
        let mut p = Palette::preset(preset.unwrap_or(base));
        let c = &file.colors;
        if let Some(v) = &c.background {
            p.bg = color(v)?
        }
        if let Some(v) = &c.foreground {
            p.fg = color(v)?;
            p.cursor = p.fg
        }
        if let Some(v) = &c.cursor {
            p.cursor = color(v)?
        }
        if let Some(v) = &c.selection {
            p.selection = color(v)?
        }
        if let Some(v) = &c.ansi {
            ensure!(v.len() == 16, "ansi · 16 × #RRGGBB");
            for (dest, src) in p.ansi.iter_mut().zip(v) {
                *dest = color(src)?
            }
        }
        ensure!(
            p.fg != p.bg && p.bg != p.cursor,
            "background / foreground / cursor"
        );
        Ok(Self {
            file,
            palette: Some(p),
            preset,
            zoom: 0,
            overlay: Default::default(),
            overlay_title: None,
        })
    }
    pub fn load(name: &str, base: usize) -> Result<Self> {
        if name.is_empty() {
            return Ok(Self::default());
        }
        Self::parse(&read_source(&profile_path(name)?)?, base)
    }
    pub fn palette(&self, base: usize) -> Palette {
        let mut p = self
            .palette
            .clone()
            .unwrap_or_else(|| Palette::preset(base));
        self.overlay.paint(&mut p);
        p
    }
    pub fn cursor(&self, base: usize) -> usize {
        match self
            .overlay
            .cursor
            .as_deref()
            .or(self.file.cursor.as_deref())
        {
            Some("block") => 0,
            Some("underline") => 1,
            Some("bar") => 2,
            _ => base.min(2),
        }
    }
    pub fn steps(&self) -> &[tiling::Step] {
        &self.file.workspace.tiles
    }
    pub fn pane_count(&self) -> usize {
        self.file.workspace.panes.unwrap_or(self.steps().len() + 1)
    }
    fn snapshot(&self, p: &Settings, prompt: Prompt, steps: &[tiling::Step]) -> Result<String> {
        let pal = self.palette(p.theme);
        let theme = NAMES[self.preset.unwrap_or(p.theme).min(NAMES.len() - 1)];
        let font = serde_json::to_string(
            self.overlay
                .font
                .as_deref()
                .or(self.file.font.as_deref())
                .unwrap_or(&p.font),
        )?;
        let size = (self.overlay.size.or(self.file.size).unwrap_or(p.size) as i32 + self.zoom)
            .clamp(9, 40);
        let spacing = self
            .overlay
            .spacing
            .or(self.file.spacing)
            .unwrap_or(p.spacing);
        let padding = self.overlay.padding.or(self.file.padding).unwrap_or(10);
        let cursor = ["block", "underline", "bar"][self.cursor(p.cursor)];
        let hex = |v: u32| format!("\"#{v:06x}\"");
        let (bg, fg, caret, selection) = (
            hex(pal.bg),
            hex(pal.fg),
            hex(pal.cursor),
            hex(pal.selection),
        );
        let ansi = pal.ansi.map(hex).join(", ");
        let mut fields = String::new();
        // Only serialize the typed appearance fields. Host data, Lua code and
        // the permission to start Bash never travel with a copied profile.
        for (k, v) in serde_json::to_value(prompt)?
            .as_object()
            .context("prompt")?
        {
            let item = if k == "accents" {
                format!("{{ {} }}", prompt.accents.map(|n| n.to_string()).join(", "))
            } else {
                v.to_string()
            };
            fields.push_str(&format!("    {k} = {item},\n"))
        }
        let split = if self.stacked() {
            "horizontal"
        } else {
            "vertical"
        };
        let steps = if steps.is_empty() {
            self.steps()
        } else {
            steps
        };
        let layout = serde_json::to_string(&if steps.is_empty() {
            self.layout(p)
        } else {
            Arrangement::Manual
        })?;
        let mut tree = String::new();
        if !steps.is_empty() {
            tree.push_str("    tiles = {\n");
            for s in steps {
                let split = if s.split == tiling::Direction::Horizontal {
                    "horizontal"
                } else {
                    "vertical"
                };
                tree.push_str(&format!(
                    "      {{ pane = {}, split = \"{}\", ratio = {} }},\n",
                    s.pane, split, s.ratio
                ));
            }
            tree.push_str("    },\n");
        } else if let Some(n) = self.file.workspace.panes {
            tree.push_str(&format!("    panes = {n},\n"));
        }
        let ratio = self.ratio();
        let gap = self.gap(p);
        let compact = self.file.workspace.compact.unwrap_or(p.dense);
        let status = self
            .overlay
            .status
            .or(self.file.workspace.status)
            .unwrap_or(true);
        let focus = hex(self
            .overlay
            .focus
            .map(|v| v.0)
            .or(self
                .file
                .workspace
                .focus
                .as_deref()
                .map(color)
                .transpose()?)
            .unwrap_or(pal.ansi[6]));
        let source = format!(
            r#"-- Tero · Lua 5.4 · Ctrl+Shift+R
return {{
  theme = "{theme}",
  font = {font},
  size = {size}, spacing = {spacing}, padding = {padding},
  cursor = "{cursor}",
  colors = {{
    background = {bg}, foreground = {fg},
    cursor = {caret}, selection = {selection},
    ansi = {{ {ansi} }},
  }},
  prompt = {{
{fields}  }},
  workspace = {{
    layout = {layout}, split = "{split}", ratio = {ratio},
{tree}    focus = {focus}, gap = {gap}, compact = {compact}, status = {status},
  }},
}}
"#
        );
        Self::parse(&source, p.theme)?;
        Ok(source)
    }
    pub fn prompt(&self) -> Option<Prompt> {
        self.file.prompt
    }
    pub fn layout(&self, p: &Settings) -> Arrangement {
        if !self.steps().is_empty() {
            Arrangement::Manual
        } else {
            self.file.workspace.layout.unwrap_or(p.layout)
        }
    }
    pub fn template_layout(&self, p: &Settings) -> Arrangement {
        match self.layout(p) {
            Arrangement::Manual if self.file.workspace.panes.is_some() => Arrangement::Columns,
            layout => layout,
        }
    }
    pub fn gap(&self, p: &Settings) -> u32 {
        self.overlay
            .gap
            .or(self.file.workspace.gap)
            .unwrap_or(p.gap)
            .clamp(2, 24)
    }
    pub fn override_layout(&mut self, layout: Arrangement) {
        self.file.workspace.tiles.clear();
        self.file.workspace.layout = Some(layout)
    }
    pub fn override_gap(&mut self, gap: u32) {
        self.file.workspace.gap = Some(gap)
    }
    pub fn ratio(&self) -> f32 {
        self.overlay
            .ratio
            .or(self.file.workspace.ratio)
            .unwrap_or(0.5)
    }
    pub fn stacked(&self) -> bool {
        self.file.workspace.split.as_deref() == Some("horizontal")
    }
    pub fn apply(&self, ui: &App, p: &tero_core::Settings) {
        let theme = self.preset.unwrap_or(p.theme).min(NAMES.len() - 1);
        let palette = self.palette(p.theme);
        let rgb = |v| Color::from_argb_encoded(0xff000000 | v);
        ui.set_pt(
            (self
                .overlay
                .size
                .or(self.file.size)
                .unwrap_or(p.size)
                .clamp(9, 40) as i32
                + self.zoom)
                .clamp(9, 40),
        );
        ui.set_spacing(
            self.overlay
                .spacing
                .or(self.file.spacing)
                .unwrap_or(p.spacing)
                .min(16) as i32,
        );
        ui.set_mono(
            self.overlay
                .font
                .as_deref()
                .or(self.file.font.as_deref())
                .unwrap_or(&p.font)
                .into(),
        );
        ui.set_dense(self.file.workspace.compact.unwrap_or(p.dense));
        let style = ui.global::<Studio>();
        style.set_padding(self.overlay.padding.or(self.file.padding).unwrap_or(10) as i32);
        style.set_gap(self.gap(p) as i32);
        style.set_template_count(self.pane_count() as i32);
        style.set_layout(self.layout(p) as i32);
        style.set_focus_color(rgb(self
            .overlay
            .focus
            .map(|v| v.0)
            .or(self
                .file
                .workspace
                .focus
                .as_deref()
                .and_then(|v| color(v).ok()))
            .unwrap_or(palette.ansi[6])));
        style.set_status(
            self.overlay
                .status
                .or(self.file.workspace.status)
                .unwrap_or(true),
        );
        style.set_caret(rgb(palette.cursor));
        style.set_bg(rgb(palette.bg));
        style.set_fg(rgb(palette.fg));
        style.set_accent(rgb(palette.ansi[2]));
        style.set_path(rgb(palette.ansi[4]));
        style.set_preset(theme as i32);
        style.set_title(
            if let Some(title) = &self.overlay_title {
                title.as_str()
            } else if self.palette.is_some() {
                p.profile.as_str()
            } else {
                NAMES[theme]
            }
            .into(),
        );
        style.set_profile(p.profile.as_str().into());
        style.set_cursor(self.cursor(p.cursor) as i32);
    }
}
pub(super) fn active_source(p: &Settings) -> Result<String> {
    if p.profile.is_empty() {
        Ok(SAMPLE.to_owned())
    } else {
        read_source(&profile_path(&p.profile)?)
    }
}

impl State {
    pub(super) fn install_agent_profile(&mut self, ui: &App, source: &str) -> Result<String> {
        let style = Style::parse(source, self.c.prefs.theme)?;
        let draft = ui.global::<LuaUi>();
        ensure!(!draft.get_resume() || !draft.get_dirty(), "Unsaved changes");
        let name = format!("terminal-{}.lua", &uid()[..12]);
        let path = prepare()?.join(&name);
        store_source(&path, None, source, self.c.prefs.ru)?;
        let old = std::mem::replace(&mut self.c.prefs.profile, name.clone());
        if let Some(db) = &self.db
            && let Err(e) = db.save(&self.c)
        {
            self.c.prefs.profile = old;
            return Err(e);
        }
        self.style = style;
        self.tiling.restore(
            &ui.get_focused(),
            self.style.steps(),
            self.style.template_layout(&self.c.prefs),
            self.style.ratio(),
        );
        if draft.get_resume() {
            draft.set_initial(self.c.prefs.profile.as_str().into());
            draft.set_name(draft.get_initial());
            draft.set_original(source.into());
            draft.set_source(draft.get_original());
            draft.set_error(Default::default());
            self.check_draft(ui)?;
        }
        self.changes = true;
        self.render(ui);
        self.notify(ui, self.tr("Профиль применён", "Profile applied"));
        Ok(name)
    }
}
fn store_source(
    path: &std::path::Path,
    original: Option<&str>,
    source: &str,
    ru: bool,
) -> Result<()> {
    let dir = path.parent().context("config")?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(source.as_bytes())?;
    tmp.flush()?;
    if let Some(old) = original {
        ensure!(
            read_source(path)? == old,
            "{}",
            if ru {
                "Файл изменился на диске. Выберите другое имя."
            } else {
                "The file changed on disk. Choose a different name."
            }
        );
        tmp.persist(path)?;
    } else {
        tmp.persist_noclobber(path).map_err(|e| {
            if e.error.kind() == std::io::ErrorKind::AlreadyExists {
                anyhow::anyhow!(
                    "{}",
                    if ru {
                        "Файл уже существует. Выберите другое имя."
                    } else {
                        "File already exists. Choose a different name."
                    }
                )
            } else {
                e.error.into()
            }
        })?;
    }
    Ok(())
}
impl State {
    fn check_draft(&self, ui: &App) -> Result<Style> {
        let d = ui.global::<LuaUi>();
        d.set_valid(false);
        let style = Style::parse(&d.get_source(), self.c.prefs.theme)?;
        let n = style.pane_count();
        let p = &self.c.prefs;
        let pal = style.palette(p.theme);
        let rgb = |v| Color::from_argb_encoded(0xff000000 | v);
        d.set_fg(rgb(pal.fg));
        d.set_bg(rgb(pal.bg));
        d.set_accent(rgb(pal.ansi[2]));
        d.set_focus_color(rgb(style
            .file
            .workspace
            .focus
            .as_deref()
            .map(color)
            .transpose()?
            .unwrap_or(pal.ansi[6])));
        d.set_font(style.file.font.as_deref().unwrap_or(&p.font).into());
        let plan = tiling::Tiling::diagram(
            style.steps(),
            style.template_layout(p),
            style.ratio(),
            n,
            style.gap(p) as i32,
        );
        d.set_panes(model(
            plan.slots
                .into_iter()
                .map(|(id, r)| MiniPane {
                    number: id.into(),
                    x: r.x,
                    y: r.y,
                    w: r.w,
                    h: r.h,
                })
                .collect(),
        ));
        d.set_summary(
            format!(
                "{} · {} px · {} {}",
                NAMES[style.preset.unwrap_or(p.theme).min(NAMES.len() - 1)],
                style.file.size.unwrap_or(p.size),
                self.tr("Панелей", "Panes"),
                n
            )
            .into(),
        );
        d.set_valid(true);
        Ok(style)
    }
    pub(super) fn lua_context(&self, ui: &App) {
        let editor = ui.global::<LuaUi>();
        let id = ui.get_focused();
        editor.set_current(self.tiling.siblings(&id).len() as i32);
        editor.set_connected(
            self.tabs
                .iter()
                .any(|t| id == t.id && t.link.is_some() && t.graphic.is_none()),
        );
    }
    pub(super) fn lua_action(&mut self, ui: &App, op: &str) -> Result<()> {
        let d = ui.global::<LuaUi>();
        if op == "lua-close" && d.get_resume() && d.get_dirty() {
            self.sheet(
                ui,
                "discard-lua",
                "",
                self.tr(
                    "Закрыть профиль без сохранения?",
                    "Discard changes to this profile?",
                ),
                &d.get_name(),
                self.tr("Не сохранять", "Discard"),
                vec![forms::button(
                    self.tr("Продолжить редактирование", "Keep editing"),
                    "cancel",
                    "",
                )],
            );
            return Ok(());
        }
        if matches!(op, "lua-close" | "lua-discard") {
            d.set_resume(false);
            self.render_tabs(ui);
            d.set_replace_action(Default::default());
            if ui.get_lua_active() {
                ui.set_lua_active(false);
                self.changes = true;
                match d.get_back().as_str() {
                    "mcp" if ui.get_mcp_open() => self.open_mcp(ui),
                    "prefs" if !ui.get_page().is_empty() => self.preferences(ui, "resume-prefs")?,
                    "sftp" if !self.files.tab.is_empty() => {
                        ui.set_browser(true);
                        self.archive_question(ui);
                    }
                    _ => {}
                }
                ui.invoke_take_focus();
            }
            return Ok(());
        }
        if op != "lua" && (!ui.get_lua_active() || !self.dialog.kind.is_empty()) {
            return Ok(());
        }
        d.set_error(Default::default());
        if op == "lua" {
            if !self.dialog.kind.is_empty() {
                self.dismiss(ui);
            }
            self.lua_context(ui);
            if !d.get_resume()
                || (!d.get_dirty() && d.get_initial() != self.c.prefs.profile.as_str())
            {
                let name = self.c.prefs.profile.clone();
                let (name, src) = if name.is_empty() {
                    (String::new(), TILED.to_owned())
                } else {
                    (name.clone(), read_source(&profile_path(&name)?)?)
                };
                d.set_initial(name.as_str().into());
                d.set_name(
                    if name.is_empty() {
                        "workspace.lua"
                    } else {
                        &name
                    }
                    .into(),
                );
                d.set_original(src.as_str().into());
                d.set_source(src.into());
                d.set_resume(true);
                self.render_tabs(ui);
            }
            if !ui.get_lua_active() {
                d.set_back(
                    if ui.get_mcp_active() {
                        "mcp"
                    } else if ui.get_prefs_active() {
                        "prefs"
                    } else if ui.get_browser() {
                        "sftp"
                    } else {
                        ""
                    }
                    .into(),
                );
                ui.set_browser(false);
                ui.set_prefs_active(false);
                ui.set_mcp_active(false);
                ui.set_lua_active(true);
            }
        }
        let ru = self.c.prefs.ru;
        match op {
            "lua-example" | "lua-current" | "lua-file" => {
                if d.get_dirty() && d.get_replace_action() != op {
                    d.set_replace_action(op.into());
                    bail!(
                        "{}",
                        self.tr(
                            "Повторите действие, чтобы заменить несохранённый код.",
                            "Repeat the action to replace unsaved code."
                        )
                    );
                }
                d.set_replace_action(Default::default());
                let (name, src) = if op == "lua-file" {
                    let folder = prepare()?;
                    let Some(path) = rfd::FileDialog::new()
                        .set_directory(&folder)
                        .add_filter("Tero · Lua", &["lua", "conf"])
                        .pick_file()
                    else {
                        return Ok(());
                    };
                    ensure!(
                        path.parent() == Some(folder.as_path()),
                        "{}",
                        self.tr(
                            "Выберите файл из папки Tero\\config",
                            "Select a file in Tero\\config"
                        )
                    );
                    let name = path
                        .file_name()
                        .and_then(|v| v.to_str())
                        .context("UTF-8")?
                        .to_owned();
                    let src = read_source(&profile_path(&name)?)?;
                    (name, src)
                } else if op == "lua-current" {
                    let p = &self.c.prefs;
                    let prompt = self
                        .tabs
                        .iter()
                        .find(|t| ui.get_focused() == t.id)
                        .and_then(|t| t.bash)
                        .or(self.style.prompt())
                        .unwrap_or(p.prompt);
                    (
                        String::new(),
                        self.style
                            .snapshot(p, prompt, &self.tiling.snapshot(&ui.get_focused()))?,
                    )
                } else {
                    (String::new(), TILED.to_owned())
                };
                d.set_initial(name.as_str().into());
                d.set_name(
                    if name.is_empty() {
                        format!("terminal-{}.lua", &uid()[..8])
                    } else {
                        name
                    }
                    .into(),
                );
                d.set_original(src.as_str().into());
                d.set_source(src.into());
                d.set_resume(true);
                self.render_tabs(ui);
            }
            "lua-save" | "lua-build" => {
                let style = self.check_draft(ui)?;
                let name = d.get_name().trim().to_owned();
                ensure!(
                    !name.is_empty()
                        && !name.contains(['*', '?', '<', '>', '|', '"'])
                        && !name.chars().any(char::is_control),
                    ".lua / .conf"
                );
                let path = profile_path(&name)?;
                prepare()?;
                let src = d.get_source();
                let original = d.get_original();
                let existing = d.get_initial() == name.as_str();
                store_source(&path, existing.then_some(original.as_str()), &src, ru)?;
                d.set_original(src);
                d.set_initial(name.as_str().into());
                d.set_name(name.as_str().into());
                let old = std::mem::replace(&mut self.c.prefs.profile, name);
                if let Some(db) = &self.db
                    && let Err(e) = db.save(&self.c)
                {
                    self.c.prefs.profile = old;
                    return Err(e);
                }
                self.style = style;
                self.tiling.restore(
                    &ui.get_focused(),
                    self.style.steps(),
                    self.style.template_layout(&self.c.prefs),
                    self.style.ratio(),
                );
                self.changes = true;
                self.render(ui);
                if op == "lua-build" {
                    ui.set_lua_active(false);
                    ui.invoke_take_focus();
                    self.tile_action(ui, "tile-restore", "")?
                } else {
                    self.notify(ui, self.tr("Профиль применён", "Profile applied"))
                }
                return Ok(());
            }
            "lua" | "lua-check" => {
                d.set_replace_action(Default::default());
            }
            _ => bail!("Lua"),
        }
        self.check_draft(ui)?;
        Ok(())
    }
    pub(super) fn styling(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        ui.set_problem("".into());
        let p = &mut self.c.prefs;
        let ru = p.ru;
        let old = p.clone();
        match op {
            "zoom" => {
                let delta = match id {
                    "+" => 1,
                    "-" => -1,
                    _ => 0,
                };
                if delta == 0 {
                    self.style.zoom = 0
                } else if (9..=40).contains(&(ui.get_pt() + delta)) {
                    self.style.zoom += delta;
                }
                self.style.apply(ui, p);
                self.changes = true;
                return Ok(());
            }
            "style-dir" => {
                desktop::open_folder(prepare()?)?;
                return Ok(());
            }
            "style-edit" => {
                let path = profile_path(&p.profile)?;
                ensure!(path.symlink_metadata()?.is_file(), "profile");
                desktop::open_text(path)?;
                return Ok(());
            }
            "style-load" | "style-reload" | "style-copy" => {
                let name = if op == "style-copy" {
                    let prompt = self
                        .tabs
                        .iter()
                        .find(|t| ui.get_focused() == t.id)
                        .and_then(|t| t.bash)
                        .or(self.style.prompt())
                        .unwrap_or(p.prompt);
                    let source =
                        self.style
                            .snapshot(p, prompt, &self.tiling.snapshot(&ui.get_focused()))?;
                    let name = format!("terminal-{}.lua", &uid()[..8]);
                    std::fs::File::create_new(prepare()?.join(&name))?
                        .write_all(source.as_bytes())?;
                    name
                } else if op == "style-load" || p.profile.is_empty() {
                    let folder = prepare()?;
                    let Some(path) = rfd::FileDialog::new()
                        .set_directory(&folder)
                        .add_filter("Tero · Lua", &["lua", "conf"])
                        .pick_file()
                    else {
                        return Ok(());
                    };
                    ensure!(
                        path.parent() == Some(folder.as_path()),
                        "{}",
                        if ru {
                            "Поместите профиль в папку Tero\\config"
                        } else {
                            "Place the profile in the Tero\\config folder"
                        }
                    );
                    path.file_name()
                        .and_then(|n| n.to_str())
                        .context("UTF-8")?
                        .to_owned()
                } else {
                    p.profile.clone()
                };
                let new = Style::load(&name, p.theme).with_context(|| {
                    if ru {
                        "Не удалось применить профиль"
                    } else {
                        "Could not apply profile"
                    }
                })?;
                p.profile = name;
                if let Some(db) = &self.db
                    && let Err(e) = db.save(&self.c)
                {
                    self.c.prefs = old;
                    return Err(e);
                }
                self.style = new;
                self.tiling.restore(
                    &ui.get_focused(),
                    self.style.steps(),
                    self.style.template_layout(&self.c.prefs),
                    self.style.ratio(),
                );
                self.changes = true;
                self.render(ui);
                if self.dialog.kind == "style" {
                    self.style_preview(ui);
                }
                self.notify(ui, self.tr("Профиль применён", "Profile applied"));
                return Ok(());
            }
            "style-theme" => {
                let i = id.parse::<usize>()?;
                ensure!(i < NAMES.len(), "theme");
                p.theme = i;
                p.profile.clear();
            }
            "style-reset" => p.profile.clear(),
            "style-cursor" => p.cursor = id.parse::<usize>()?.min(2),
            "density" => {
                p.dense = !ui.get_dense();
                self.style.file.workspace.compact = None;
            }
            _ => bail!("style"),
        }
        if let Some(db) = &self.db
            && let Err(e) = db.save(&self.c)
        {
            self.c.prefs = old;
            return Err(e);
        }
        if matches!(op, "style-reset" | "style-theme") {
            self.style = Style::default();
        }
        if !ui.global::<Draft>().get_dirty() {
            self.reset_preferences(ui);
        }
        self.changes = true;
        self.render(ui);
        if self.dialog.kind == "style" {
            self.style_preview(ui);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_uses_expressions_and_custom_palette() {
        let s = Style::parse(SAMPLE, 0).unwrap();
        assert_eq!(s.file.size, Some(16));
        assert_eq!(s.palette(0).bg, 0x14151e);
        assert_eq!(s.ratio(), 0.55);
        assert_eq!(s.prompt(), Some(Prompt::default()));
        assert!(Style::parse("return { cursor='bar', theme='Nord' }", 0).is_ok());
    }
    #[test]
    fn snapshot_preserves_appearance_without_credentials() {
        let prefs = Settings {
            signing_key: "not-exported".into(),
            ..Default::default()
        };
        let mut profile = Style::example().unwrap();
        profile.zoom = 3;
        let script = profile.snapshot(&prefs, Prompt::default(), &[]).unwrap();
        assert!(!script.contains("not-exported"));
        let copy = Style::parse(&script, 0).unwrap();
        assert_eq!(copy.palette(0), profile.palette(0));
        assert_eq!(copy.file.size, Some(19));
        assert_eq!(copy.prompt(), profile.prompt());
        assert_eq!(copy.gap(&prefs), 6);
        assert_eq!(copy.layout(&prefs), Arrangement::Manual);
    }
    #[test]
    fn tiled_profile_round_trip() -> Result<()> {
        let style = Style::parse(TILED, 0)?;
        let prefs = Settings {
            layout: Arrangement::Grid,
            ..Default::default()
        };
        assert_eq!(style.pane_count(), 3);
        assert_eq!(style.layout(&prefs), Arrangement::Manual);
        let source = style.snapshot(&prefs, style.prompt().unwrap(), style.steps())?;
        let copy = Style::parse(&source, 0)?;
        assert_eq!(copy.steps(), style.steps());
        assert_eq!(copy.palette(0), style.palette(0));
        assert_eq!(copy.prompt(), style.prompt());
        Ok(())
    }
    #[test]
    fn save_checks_for_conflicts() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("test.conf");
        store_source(&path, None, SAMPLE, true)?;
        assert!(store_source(&path, None, TILED, true).is_err());
        assert!(store_source(&path, Some("old"), TILED, false).is_err());
        assert_eq!(read_source(&path)?, SAMPLE);
        store_source(&path, Some(SAMPLE), TILED, true)?;
        assert_eq!(read_source(&path)?, TILED);
        Ok(())
    }
    #[test]
    fn profiles_are_bounded_and_isolated() {
        for input in [
            "while true do end",
            "return os.getenv('HOME')",
            "return io.open('x')",
            "return require('os')",
            "return {size=90}",
            "return {colors={ansi={'#ffffff'}}}",
            "return {theme='bad'}",
            "return {colors={background='bad'}}",
            "return {workspace={ratio=0/0}}",
            "return {command='ls'}",
            "return {workspace={layout='wrong'}}",
            "return {workspace={gap=25}}",
            "return {workspace={panes=9}}",
            "return {workspace={tiles={}}}",
            "return {workspace={tiles={other=2}}}",
            "return {workspace={tiles={[2]={pane=1,split='vertical'}}}}",
            "return {workspace={tiles={{pane=1,split='vertical'},[3]={pane=2,split='vertical'}}}}",
            "return {workspace={panes=3,tiles={{pane=1,split='vertical'}}}}",
            "return {workspace={layout='rows',tiles={{pane=1,split='vertical'}}}}",
            "return {workspace={tiles={{pane=1,split='horizontal',ratio=0.01}}}}",
            "return {workspace={tiles={{pane=2,split='vertical'}}}}",
            "return {workspace={tiles={{pane=1,split='none'}}}}",
            "return {workspace={tiles={{pane=1,split='vertical',ratio=0/0}}}}",
            "return {prompt={symbol='$(id)'}}",
            "return {prompt={accents={2,4,5,16}}}",
            "return {prompt={command='ls'}}",
            "local a={} for i=1,999999 do a[i]=i end return {}",
        ] {
            assert!(Style::parse(input, 0).is_err(), "{input}");
        }
        assert!(profile_path("../tero.lua").is_err());
    }
}
