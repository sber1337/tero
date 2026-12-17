use super::*;
use forms::button;
use tero_core::Settings;
fn bounded(s: slint::SharedString, min: u64, max: u64, label: &str) -> Result<u64> {
    s.trim()
        .parse::<u64>()
        .ok()
        .filter(|n| (min..=max).contains(n))
        .with_context(|| format!("{label} · {min}–{max}"))
}
impl State {
    pub(super) fn reset_preferences(&self, ui: &App) {
        let p = &self.c.prefs;
        let d = ui.global::<Draft>();
        d.set_language(i32::from(!p.ru));
        d.set_mask(p.mask);
        d.set_motion(p.motion);
        d.set_windows_keyboard(p.windows_keyboard);
        d.set_quick_actions(p.quick_actions);
        d.set_geo(p.geo.as_str().into());
        d.set_font(p.font.as_str().into());
        d.set_size(p.size.to_string().into());
        d.set_spacing(p.spacing.to_string().into());
        d.set_history(p.history.to_string().into());
        d.set_theme(p.theme as i32);
        d.set_cursor(p.cursor as i32);
        d.set_live(p.live.to_string().into());
        d.set_poll(p.poll.to_string().into());
        d.set_threshold(p.threshold.to_string().into());
        d.set_webhook(p.webhook.as_str().into());
        d.set_signing_key(p.signing_key.as_str().into());
        d.set_dirty(false);
    }
    fn read_preferences(&self, ui: &App) -> Result<Settings> {
        let d = ui.global::<Draft>();
        let text = |a, b| self.tr(a, b);
        let mut p = self.c.prefs.clone();
        p.ru = d.get_language() == 0;
        p.mask = d.get_mask();
        p.motion = d.get_motion();
        p.windows_keyboard = d.get_windows_keyboard();
        p.quick_actions = d.get_quick_actions();
        p.geo = d.get_geo().trim().to_owned();
        p.font = d.get_font().trim().to_owned();
        ensure!(
            !p.font.is_empty(),
            "{}",
            text("Укажите шрифт терминала", "Enter a terminal font")
        );
        p.size = bounded(d.get_size(), 9, 40, text("Размер шрифта", "Font size"))? as u32;
        p.spacing = bounded(d.get_spacing(), 0, 16, text("Интервал", "Spacing"))? as u32;
        p.history = bounded(d.get_history(), 0, 50000, text("История", "History"))? as usize;
        p.theme = d
            .get_theme()
            .clamp(0, tero_terminal::NAMES.len() as i32 - 1) as usize;
        p.cursor = d.get_cursor().clamp(0, 2) as usize;
        p.live = bounded(d.get_live(), 2, 3600, text("Обзор", "Overview"))?;
        p.poll = bounded(
            d.get_poll(),
            5,
            86400,
            text("Фоновый опрос", "Background polling"),
        )?;
        p.threshold = bounded(d.get_threshold(), 1, 100, text("Порог", "Threshold"))? as u32;
        p.webhook = d.get_webhook().trim().to_owned();
        p.signing_key = d.get_signing_key().to_string();
        ensure!(
            p.webhook.is_empty()
                || (p.webhook.starts_with("https://") && p.signing_key.chars().count() >= 16),
            "{}",
            text(
                "Укажите HTTPS-адрес и ключ от 16 символов",
                "Enter an HTTPS URL and a key of at least 16 characters"
            )
        );
        Ok(p)
    }
    pub(super) fn preference_items(&self, ui: &App) {
        if !ui.get_prefs_active() {
            return;
        }
        let mut rows = Vec::new();
        let text = |a, b| self.tr(a, b);
        match ui.get_page().as_str() {
            "keys" => {
                rows.push(button(
                    text("Создать ключ Ed25519", "Generate Ed25519 key"),
                    "keygen",
                    "",
                ));
                rows.push(button(text("Импорт SSH", "Import SSH"), "import", ""));
                rows.push(button(text("Новый прокси", "New proxy"), "proxy", ""));
                for name in self.c.proxies.keys() {
                    rows.push(button(name, "proxy", name))
                }
            }
            "commands" => {
                rows.push(button(
                    text("Добавить команду", "New command"),
                    "snippet",
                    "",
                ));
                for name in self.c.snippets.keys() {
                    rows.push(button(name, "snippet", name))
                }
            }
            "data" => {
                rows.push(button(
                    text("Импортировать конфигурацию SSH", "Import SSH configuration"),
                    "import",
                    "",
                ));
                rows.push(button(
                    text("Создать резервную копию", "Create backup"),
                    "backup",
                    "",
                ));
                rows.push(button(
                    text("Восстановить из копии", "Restore backup"),
                    "restore",
                    "",
                ));
            }
            "events" => {
                for e in self.c.events.iter().rev() {
                    let Ok(event) = serde_json::from_str::<serde_json::Value>(e) else {
                        continue;
                    };
                    let host = event["host"]
                        .as_str()
                        .and_then(|id| self.c.host(id).ok())
                        .filter(|h| !self.c.prefs.mask || !h.name.contains(&h.addr))
                        .map_or("SSH", |h| &h.name);
                    let kind = event["kind"].as_str().unwrap_or("");
                    let label = match kind {
                        "online" => text("Подключён", "Online"),
                        "unavailable" => text("Нет связи", "Unreachable"),
                        "threshold" => text("Превышен порог", "Threshold exceeded"),
                        "normal" => text("В пределах нормы", "Back to normal"),
                        _ => kind,
                    };
                    let ago = now().saturating_sub(event["at"].as_u64().unwrap_or_default()) / 60;
                    let mut event = forms::entry(
                        &format!("{host}   ·   {label}"),
                        format!("{} {}", ago, text("мин назад", "min ago")),
                    );
                    event.hint = kind.into();
                    rows.push(event);
                }
            }
            _ => {}
        }
        ui.set_tasks(model(rows));
    }
    pub(super) fn preferences(&mut self, ui: &App, op: &str) -> Result<()> {
        let draft = ui.global::<Draft>();
        match op {
            "save-prefs" => {
                let prefs = self.read_preferences(ui)?;
                self.style.zoom = 0;
                let old = std::mem::replace(&mut self.c.prefs, prefs);
                if let Err(e) = self.save(ui) {
                    self.c.prefs = old;
                    return Err(e);
                }
                if self.c.prefs.history != old.history {
                    for t in &mut self.tabs {
                        t.screen.set_history(self.c.prefs.history);
                    }
                }
                self.changes = true;
                self.reset_preferences(ui);
                self.notify(ui, self.tr("Настройки сохранены", "Settings saved"));
            }
            "reset-prefs" => self.reset_preferences(ui),
            "geo-file" => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("GeoIP", &["mmdb"])
                    .pick_file()
                {
                    draft.set_geo(path.to_string_lossy().as_ref().into());
                    draft.set_dirty(true);
                }
            }
            "close-prefs" if draft.get_dirty() => {
                self.sheet(
                    ui,
                    "discard-prefs",
                    "",
                    self.tr("Отменить изменения?", "Discard changes?"),
                    "",
                    self.tr("Не сохранять", "Discard"),
                    vec![button(
                        self.tr("Продолжить редактирование", "Keep editing"),
                        "cancel",
                        "",
                    )],
                );
            }
            "close-prefs" | "discard-prefs" => {
                ui.set_prefs_active(false);
                ui.set_page("".into());
                self.render_tabs(ui);
                ui.set_tasks(Default::default());
                draft.set_signing_key("".into());
                draft.set_owner_code("".into());
                draft.set_owner_notice("".into());
                draft.set_dirty(false);
                self.changes = true;
                ui.invoke_take_focus();
            }
            _ => {
                if !self.dialog.kind.is_empty() {
                    self.dismiss(ui);
                }
                if ui.get_page().is_empty() {
                    self.reset_preferences(ui);
                }
                if op != "resume-prefs" || ui.get_page().is_empty() {
                    ui.set_page(if op == "resume-prefs" { "settings" } else { op }.into());
                    self.render_tabs(ui);
                }
                ui.set_mcp_active(false);
                ui.set_lua_active(false);
                ui.set_browser(false);
                ui.set_prefs_active(true);
                self.preference_items(ui);
                ui.invoke_take_focus();
            }
        }
        Ok(())
    }
}
