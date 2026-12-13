use super::*;
use tero_core::FolderStyle;

const ICONS: &[&str] = &[
    "folder", "server", "terminal", "network", "branch", "grid", "star", "key", "pulse", "command",
];

impl State {
    pub(super) fn folder_mark(&self, name: &str) -> (Image, Color) {
        let style = self.c.folder_styles.get(name);
        let tint = style
            .and_then(|s| profile::color(&s.color).ok())
            .unwrap_or(0xa1a1a1);
        let kind = style
            .map(|s| s.icon.as_str())
            .filter(|k| ICONS.contains(k))
            .unwrap_or("folder");
        (
            self.icons.get(kind).cloned().unwrap_or_else(|| icon(kind)),
            Color::from_argb_encoded(0xff000000 | tint),
        )
    }

    pub(super) fn organize(&self, hosts: &mut [&Host], include_empty: bool) -> ModelRc<Folder> {
        if self.nav != "all" || self.c.flat_catalog || self.c.groups.is_empty() || hosts.is_empty()
        {
            return Default::default();
        }
        let order: HashMap<_, _> = self
            .c
            .groups
            .iter()
            .enumerate()
            .map(|(i, g)| (g.as_str(), i))
            .collect();
        let rank = |h: &&Host| {
            order
                .get(h.group.as_str())
                .copied()
                .unwrap_or(self.c.groups.len())
        };
        hosts.sort_by_key(rank);
        let mut blocks = Vec::new();
        let mut start = 0;
        for (i, name) in self
            .c
            .groups
            .iter()
            .map(String::as_str)
            .chain([""])
            .enumerate()
        {
            let count = hosts[start..].iter().take_while(|h| rank(h) == i).count();
            if count == 0 && (!include_empty || name.is_empty()) {
                continue;
            }
            let (icon, tint) = self.folder_mark(name);
            let title = if name.is_empty() {
                self.tr("Без папки", "Unfiled")
            } else {
                name
            };
            blocks.push(Folder {
                id: name.into(),
                title: title.into(),
                icon,
                tint,
                start: start as i32,
                count: count as i32,
            });
            start += count;
        }
        model(blocks)
    }

    pub(super) fn delete_folder(&mut self, ui: &App, name: &str) -> Result<()> {
        let mut next = self.c.clone();
        ensure!(next.remove_folder(name), "Folder");
        if let Some(db) = &self.db {
            db.save(&next)?;
        }
        self.c = next;
        if self.nav.strip_prefix("g:") == Some(name) {
            self.nav = "all".into();
            self.only_live = false;
            ui.set_query("".into());
        }
        self.over.clear();
        self.dismiss(ui);
        self.render(ui);
        Ok(())
    }

    pub(super) fn save_folder_style(
        &mut self,
        ui: &App,
        name: String,
        values: &[String],
    ) -> Result<()> {
        ensure!(self.c.groups.contains(&name), "Folder");
        let color = values[0].trim();
        ensure!(
            profile::color(color).is_ok(),
            "{}",
            self.tr(
                "Укажите цвет в формате #RRGGBB",
                "Enter a color in #RRGGBB format"
            )
        );
        ensure!(ICONS.contains(&values[1].as_str()), "Icon");
        let next = FolderStyle {
            color: color.to_uppercase(),
            icon: values[1].clone(),
        };
        let old = self.c.folder_styles.insert(name.clone(), next);
        if let Err(err) = self.save(ui) {
            self.c.folder_styles.remove(&name);
            if let Some(old) = old {
                self.c.folder_styles.insert(name, old);
            }
            return Err(err);
        }
        self.dismiss(ui);
        Ok(())
    }
}

// One extra row per folder accounts for the title and space between frames.
pub(super) fn visible_row(
    blocks: ModelRc<Folder>,
    columns: i32,
    index: i32,
    step: i32,
    header: i32,
) -> i32 {
    let cols = columns.max(1);
    let mut row = 0;
    for block in blocks.iter() {
        row += header;
        if index < block.start + block.count {
            return row + (index - block.start) / cols * step;
        }
        row += (block.count + cols - 1) / cols * step;
    }
    index / cols * step
}

pub(super) fn neighbor(blocks: ModelRc<Folder>, cols: usize, index: usize, forward: bool) -> usize {
    let rows = blocks
        .iter()
        .flat_map(|b| {
            let end = (b.start + b.count) as usize;
            (b.start as usize..end)
                .step_by(cols)
                .map(move |start| start..(start + cols).min(end))
        })
        .collect::<Vec<_>>();
    let Some(i) = rows.iter().position(|row| row.contains(&index)) else {
        return index;
    };
    let next = if forward { i + 1 } else { i.saturating_sub(1) };
    rows.get(next)
        .map_or(index, |r| (r.start + index - rows[i].start).min(r.end - 1))
}
