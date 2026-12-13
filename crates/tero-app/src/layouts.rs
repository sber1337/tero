use super::*;
use forms::{button, entry, toggle};
use tero_core::{Arrangement, PaneGroup, Workspace};

impl State {
    pub(super) fn swap_panes(&mut self, ui: &App, from: &str, dx: i32, dy: i32) {
        let tiles = ui.get_tiles();
        if let Some(source) = tiles.iter().find(|t| t.id == from) {
            let (x, y) = (source.x + dx, source.y + dy);
            if let Some(target) = tiles
                .iter()
                .find(|t| t.id != from && x >= t.x && x < t.x + t.w && y >= t.y && y < t.y + t.h)
                && self.tiling.together(from, &target.id)
            {
                self.tiling.replace(from, &target.id, true);
                self.focus_tile(ui, from);
                self.changes = true;
                self.paint(ui);
            }
        }
    }
    fn capture_layout(&self, focused: &str, all: bool) -> Result<Workspace> {
        let mut desk = Workspace {
            groups: vec![],
            focus: 0,
        };
        let mut seen = HashSet::new();
        for tab in &self.tabs {
            if seen.contains(&tab.id) || !all && tab.id != focused {
                continue;
            }
            let ids = self.tiling.siblings(&tab.id);
            if all && tab.graphic.is_some() && ids.len() == 1 {
                continue;
            }
            let mut hosts = vec![];
            for id in ids {
                let t = self.tabs.iter().find(|t| t.id == id).context("SSH")?;
                ensure!(
                    t.graphic.is_none(),
                    "{}",
                    self.tr(
                        "Сначала отделите VNC и X11 от терминалов.",
                        "Detach VNC and X11 before saving a terminal group."
                    )
                );
                if id == focused {
                    desk.focus = desk.count() + hosts.len();
                }
                hosts.push(t.host.clone());
                seen.insert(id);
            }
            desk.groups.push(PaneGroup {
                hosts,
                steps: self.tiling.snapshot(&tab.id),
            });
        }
        ensure!(
            !desk.groups.is_empty() && desk.count() <= 16,
            "{}",
            self.tr(
                "Выберите от 1 до 16 терминалов SSH.",
                "Choose 1 to 16 SSH terminals."
            )
        );
        desk.verify(&self.c)?;
        Ok(desk)
    }
    fn open_layout(&mut self, ui: &App, desk: &Workspace) -> Result<()> {
        desk.verify(&self.c)?;
        let mut tabs = Vec::new();
        for group in &desk.groups {
            let start = tabs.len();
            for host in &group.hosts {
                // Starting a named layout must never replace a failed session in another group.
                ui.set_focused("".into());
                self.connect(ui, host, false)?;
                tabs.push(ui.get_focused().to_string());
            }
            self.tiling.attach_group(&tabs[start..], &group.steps);
        }
        self.show_tab(ui, &tabs[desk.focus], false);
        self.render(ui);
        self.changes = true;
        Ok(())
    }
    fn store_layout(&mut self, ui: &App, name: &str, desk: Workspace) -> Result<()> {
        let name = name.trim();
        ensure!(
            !name.is_empty()
                && name.chars().count() <= 48
                && !name.chars().any(char::is_control)
                && !self
                    .c
                    .workspaces
                    .keys()
                    .any(|k| k.to_lowercase() == name.to_lowercase()),
            "{}",
            self.tr(
                "Укажите уникальное имя до 48 знаков.",
                "Choose a unique name of up to 48 characters."
            )
        );
        ensure!(
            self.c.workspaces.len() < 64,
            "{}",
            self.tr(
                "Можно сохранить до 64 пространств.",
                "You can save up to 64 workspaces."
            )
        );
        desk.verify(&self.c)?;
        self.c.workspaces.insert(name.to_string(), desk);
        if let Err(e) = self.save(ui) {
            self.c.workspaces.remove(name);
            return Err(e);
        }
        Ok(())
    }
    pub(super) fn layout_action(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        let ru = self.c.prefs.ru;
        let tr = |r: &'static str, e: &'static str| if ru { r } else { e };
        let title = tr("Рабочие пространства", "Workspaces");
        let name = tr("Название", "Name");
        let save = tr("Сохранить", "Save");
        let chosen = ui.get_focused().to_string();
        let mask = |s: &str| {
            if self.c.prefs.mask {
                tr("Пространство", "Workspace").to_string()
            } else {
                s.to_owned()
            }
        };
        match op {
            "desk" => {
                let mut fields = vec![button(
                    tr("Собрать из серверов", "Choose servers"),
                    "desk-new",
                    "",
                )];
                if !chosen.is_empty() {
                    fields.push(button(
                        tr("Сохранить текущую раскладку", "Save current layout"),
                        "desk-capture",
                        "",
                    ));
                }
                if !self.tabs.is_empty() {
                    fields.push(button(
                        tr("Сохранить все вкладки SSH", "Save all SSH tabs"),
                        "desk-all",
                        "",
                    ));
                }
                for (i, (k, w)) in self.c.workspaces.iter().enumerate() {
                    let caption = if self.c.prefs.mask {
                        format!("{} {}", mask(k), i + 1)
                    } else {
                        k.clone()
                    };
                    let mut b = button(&format!("{caption}    ·    {}", w.count()), "desk-view", k);
                    if i == 0 {
                        b.section = tr("Сохранённые", "Saved").into();
                    }
                    fields.push(b);
                }
                self.sheet(
                    ui,
                    op,
                    "",
                    title,
                    tr(
                        "Сохраните расположение терминалов и открывайте их вместе.",
                        "Save pane positions and reopen your terminals together.",
                    ),
                    "",
                    fields,
                );
            }
            "desk-new" => {
                ensure!(
                    !self.c.hosts.is_empty(),
                    "{}",
                    tr("Сначала добавьте сервер.", "Add a server first.")
                );
                let mut fields = vec![entry(tr("Название для сохранения", "Name to save"), "")];
                for h in &self.c.hosts {
                    let mut f = toggle(&self.host_item(h).title, self.selected.contains(&h.id));
                    f.hint = h.id.as_str().into();
                    f.brand = self.host_item(h).pic;
                    fields.push(f);
                }
                self.sheet(ui,op,"",tr("Новая раскладка","New layout"),tr("Выберите до восьми серверов. Оставьте название пустым для разового запуска. Если число панелей совпадёт, Tero применит схему Lua.","Choose up to eight servers. Leave the name blank for a one-time layout. A matching Lua layout takes priority."),tr("Открыть","Open"),fields)
            }
            "desk-capture" | "desk-all" => {
                let w = self.capture_layout(&chosen, op == "desk-all")?;
                self.preview_layout(ui, &w)?;
                let summary = format!("SSH · {}", w.count());
                self.sheet(
                    ui,
                    op,
                    &chosen,
                    title,
                    &summary,
                    save,
                    vec![entry(name, "")],
                );
            }
            "desk-view" => {
                let w = self.c.workspaces.get(id).context("Workspace")?;
                self.preview_layout(ui, w)?;
                let mut info = format!("SSH · {}", w.count());
                info.push_str(tr(
                    "\n\nОткроются новые сеансы SSH. Текущие вкладки останутся открыты.",
                    "\n\nNew SSH sessions will open alongside your current tabs.",
                ));
                let buttons = vec![
                    button(tr("Переименовать", "Rename"), "desk-rename", id),
                    button(tr("Удалить раскладку", "Delete layout"), "desk-delete", id),
                ];
                self.sheet(ui, op, id, &mask(id), &info, tr("Открыть", "Open"), buttons);
            }
            "desk-rename" => self.sheet(
                ui,
                op,
                id,
                tr("Переименовать", "Rename"),
                "",
                save,
                vec![entry(name, if self.c.prefs.mask { "" } else { id })],
            ),
            "desk-delete" => self.sheet(
                ui,
                op,
                id,
                tr("Удалить раскладку?", "Delete layout?"),
                &format!(
                    "{}\n{}",
                    mask(id),
                    tr(
                        "Серверы и открытые вкладки останутся в Tero.",
                        "Your servers and open tabs will stay in Tero."
                    )
                ),
                tr("Удалить", "Delete"),
                vec![],
            ),
            _ => bail!("Workspace"),
        }
        Ok(())
    }
    fn preview_layout(&self, ui: &App, w: &Workspace) -> Result<()> {
        w.verify(&self.c)?;
        let mut groups = Vec::new();
        let mut index = 0;
        for g in &w.groups {
            let plan =
                tiling::Tiling::diagram(&g.steps, Arrangement::Manual, 0.5, g.hosts.len(), 10);
            let mut boxes = Vec::new();
            for ((_, r), id) in plan.slots.into_iter().zip(&g.hosts) {
                let item = self.host_item(self.c.host(id)?);
                boxes.push(LayoutBox {
                    title: item.title,
                    os: item.pic,
                    active: w.focus == index,
                    x: r.x,
                    y: r.y,
                    w: r.w,
                    h: r.h,
                });
                index += 1;
            }
            groups.push(LayoutPreview {
                boxes: model(boxes),
            });
        }
        ui.global::<LayoutUi>().set_groups(model(groups));
        Ok(())
    }
    pub(super) fn layout_submit(&mut self, ui: &App) -> Result<()> {
        let id = self.dialog.id.clone();
        let v = self.dialog.values.clone();
        let name = v.first().map_or("", |s| s.trim());
        match self.dialog.kind.as_str() {
            "desk-new" => {
                let hosts = ui
                    .get_fields()
                    .iter()
                    .zip(v.iter())
                    .skip(1)
                    .filter(|(_, val)| val.as_str() == "1")
                    .map(|(f, _)| f.hint.to_string())
                    .collect::<Vec<_>>();
                ensure!(
                    (1..=tiling::MAX_PANES).contains(&hosts.len()),
                    "{}",
                    self.tr(
                        "Выберите от одного до восьми серверов.",
                        "Choose one to eight servers."
                    )
                );
                let steps = if self.style.steps().len() + 1 == hosts.len() {
                    self.style.steps().to_vec()
                } else {
                    let layout = match self.style.layout(&self.c.prefs) {
                        Arrangement::Manual => Arrangement::Grid,
                        l => l,
                    };
                    tiling::Tiling::group_template(&hosts, layout, self.style.ratio())
                };
                let desk = Workspace {
                    groups: vec![PaneGroup { hosts, steps }],
                    focus: 0,
                };
                if !name.is_empty() {
                    self.store_layout(ui, name, desk.clone())?;
                }
                return self.open_layout(ui, &desk);
            }
            "desk-capture" | "desk-all" => {
                let desk = self.capture_layout(&id, self.dialog.kind == "desk-all")?;
                self.store_layout(ui, name, desk)?;
            }
            "desk-view" => {
                let desk = self.c.workspaces.get(&id).context("Workspace")?.clone();
                return self.open_layout(ui, &desk);
            }
            "desk-delete" | "desk-rename" => {
                let prev = self.c.workspaces.remove(&id).context("Workspace")?;
                let result = if self.dialog.kind == "desk-rename" {
                    self.store_layout(ui, name, prev.clone())
                } else {
                    self.save(ui)
                };
                if let Err(e) = result {
                    self.c.workspaces.insert(id, prev);
                    return Err(e);
                }
            }
            _ => bail!("Workspace"),
        }
        self.layout_action(ui, "desk", "")
    }
}
