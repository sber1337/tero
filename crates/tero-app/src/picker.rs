use super::*;
pub(super) fn field_logo(field: &Field) -> Image {
    match field.kind.as_str() {
        "country" => {
            Image::load_from_svg_data(brands::country(&field.value, false).2).unwrap_or_default()
        }
        "os" if !field.value.is_empty() => brands::load(brands::os(&field.value).0),
        _ => Image::default(),
    }
}
impl State {
    pub(super) fn pick(&mut self, ui: &App, op: &str, arg: &str) -> Result<()> {
        match op {
            "pick-close" => {
                ui.set_picker("".into());
                ui.set_choices(Default::default());
                return Ok(());
            }
            "pick-value" => {
                let i = ui.get_index() as usize;
                let fields = ui.get_fields();
                if let (Some(mut field), Some(value)) =
                    (fields.row_data(i), self.dialog.values.get_mut(i))
                {
                    *value = arg.into();
                    field.value = arg.into();
                    field.brand = field_logo(&field);
                    fields.set_row_data(i, field);
                }
                ui.set_picker("".into());
                ui.set_choices(Default::default());
                return Ok(());
            }
            "pick" => {
                let i: usize = arg.parse()?;
                let f = ui.get_fields().row_data(i).context("Field")?;
                ui.set_index(i as i32);
                if f.kind == "keyfile" {
                    if let Some(path) = rfd::FileDialog::new().pick_file() {
                        return self.pick(ui, "pick-value", &path.to_string_lossy());
                    }
                    return Ok(());
                }
                ui.set_picker(f.label)
            }
            "pick-filter" => (),
            _ => bail!("Picker"),
        }
        let kind = ui
            .get_fields()
            .row_data(ui.get_index() as usize)
            .context("Field")?
            .kind;
        let q = if op == "pick-filter" {
            arg.to_lowercase()
        } else {
            String::new()
        };
        let mut choices = vec![];
        match kind.as_str() {
            "os" => {
                for &(aliases, key, label) in brands::SYSTEMS {
                    if !aliases.contains(&q) && !label.to_lowercase().contains(&q) {
                        continue;
                    }
                    let pic = self
                        .icons
                        .entry(key.into())
                        .or_insert_with(|| brands::load(key))
                        .clone();
                    choices.push(Item {
                        id: label.into(),
                        title: label.into(),
                        pic,
                        ..Default::default()
                    });
                }
            }
            "country" => {
                for &(code, ru, en, data) in brands::FLAGS {
                    if matches!(code, "XX" | "PC")
                        || ![code, ru, en].iter().any(|v| v.to_lowercase().contains(&q))
                    {
                        continue;
                    }
                    let label = if self.c.prefs.ru { ru } else { en };
                    choices.push(Item {
                        id: code.into(),
                        title: format!("{label}   ·   {code}").into(),
                        pic: Image::load_from_svg_data(data).unwrap_or_default(),
                        ..Default::default()
                    })
                }
            }
            _ => {
                let options = if kind == "group" {
                    self.c.groups.clone()
                } else {
                    self.c.proxies.keys().cloned().collect()
                };
                for name in options {
                    if name.to_lowercase().contains(&q) {
                        choices.push(Item {
                            id: name.as_str().into(),
                            title: name.into(),
                            ..Default::default()
                        })
                    }
                }
            }
        }
        choices.sort_by(|a, b| a.title.as_str().cmp(b.title.as_str()));
        if q.is_empty() {
            choices.insert(
                0,
                Item {
                    title: if kind == "os" || kind == "country" {
                        self.tr("Определить автоматически", "Detect automatically")
                    } else {
                        self.tr("Нет", "None")
                    }
                    .into(),
                    ..Default::default()
                },
            )
        }
        ui.set_choices(model(choices));
        Ok(())
    }
}
