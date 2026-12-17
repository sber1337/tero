use super::*;
use std::fmt;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq)]
#[serde(try_from = "String")]
struct Chord {
    modifiers: i32,
    key: char,
}

impl Chord {
    fn windows_action(self, selected: bool) -> Option<&'static str> {
        match (self.modifiers, self.key) {
            (1, 'C') if selected => Some("copy-selection"),
            (1, 'V') => Some("paste"),
            (1, 'A') => Some("select-all"),
            (1, 'F') => Some("find"),
            _ => None,
        }
    }
}

impl TryFrom<String> for Chord {
    type Error = &'static str;
    fn try_from(value: String) -> std::result::Result<Self, Self::Error> {
        let mut parts = value.split('+').map(str::trim);
        let last = parts.next_back().unwrap_or_default().to_ascii_uppercase();
        let mut modifiers = 0;
        for part in parts {
            let bit = match part.to_ascii_lowercase().as_str() {
                "ctrl" => 1,
                "alt" => 2,
                "shift" => 4,
                _ => return Err("shortcuts.keys · Ctrl, Alt, Shift"),
            };
            if modifiers & bit != 0 {
                return Err("shortcuts.keys · duplicate modifier");
            }
            modifiers |= bit;
        }
        let key = match last.as_bytes() {
            [ch] if ch.is_ascii_alphanumeric() && modifiers & 3 != 0 => *ch as char,
            _ => {
                let n = last
                    .strip_prefix('F')
                    .and_then(|s| s.parse::<u32>().ok())
                    .filter(|n| (1..=12).contains(n))
                    .ok_or("shortcuts.keys · Ctrl+A, Alt+1, F1–F12")?;
                char::from_u32(0xf703 + n).unwrap()
            }
        };
        // AltGr and the client's own navigation must remain available.
        if modifiers & 3 == 3
            || (modifiers == 5 && "WMTYLXGDEOPRKCVF".contains(key))
            || (modifiers & 1 != 0 && key == '0')
        {
            return Err("shortcuts.keys · reserved by Tero or AltGr");
        }
        Ok(Self { modifiers, key })
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (bit, label) in [(1, "Ctrl+"), (2, "Alt+"), (4, "Shift+")] {
            if self.modifiers & bit != 0 {
                f.write_str(label)?;
            }
        }
        if self.key.is_ascii() {
            write!(f, "{}", self.key)
        } else {
            write!(f, "F{}", self.key as u32 - 0xf703)
        }
    }
}

fn physical_key(ch: char) -> char {
    if ch.is_ascii() {
        return ch.to_ascii_uppercase();
    }
    "йцукенгшщзфывапролдячсмить"
        .chars()
        .zip("QWERTYUIOPASDFGHJKLZXCVBNM".chars())
        .find(|(ru, _)| Some(*ru) == ch.to_lowercase().next())
        .map_or(ch, |(_, key)| key)
}

#[derive(Clone, Copy, Default, Debug, Deserialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum When {
    #[default]
    Always,
    Selection,
    NoSelection,
    Primary,
    Alternate,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Shortcut {
    keys: Chord,
    #[serde(default)]
    when: When,
    steps: Vec<Step>,
    prompt: Option<String>,
    prompt_en: Option<String>,
    notice: Option<String>,
    notice_en: Option<String>,
}

impl Step {
    pub(super) fn terminal_only(self) -> bool {
        matches!(
            self,
            Self::Copy
                | Self::Paste
                | Self::Find
                | Self::ScrollTop
                | Self::ScrollBottom
                | Self::PageUp
                | Self::PageDown
        )
    }
}

pub(super) fn validate(keys: &[Shortcut]) -> Result<()> {
    let mut seen = HashSet::new();
    for s in keys {
        ensure!(
            seen.insert((s.keys, s.when)),
            "shortcuts · duplicate binding"
        );
        ensure!(!s.steps.is_empty(), "shortcuts.steps");
        if s.steps.iter().any(|step| step.terminal_only()) {
            ensure!(s.steps.len() == 1, "Use a terminal action on its own");
        } else {
            validate_steps(&s.steps)?;
        }
        if matches!(s.steps[0], Step::Copy) || (s.keys.modifiers == 1 && s.keys.key == 'C') {
            ensure!(
                s.when == When::Selection,
                "copy / Ctrl+C · use when = 'selection'"
            );
        }
        for text in [&s.prompt, &s.prompt_en, &s.notice, &s.notice_en]
            .into_iter()
            .flatten()
        {
            ensure!(
                !text.trim().is_empty()
                    && text.chars().count() <= 240
                    && !text.chars().any(char::is_control),
                "shortcuts text · 1–240"
            );
        }
    }
    Ok(())
}

impl Shortcut {
    fn applies(&self, screen: &Screen) -> bool {
        match self.when {
            When::Always => true,
            When::Selection => screen.has_selection(),
            When::NoSelection => !screen.has_selection(),
            When::Primary => !screen.alternate_screen(),
            When::Alternate => screen.alternate_screen(),
        }
    }
    fn label(&self, ru: bool) -> String {
        match self.steps[0] {
            Step::Copy => if ru {
                "Копировать выделение"
            } else {
                "Copy selection"
            }
            .into(),
            Step::Paste => if ru {
                "Вставить из буфера обмена"
            } else {
                "Paste from clipboard"
            }
            .into(),
            Step::Find => if ru {
                "Поиск в терминале"
            } else {
                "Find in terminal"
            }
            .into(),
            _ => self
                .steps
                .iter()
                .map(|s| s.name())
                .collect::<Vec<_>>()
                .join(" → "),
        }
    }
    fn ask(&self) -> bool {
        self.prompt.is_some()
            || self.prompt_en.is_some()
            || matches!(self.steps[0], Step::Copy | Step::Paste)
    }
}

impl Plugin {
    pub(super) fn details(&self, ru: bool) -> String {
        let mut lines = vec![self.summary(ru)];
        for s in &self.shortcuts {
            lines.push(format!("{} → {}", s.keys, s.label(ru)));
        }
        lines.join("\n")
    }
}

#[derive(Clone)]
pub(crate) struct PendingShortcut {
    tab: String,
    plugin: String,
    index: usize,
    chord: Chord,
}

impl State {
    fn active_terminal(&self, ui: &App, id: &str) -> bool {
        ui.get_focused() == id
            && !ui.get_tab().is_empty()
            && !ui.get_browser()
            && !ui.get_prefs_active()
            && !ui.get_mcp_active()
            && !ui.get_lua_active()
    }

    pub(crate) fn terminal_input(&mut self, ui: &App, id: &str, m: i32, key: &str) -> Result<()> {
        if !self.dialog.kind.is_empty() || !self.active_terminal(ui, id) {
            return Ok(());
        }
        let t = self.tab(id)?;
        if t.phase.code != 0 {
            return Ok(());
        }
        if let Some(view) = &t.graphic
            && view.vnc()
        {
            view.key(m, key);
            return Ok(());
        }
        let Some(ch) = key.chars().next() else {
            return Ok(());
        };
        if t.graphic.is_some() || (m & 3 == 0 && !('\u{f704}'..='\u{f70f}').contains(&ch)) {
            sessions::key(t, m, key);
            return Ok(());
        }
        let chord = Chord {
            modifiers: m,
            key: physical_key(ch),
        };
        let tab = self
            .tabs
            .iter()
            .find(|t| t.id == id)
            .context("Session closed")?;
        if self.c.prefs.windows_keyboard
            && let Some(action) = chord.windows_action(tab.screen.has_selection())
        {
            return self.act(ui, action, id);
        }
        for plugin in self.c.plugin_layers.iter().rev() {
            let Some(p) = self.extensions.get(plugin) else {
                continue;
            };
            if let Some((index, rule)) = p
                .shortcuts
                .iter()
                .enumerate()
                .find(|(_, s)| s.keys == chord && s.applies(&tab.screen))
            {
                if rule.ask()
                    && !self
                        .c
                        .plugin_shortcuts
                        .get(plugin)
                        .is_some_and(|v| v.contains(&index))
                {
                    let pending = PendingShortcut {
                        tab: id.into(),
                        plugin: plugin.clone(),
                        index,
                        chord,
                    };
                    let ru = self.c.prefs.ru;
                    let prompt = if ru {
                        rule.prompt.as_ref().or(rule.prompt_en.as_ref())
                    } else {
                        rule.prompt_en.as_ref().or(rule.prompt.as_ref())
                    };
                    let mut msg = format!("{} · {}", p.title, rule.label(ru));
                    if let Some(text) = prompt {
                        msg.push_str(&format!("\n\n{text}"));
                    }
                    if matches!(rule.steps[0], Step::Paste) {
                        msg.push_str(self.tr(
                            "\nПеренос строки в буфере может запустить команду.",
                            "\nA line break in the clipboard may run a command.",
                        ));
                    }
                    let title = format!(
                        "{} · {chord}",
                        self.tr("Сочетание клавиш", "Keyboard shortcut")
                    );
                    let original = format!(
                        "{} {chord}",
                        self.tr("Передать в терминал", "Send to terminal")
                    );
                    self.sheet(
                        ui,
                        "plugin-shortcut",
                        id,
                        &title,
                        &msg,
                        "",
                        vec![
                            button(self.tr("Применить один раз", "Use once"), "plugin-once", ""),
                            button(
                                self.tr("Всегда применять в терминале", "Always use in terminal"),
                                "plugin-always",
                                "",
                            ),
                            button(&original, "plugin-original", ""),
                        ],
                    );
                    self.dialog.shortcut = Some(pending);
                    return Ok(());
                }
                return self.execute_shortcut(ui, id, rule.clone());
            }
        }
        let key = if chord.key == 'C' && m == 1 { "c" } else { key };
        sessions::key(self.tab(id)?, m, key);
        Ok(())
    }

    pub(super) fn save_shortcut_choice(
        &mut self,
        plugin: &str,
        index: Option<usize>,
    ) -> Result<()> {
        let mut next = self.c.clone();
        if let Some(i) = index {
            let saved = next.plugin_shortcuts.entry(plugin.into()).or_default();
            if !saved.contains(&i) {
                saved.push(i);
            }
        } else {
            next.plugin_shortcuts.remove(plugin);
        }
        if let Some(db) = &self.db {
            db.save(&next)?;
        }
        self.c = next;
        Ok(())
    }

    pub(super) fn resolve_shortcut(&mut self, ui: &App, op: &str) -> Result<()> {
        let pending = self.dialog.shortcut.clone().context("Shortcut")?;
        let id = &pending.tab;
        let valid = self.active_terminal(ui, id) && self.c.plugin_layers.contains(&pending.plugin);
        let rule = self
            .extensions
            .get(&pending.plugin)
            .and_then(|p| p.shortcuts.get(pending.index))
            .filter(|s| s.keys == pending.chord && valid)
            .filter(|s| {
                self.tabs.iter().any(|t| {
                    t.id == *id && t.graphic.is_none() && t.phase.code == 0 && s.applies(&t.screen)
                })
            })
            .cloned();
        let Some(rule) = rule else {
            self.dismiss(ui);
            bail!(
                "{}",
                self.tr(
                    "Панель или выделение изменились. Повторите сочетание.",
                    "Pane or selection changed. Try the shortcut again."
                )
            );
        };
        if op == "plugin-always" {
            self.save_shortcut_choice(&pending.plugin, Some(pending.index))?;
        }
        self.dismiss(ui);
        if op == "plugin-original" {
            sessions::key(
                self.tab(id)?,
                rule.keys.modifiers,
                &rule.keys.key.to_string(),
            );
            return Ok(());
        }
        self.execute_shortcut(ui, id, rule)
    }

    fn execute_shortcut(&mut self, ui: &App, id: &str, rule: Shortcut) -> Result<()> {
        match rule.steps[0] {
            Step::Copy => self.act(ui, "copy-selection", id)?,
            Step::Paste => self.act(ui, "paste", id)?,
            Step::Find => self.act(ui, "find", id)?,
            step @ (Step::PageUp | Step::PageDown | Step::ScrollTop | Step::ScrollBottom) => {
                let t = self.tab(id)?;
                t.screen.scroll_history(
                    matches!(step, Step::PageUp | Step::ScrollTop),
                    matches!(step, Step::PageUp | Step::PageDown),
                );
                t.dirty = true;
            }
            _ => self.run_steps(ui, rule.steps)?,
        }
        let notice = if self.c.prefs.ru {
            rule.notice.or(rule.notice_en)
        } else {
            rule.notice_en.or(rule.notice)
        };
        if let Some(text) = notice {
            self.notify(ui, &text);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Result<(App, State, String, mpsc::Receiver<Input>)> {
        i_slint_backend_testing::init_no_event_loop();
        let ui = App::new()?;
        let db = Store::open(std::path::Path::new(":memory:"))?;
        let (tx, _) = mpsc::channel(8);
        let mut c = Catalog::default();
        c.hosts.push(Host {
            id: "local".into(),
            name: "Local".into(),
            ..Default::default()
        });
        let mut app = State::new(Some(db), c, tx);
        let id = views::offline_tab(&mut app, &ui, "local", false);
        let (input, rx) = mpsc::channel(16);
        app.tab(&id)?.tx = input;
        Ok((ui, app, id, rx))
    }

    #[test]
    fn windows_bindings_follow_physical_keys() {
        for (keys, action) in [
            ("cCсС", "copy-selection"),
            ("vVмМ", "paste"),
            ("aAфФ", "select-all"),
            ("fFаА", "find"),
        ] {
            for ch in keys.chars() {
                let chord = Chord {
                    modifiers: 1,
                    key: physical_key(ch),
                };
                assert_eq!(chord.windows_action(true), Some(action));
                assert_eq!(
                    chord.windows_action(false),
                    (chord.key != 'C').then_some(action)
                );
                for modifiers in [0, 3, 5] {
                    assert_eq!(Chord { modifiers, ..chord }.windows_action(true), None);
                }
            }
        }
    }

    #[tokio::test]
    async fn terminal_input_preferences_are_independent() -> Result<()> {
        let (ui, mut app, id, mut rx) = setup()?;
        ui.window().set_size(slint::LogicalSize::new(900., 650.));
        app.reset_preferences(&ui);
        let draft = ui.global::<Draft>();
        assert!(!draft.get_windows_keyboard() && !draft.get_quick_actions());
        draft.set_windows_keyboard(true);
        app.terminal_input(&ui, &id, 1, "v")?;
        assert!(matches!(rx.try_recv(),Ok(Input::Data(bytes)) if bytes == [22]));
        app.act(&ui, "save-prefs", "")?;
        let prefs = app.db.as_ref().unwrap().load()?.unwrap().prefs;
        assert!(prefs.windows_keyboard && !prefs.quick_actions);
        app.paint(&ui);
        while let Ok(event) = rx.try_recv() {
            assert!(matches!(event, Input::Size(..)));
        }
        for key in ["c", "с"] {
            app.terminal_input(&ui, &id, 1, key)?;
            assert!(matches!(rx.try_recv(),Ok(Input::Data(bytes)) if bytes == [3]));
        }
        app.tab(&id)?.screen.feed(b"hello");
        app.terminal_input(&ui, &id, 1, "ф")?;
        assert_eq!(app.tab(&id)?.screen.selected().trim_end(), "hello");
        app.terminal_input(&ui, &id, 1, "f")?;
        assert_eq!(app.dialog.kind, "find");
        app.act(&ui, "cancel", "")?;
        assert!(rx.try_recv().is_err());
        draft.set_windows_keyboard(false);
        draft.set_quick_actions(true);
        app.act(&ui, "save-prefs", "")?;
        let prefs = app.db.as_ref().unwrap().load()?.unwrap().prefs;
        assert!(!prefs.windows_keyboard && prefs.quick_actions);
        draft.set_quick_actions(false);
        app.act(&ui, "reset-prefs", "")?;
        assert!(draft.get_quick_actions());
        Ok(())
    }

    #[tokio::test]
    async fn quick_menu_buttons_stay_inside_the_terminal_at_the_bottom_edge() -> Result<()> {
        use slint::platform::{PointerEventButton, WindowEvent};
        let (ui, mut app, id, _rx) = setup()?;
        ui.window().set_size(slint::LogicalSize::new(900., 650.));
        app.c.prefs.quick_actions = true;
        app.paint(&ui);
        let actions = Rc::new(RefCell::new(Vec::new()));
        let seen = actions.clone();
        let weak = ui.as_weak();
        ui.global::<Bus>().on_act(move |op, target| {
            seen.borrow_mut().push((op.to_string(), target.to_string()));
            if matches!(op.as_str(), "focus" | "terminal-menu") {
                app.act(&weak.unwrap(), &op, &target).unwrap();
            }
        });
        let click = |button, x, y| {
            let position = slint::LogicalPosition::new(x, y);
            ui.window()
                .dispatch_event(WindowEvent::PointerPressed { position, button });
            ui.window()
                .dispatch_event(WindowEvent::PointerReleased { position, button });
        };
        click(PointerEventButton::Right, 875., 595.);
        assert_eq!(ui.global::<Bus>().get_quick_pane(), id.as_str());
        assert!(!actions.borrow().iter().any(|(op, _)| op == "paste"));
        click(PointerEventButton::Left, 760., 575. - ui.get_cell_h());
        assert_eq!(actions.borrow().last(), Some(&("paste".to_owned(), id)));
        Ok(())
    }

    #[tokio::test]
    async fn quick_actions_only_open_for_local_selections_or_right_click() -> Result<()> {
        use slint::platform::{Key, WindowEvent};
        let (ui, mut app, id, mut rx) = setup()?;
        ui.window().set_size(slint::LogicalSize::new(900., 650.));
        ui.invoke_take_focus();
        app.paint(&ui);
        while let Ok(event) = rx.try_recv() {
            assert!(matches!(event, Input::Size(..)));
        }
        let bus = ui.global::<Bus>();
        app.tab(&id)?.screen.feed(b"hello");
        app.terminal_mouse(&ui, &id, 0, 0, 0);
        app.terminal_mouse(&ui, &id, 2, 4, 0);
        assert!(bus.get_quick_pane().is_empty());
        app.c.prefs.quick_actions = true;
        app.terminal_mouse(&ui, &id, 0, 0, 0);
        app.terminal_mouse(&ui, &id, 2, 0, 0);
        assert!(bus.get_quick_pane().is_empty());
        app.act(&ui, "terminal-menu", &id)?;
        assert_eq!(bus.get_quick_pane(), id.as_str());
        assert!(!bus.get_quick_copy());
        app.act(&ui, "focus", &id)?;
        app.terminal_mouse(&ui, &id, 0, 4, 0);
        app.terminal_mouse(&ui, &id, 1, 0, 0);
        assert!(bus.get_quick_pane().is_empty());
        app.terminal_mouse(&ui, &id, 2, 0, 0);
        assert_eq!(bus.get_quick_pane(), id.as_str());
        assert!(bus.get_quick_copy());
        assert_eq!(app.tab(&id)?.screen.selected(), "hello");
        let leaked = Rc::new(std::cell::Cell::new(false));
        let flag = leaked.clone();
        bus.on_input(move |_, _, _| flag.set(true));
        ui.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
        assert!(bus.get_quick_pane().is_empty());
        assert!(!leaked.get());
        assert!(rx.try_recv().is_err());
        app.tab(&id)?.screen.feed(b"\x1b[?1000h\x1b[?1006h");
        app.terminal_mouse(&ui, &id, 0, 0, 0);
        app.terminal_mouse(&ui, &id, 2, 4, 0);
        assert!(bus.get_quick_pane().is_empty());
        assert!(matches!(rx.try_recv(), Ok(Input::Data(bytes)) if bytes.starts_with(b"\x1b[<")));
        Ok(())
    }

    #[test]
    fn validate_keyboard_rules() -> Result<()> {
        Plugin::parse(WINDOWS)?;
        for rule in [
            "keys='c',steps={'find'}",
            "keys='Ctrl+C',steps={'zoom-in'}",
            "keys='F13',steps={'next'}",
            "keys='Ctrl+Shift+V',steps={'find'}",
            "keys='Ctrl+Alt+V',steps={'find'}",
            "keys='Ctrl+F',steps={'copy'}",
            "keys='F1',steps={'next','paste'}",
            "keys='F2',steps={'shell'}",
            "keys='F2',steps={'paste'},prompt=''",
            "keys='F2',steps={'find'},when='unknown'",
            "keys='F2',steps={'find'}},{keys='f2',steps={'next'}",
        ] {
            let source = format!("return {{id='keys',title='Keys',shortcuts={{{{{rule}}}}}}}");
            assert!(Plugin::parse(&source).is_err(), "{rule}");
        }
        assert!(Plugin::parse("return {id='keys',title='Keys',steps={'paste'}}").is_err());
        Ok(())
    }

    #[tokio::test]
    async fn windows_template_preserves_interrupt_and_cancels_without_input() -> Result<()> {
        let (ui, mut app, id, mut rx) = setup()?;
        app.act(&ui, "plugin-windows", "")?;
        assert_eq!(app.dialog.values[0], WINDOWS);
        app.act(&ui, "submit", "")?;
        assert!(app.c.plugin_layers.is_empty());
        app.act(&ui, "field", "0")?;
        assert_eq!(app.c.plugin_layers, ["windows-keys"]);
        for key in ["c", "с"] {
            app.terminal_input(&ui, &id, 1, key)?;
            assert!(matches!(rx.try_recv(),Ok(Input::Data(bytes)) if bytes == [3]));
        }
        let t = app.tab(&id)?;
        t.screen.feed(b"selected");
        t.screen.mouse(0, 0, 0);
        t.screen.mouse(2, 7, 0);
        app.terminal_input(&ui, &id, 1, "с")?;
        assert_eq!(app.dialog.kind, "plugin-shortcut");
        assert_eq!(app.tab(&id)?.screen.selected(), "selected");
        app.terminal_input(&ui, &id, 0, "z")?;
        app.act(&ui, "cancel", "")?;
        assert!(rx.try_recv().is_err());
        app.terminal_input(&ui, &id, 1, "C")?;
        app.act(&ui, "field", "2")?;
        assert!(matches!(rx.try_recv(),Ok(Input::Data(bytes)) if bytes == [3]));
        app.terminal_input(&ui, &id, 1, "м")?;
        assert!(ui.get_dialog().contains("Ctrl+V"));
        app.act(&ui, "cancel", "")?;
        assert!(rx.try_recv().is_err());
        assert!(app.c.plugin_shortcuts.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn terminal_focus_routes_shortcuts_and_respects_builtin_keys() -> Result<()> {
        use slint::platform::{Key, WindowEvent};
        let (ui, mut app, id, mut rx) = setup()?;
        ui.window().set_size(slint::LogicalSize::new(900., 650.));
        app.set_plugin(&ui, "windows-keys", Some(WINDOWS.into()))?;
        app.act(&ui, "plugin-toggle", "windows-keys")?;
        let app = Rc::new(RefCell::new(app));
        let state = app.clone();
        let weak = ui.as_weak();
        ui.global::<Bus>().on_input(move |id, m, key| {
            state
                .borrow_mut()
                .terminal_input(&weak.unwrap(), &id, m, &key)
                .unwrap();
        });
        let actions = Rc::new(RefCell::new(Vec::new()));
        let seen = actions.clone();
        ui.global::<Bus>()
            .on_act(move |op, _| seen.borrow_mut().push(op.to_string()));
        let press = |keys: Vec<slint::SharedString>| {
            ui.invoke_take_focus();
            for text in keys.iter().cloned() {
                ui.window().dispatch_event(WindowEvent::KeyPressed { text });
            }
            for text in keys.into_iter().rev() {
                ui.window()
                    .dispatch_event(WindowEvent::KeyReleased { text });
            }
        };
        press(vec![Key::Control.into(), "c".into()]);
        assert!(matches!(rx.try_recv(),Ok(Input::Data(bytes)) if bytes == [3]));
        let mut state = app.borrow_mut();
        let tab = state.tab(&id)?;
        tab.screen.feed(b"sample");
        tab.screen.mouse(0, 0, 0);
        tab.screen.mouse(2, 5, 0);
        drop(state);
        press(vec![Key::Control.into(), Key::Shift.into(), "C".into()]);
        assert!(actions.borrow().iter().any(|op| op == "copy"));
        press(vec![Key::Control.into(), "c".into()]);
        assert_eq!(app.borrow().dialog.kind, "plugin-shortcut");
        app.borrow_mut().act(&ui, "cancel", "")?;
        press(vec![Key::Control.into(), "v".into()]);
        assert!(ui.get_dialog().contains("Ctrl+V"));
        assert!(rx.try_recv().is_err());
        Ok(())
    }

    #[tokio::test]
    async fn choices_are_scoped_persistent_and_revocable() -> Result<()> {
        let (ui, mut app, id, mut rx) = setup()?;
        let src = "return {id='keys',title='Keys',shortcuts={
            {keys='Alt+1',when='primary',steps={'zoom-in'},prompt='Zoom?',notice='Zoomed'},
            {keys='Alt+1',when='alternate',steps={'zoom-out'}},
            {keys='F6',steps={'find'},prompt='Search?'}
        }}";
        app.set_plugin(&ui, "keys", Some(src.into()))?;
        app.act(&ui, "plugin-toggle", "keys")?;
        let pt = ui.get_pt();
        app.terminal_input(&ui, &id, 2, "1")?;
        app.act(&ui, "field", "0")?;
        assert_eq!(ui.get_pt(), pt + 1);
        assert_eq!(ui.get_toast(), "Zoomed");
        app.terminal_input(&ui, &id, 2, "1")?;
        app.act(&ui, "field", "1")?;
        let saved = app.db.as_ref().unwrap().load()?.unwrap();
        assert_eq!(saved.plugin_shortcuts["keys"], [0]);
        assert!(saved.portable().plugin_shortcuts.is_empty());
        app.terminal_input(&ui, &id, 2, "1")?;
        assert_eq!(ui.get_pt(), pt + 3);
        app.tab(&id)?.screen.feed(b"\x1b[?1049h");
        app.terminal_input(&ui, &id, 2, "1")?;
        assert_eq!(ui.get_pt(), pt + 2);
        app.terminal_input(&ui, &id, 0, "\u{f709}")?;
        assert_eq!(app.dialog.kind, "plugin-shortcut");
        ui.set_browser(true);
        assert!(app.act(&ui, "field", "1").is_err());
        app.terminal_input(&ui, &id, 0, "a")?;
        assert!(rx.try_recv().is_err());
        ui.set_browser(false);
        app.act(&ui, "plugin-forget", "keys")?;
        assert!(app.c.plugin_shortcuts.is_empty());
        app.dismiss(&ui);
        app.tab(&id)?.screen.feed(b"\x1b[?1049l");
        app.terminal_input(&ui, &id, 2, "1")?;
        app.act(&ui, "field", "1")?;
        app.set_plugin(&ui, "keys", Some(src.replace("zoom-in", "zoom-out")))?;
        assert!(app.c.plugin_shortcuts.is_empty());
        assert!(app.c.plugin_layers.is_empty());
        app.act(&ui, "plugin-toggle", "keys")?;
        app.terminal_input(&ui, &id, 2, "1")?;
        assert_eq!(app.dialog.kind, "plugin-shortcut");
        app.act(&ui, "field", "1")?;
        app.act(&ui, "plugin-reset", "")?;
        assert!(app.c.plugin_shortcuts.is_empty());
        Ok(())
    }
}
