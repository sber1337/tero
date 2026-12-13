use super::*;
use serde::Deserialize;

// All color values are converted once when a plugin is validated.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(try_from = "String")]
pub(super) struct Rgb(pub u32);
impl TryFrom<String> for Rgb {
    type Error = anyhow::Error;
    fn try_from(value: String) -> Result<Self> {
        profile::color(&value).map(Self)
    }
}
impl Rgb {
    pub fn color(self) -> Color {
        Color::from_argb_encoded(0xff000000 | self.0)
    }
}

macro_rules! layer {
    ($name:ident { $($key:ident: $kind:ty),+ $(,)? }) => {
        #[derive(Default, Debug, Clone, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub(super) struct $name { $(pub $key: Option<$kind>,)+ }
        impl $name {
            pub fn merge(&mut self, other: &Self) {
                $(if other.$key.is_some() {self.$key.clone_from(&other.$key);})+
            }
            pub fn is_empty(&self) -> bool { $(self.$key.is_none())&&+ }
        }
    };
}

layer!(Interface {
    background: Rgb,
    surface: Rgb,
    panel: Rgb,
    sidebar: Rgb,
    tabs: Rgb,
    card: Rgb,
    field: Rgb,
    edge: Rgb,
    ink: Rgb,
    hint: Rgb,
    muted: Rgb,
    hover: Rgb,
    selected: Rgb,
    accent: Rgb,
    on_accent: Rgb,
    folder: Rgb,
    tool: Rgb,
    tab_active: Rgb,
    status: Rgb,
    radius: i32,
    card_radius: i32,
    tab_radius: i32,
    sidebar_width: i32,
    tab_width: i32,
    card_width: i32,
    font: String,
    motion: bool,
});
layer!(Terminal {
    background: Rgb,
    foreground: Rgb,
    selection: Rgb,
    caret: Rgb,
    focus: Rgb,
    ansi: [Rgb; 16],
    font: String,
    size: u32,
    spacing: u32,
    padding: u32,
    cursor: String,
    status: bool,
    gap: u32,
    ratio: f32,
});

fn validate_font(name: &Option<String>) -> Result<()> {
    if let Some(name) = name {
        ensure!(
            !name.trim().is_empty() && name.len() <= 128 && !name.chars().any(char::is_control),
            "font"
        );
    }
    Ok(())
}
impl Interface {
    pub fn validate(&self) -> Result<()> {
        ensure!(!self.is_empty(), "ui");
        validate_font(&self.font)?;
        for (field, value, low, high) in [
            ("radius", self.radius, 0, 18),
            ("card_radius", self.card_radius, 0, 24),
            ("tab_radius", self.tab_radius, 0, 17),
            ("sidebar_width", self.sidebar_width, 200, 320),
            ("tab_width", self.tab_width, 120, 280),
            ("card_width", self.card_width, 210, 420),
        ] {
            ensure!(
                value.is_none_or(|v| (low..=high).contains(&v)),
                "ui.{field} · {low}–{high}"
            );
        }
        Ok(())
    }

    pub fn apply(&self, theme: &Theme, motion: bool) {
        macro_rules! colors {
            ($($key:ident => $setter:ident: $default:expr),+ $(,)?) => {
                $(theme.$setter(self.$key.unwrap_or(Rgb($default)).color());)+
            }
        }
        colors! {
            background => set_canvas: 0x050505, surface => set_surface: 0x090909,
            panel => set_panel: 0x0e0e0e, field => set_field: 0x070707,
            sidebar => set_sidebar: 0x090909, tabs => set_tabs: 0x080808,
            edge => set_edge: 0x1e1e1e, ink => set_ink: 0xf3f3f3, hint => set_hint: 0xb8b8b8,
            muted => set_muted: 0x999999, hover => set_hover: 0x1b1b1b,
            selected => set_select: 0x151515, accent => set_primary: 0xf3f3f3,
            on_accent => set_on_primary: 0x050505, folder => set_folder: 0xe5c080,
            tool => set_lua: 0xa8b7f9, tab_active => set_tab_active: 0x1b1b1b,
            status => set_status: 0x090909, card => set_card: 0x090909,
        }
        theme.set_radius(self.radius.unwrap_or(10) as f32);
        theme.set_tab_radius(self.tab_radius.unwrap_or(9) as f32);
        theme.set_card_radius(self.card_radius.unwrap_or(14) as f32);
        theme.set_card_width(self.card_width.unwrap_or(238) as f32);
        theme.set_tab_width(self.tab_width.unwrap_or(178) as f32);
        theme.set_sidebar_width(self.sidebar_width.unwrap_or(0) as f32);
        theme.set_typeface(self.font.as_deref().unwrap_or("Segoe UI Variable").into());
        theme.set_motion(motion && self.motion.unwrap_or(true));
    }
}

impl Terminal {
    pub fn validate(&self) -> Result<()> {
        ensure!(!self.is_empty(), "terminal");
        validate_font(&self.font)?;
        for (field, value, low, high) in [
            ("size", self.size, 9, 40),
            ("spacing", self.spacing, 0, 16),
            ("padding", self.padding, 0, 48),
            ("gap", self.gap, 2, 24),
        ] {
            ensure!(
                value.is_none_or(|v| (low..=high).contains(&v)),
                "terminal.{field} · {low}–{high}"
            );
        }
        ensure!(
            matches!(
                self.cursor.as_deref(),
                None | Some("block" | "bar" | "underline")
            ),
            "terminal.cursor"
        );
        ensure!(
            self.ratio.is_none_or(|v| (0.15..=0.85).contains(&v)),
            "terminal.ratio · 0.15–0.85"
        );
        Ok(())
    }
    pub fn paint(&self, p: &mut tero_terminal::Palette) {
        if let Some(v) = self.background {
            p.bg = v.0
        }
        if let Some(v) = self.foreground {
            p.fg = v.0
        }
        if let Some(v) = self.selection {
            p.selection = v.0
        }
        if let Some(v) = self.caret {
            p.cursor = v.0
        }
        if let Some(v) = self.ansi {
            p.ansi = v.map(|c| c.0)
        }
        if p.bg == p.fg {
            p.fg = p.bg ^ 0xffffff;
        }
        if p.bg == p.cursor {
            p.cursor = p.fg
        }
    }
}
