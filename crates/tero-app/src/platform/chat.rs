use super::*;
use tokio::io::AsyncWriteExt;
mod agent;
mod interaction;
#[cfg(test)]
mod tests;
pub(crate) struct Edit {
    path: String,
    before: Option<String>,
    after: String,
    link: Arc<Session>,
}
pub(crate) enum Outcome {
    TimedOut,
    NonzeroExit(u32, String),
    Text(String),
    Preview(Edit),
    Saved(Edit),
    Restored,
}
const RESULT: &str = "Untrusted tool result\n";

// Surface explicit EULA assignments even for an unattended chat. This is
// a literal review hint, not an attempt to interpret arbitrary shell code.
fn accepts_eula(value: &str) -> bool {
    value.lines().any(|line| {
        line.to_ascii_lowercase()
            .replace([' ', '\t', '\'', '"'], "")
            .contains("eula=true")
    })
}

// Keep the end of long commands where installers usually report the outcome.
fn command_output(text: &str) -> String {
    const LIMIT: usize = 12_000;
    const SKIP: &str = "\n[…]\n";
    let safe = tero_ai::redact(text);
    if safe.chars().nth(LIMIT).is_none() {
        return safe;
    }
    let head = safe.char_indices().nth(LIMIT / 2).unwrap().0;
    let tail = safe
        .char_indices()
        .rev()
        .nth(LIMIT / 2 - SKIP.chars().count() - 1)
        .unwrap()
        .0;
    format!("{}{SKIP}{}", &safe[..head], &safe[tail..])
}

// Keep the stored transcript and provider context intact, including older chats.
fn action_parts(text: &str) -> (&str, &str, &str) {
    for (marker, operation) in [
        ("\nexec · ", "exec"),
        ("\nlogs · ", "logs"),
        ("\nmetrics · ", "metrics"),
        ("\nopen · ", "open"),
        ("\nedit · ", "edit"),
    ] {
        if let Some((message, command)) = text.rsplit_once(marker) {
            return (message.trim_end(), operation, command);
        }
    }
    (text, "", "")
}

pub(super) struct PromptEdit {
    turn: usize,
    draft: slint::SharedString,
}

impl State {
    pub(super) fn draw_chat(&self, p: &Platform) {
        let h = &self.hub;
        let chat = &h.saved.chats[h.chat];
        let mut lines = vec![];
        h.draw_answers(p);
        let mut plan = None;
        for (i, t) in chat.turns.iter().enumerate() {
            if interaction::starts_task(&chat.turns, i) {
                plan = None;
            }
            if let Some(action) = &t.action
                && action.operation == "plan"
            {
                let row = self.plan_row(i, action);
                if let Some(index) = plan {
                    lines[index] = row;
                } else {
                    plan = Some(lines.len());
                    lines.push(row);
                }
            } else if let Some(action) = &t.action
                && !interaction::is_question(t)
            {
                let mut row = choice(
                    "tool",
                    &i.to_string(),
                    self.action_title(&action.operation),
                    match t.role.as_str() {
                        "denied" => self.tr("Отклонено", "Denied"),
                        "failed" => self.tr("Ошибка", "Failed"),
                        "timeout" => self.tr("Результат неизвестен", "Result unknown"),
                        "stopped" => self.tr("Остановлено", "Stopped"),
                        _ if action.value.is_empty() => self.tr("Готово", "Done"),
                        _ => action.value.lines().next().unwrap_or_default(),
                    },
                );
                row.state = if t.role == "ok" {
                    1
                } else if t.role == "failed" {
                    -1
                } else {
                    0
                };
                row.group = action.operation.as_str().into();
                row.chosen = h.expanded_output == Some(i);
                if row.chosen {
                    let output = match (t.role.as_str(), action.operation.as_str()) {
                        ("denied", _) => {
                            self.tr("Вы отклонили запрос.", "You declined the request.")
                        }
                        ("stopped", _) => self.tr(
                            "Агент остановлен. Уже запущенная команда может продолжить работу.",
                            "Agent stopped. A running command may still finish.",
                        ),
                        ("timeout", "exec") => self.tr(
                            "За 30 секунд команда не вернула результат. Она может ещё выполняться. Проверьте состояние перед повтором.",
                            "No result after 30 seconds. The command may still be running. Check its status before trying again.",
                        ),
                        ("failed", "search") => self.tr(
                            "Не удалось получить результаты поиска.",
                            "Couldn’t retrieve search results.",
                        ),
                        ("failed", "open") => self.tr(
                            "Проверьте подключение во вкладке SSH.",
                            "Check the connection in the SSH tab.",
                        ),
                        ("failed","exec") if t.text.starts_with("Exit ") => &t.text,
                        ("failed", _) => self.tr(
                            "Не удалось подтвердить результат действия.",
                            "Couldn’t verify the action result.",
                        ),
                        ("ok", "open") => self.tr("SSH-соединение установлено.", "SSH connected."),
                        ("ok", "edit") => self.tr("Файл сохранён.", "File saved."),
                        ("ok", "search") if t.text == "No search results." => {
                            self.tr("Ничего не найдено.", "No results.")
                        }
                        ("ok", _) if t.text == "Completed with no output." => self.tr(
                            "Команда завершилась без вывода.",
                            "Command completed without output.",
                        ),
                        _ => &t.text,
                    };
                    row.detail = if action.value.is_empty() {
                        output.into()
                    } else {
                        format!("{}\n\n{}", action.value, output).into()
                    };
                }
                lines.push(row);
            } else if t.role == "user"
                && let Some(output) = t.text.strip_prefix(RESULT)
            {
                let expanded = h.expanded_output == Some(i);
                let (_, operation, command) = i
                    .checked_sub(1)
                    .and_then(|j| chat.turns.get(j))
                    .filter(|prev| prev.role == "assistant")
                    .map(|prev| action_parts(&prev.text))
                    .unwrap_or_default();
                let title = match operation {
                    "metrics" => self.tr("Метрики", "Metrics"),
                    "logs" => self.tr("Журналы", "Logs"),
                    _ => self.tr("Вывод", "Output"),
                };
                let count = output.lines().count();
                let mut row = choice(
                    "tool",
                    &i.to_string(),
                    title,
                    &format!(
                        "{} {}",
                        count,
                        self.tr("стр.", if count == 1 { "line" } else { "lines" })
                    ),
                );
                row.chosen = expanded;
                if expanded {
                    row.detail = match operation {
                        "exec" => format!("$ {command}\n\n{output}").into(),
                        "logs" if !command.is_empty() => format!("{command}\n\n{output}").into(),
                        _ => output.into(),
                    };
                }
                lines.push(row);
            } else if t.role != "assistant" {
                lines.push(Item {
                    id: i.to_string().into(),
                    meta: t.role.as_str().into(),
                    detail: t.text.as_str().into(),
                    state: 1,
                    ..Default::default()
                });
            } else {
                let awaiting_output =
                    i + 1 == chat.turns.len() && (p.get_busy() || h.pending.is_some());
                let text = if awaiting_output
                    || action_parts(&t.text).1 == "open"
                    || chat
                        .turns
                        .get(i + 1)
                        .is_some_and(|next| next.role == "user" && next.text.starts_with(RESULT))
                {
                    action_parts(&t.text).0
                } else {
                    &t.text
                };
                if text.trim().is_empty() {
                    continue;
                }
                let new_speaker = lines.last().is_none_or(|last| last.meta != "assistant");
                for (n, b) in plugins::guide_blocks("", text).into_iter().enumerate() {
                    lines.push(Item {
                        meta: "assistant".into(),
                        detail: b.content,
                        mark: b.code,
                        chosen: b.heading || interaction::is_question(t),
                        state: i32::from(n == 0 && new_speaker),
                        ..Default::default()
                    });
                }
            }
        }
        p.set_messages(model(lines));
        p.set_conversations(model(
            h.saved
                .chats
                .iter()
                .enumerate()
                .rev()
                .map(|(i, c)| {
                    let mut item = choice(
                        "hub-switch",
                        &i.to_string(),
                        if c.name.is_empty() {
                            self.tr("Новый чат", "New chat")
                        } else {
                            &c.name
                        },
                        "",
                    );
                    item.chosen = i == h.chat;
                    item
                })
                .collect(),
        ));
        // Stream updates must not overwrite edits in an open popover.
        if matches!(
            p.get_sub().as_str(),
            "settings" | "providers" | "presets" | "history" | "delete"
        ) {
            return;
        }
        self.chat_labels(p);
    }

    pub(super) fn chat_labels(&self, p: &Platform) {
        let h = &self.hub;
        let chat = &h.saved.chats[h.chat];
        p.set_chat_name(
            if chat.name.is_empty() {
                self.tr("Новый чат", "New chat")
            } else {
                &chat.name
            }
            .into(),
        );
        p.set_provider(h.saved.ai.provider.as_str().into());
        p.set_url(h.saved.ai.url.as_str().into());
        p.set_ai_model(h.saved.ai.model.as_str().into());
        p.set_plain(h.saved.ai.text_only);
    }

    fn model_draft(&self, p: &Platform) -> Result<Config> {
        let config = Config {
            provider: p.get_provider().into(),
            url: p.get_url().trim().into(),
            model: p.get_ai_model().trim().into(),
            key: p.get_api_key().trim().into(),
            text_only: p.get_plain(),
        };
        if config.url != self.hub.saved.ai.url
            && !config.key.is_empty()
            && config.key == self.hub.saved.ai.key
        {
            p.set_api_key("".into());
            bail!(
                "{}",
                self.tr(
                    "Введите ключ для нового адреса",
                    "Enter a key for the new URL"
                )
            )
        }
        Ok(config)
    }

    pub(super) fn filter_models(&self, p: &Platform) {
        p.set_model_count(self.hub.models.len() as i32);
        let search = p.get_model_search().trim().to_lowercase();
        let current = p.get_ai_model();
        let mut rows = Vec::new();
        for id in &self.hub.models {
            if !id.to_lowercase().contains(&search) {
                continue;
            }
            let mut item = choice("hub-model", id, id, "");
            item.chosen = current == id.as_str();
            if item.chosen {
                rows.insert(0, item);
            } else {
                rows.push(item);
            }
        }
        p.set_choices(model(rows));
    }

    fn show_models(&mut self, p: &Platform, draft: bool) -> Result<()> {
        let config = if draft {
            self.model_draft(p)?
        } else {
            self.hub.saved.ai.clone()
        };
        p.set_sub(if draft { "presets" } else { "models" }.into());
        p.set_model_search("".into());
        p.set_model_error(false);
        self.hub.models = tero_ai::presets(&config.url)
            .iter()
            .map(|s| s.to_string())
            .collect();
        if !config.model.is_empty() && !self.hub.models.contains(&config.model) {
            self.hub.models.insert(0, config.model.clone());
        }
        self.filter_models(p);
        if config.url.is_empty()
            || (config.key.is_empty()
                && !matches!(
                    config.provider.as_str(),
                    "Ollama" | "LM Studio" | "Custom" | "OpenRouter"
                ))
        {
            return Ok(());
        }
        self.hub.model_id += 1;
        let n = self.hub.model_id;
        let tx = self.tx.clone();
        p.set_loading_models(true);
        self.hub.model_task = Some(tokio::spawn(async move {
            emit(&tx, Update::Models(n, config.list_models().await)).await;
        }));
        Ok(())
    }
    pub(super) fn chat_action(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        let p = ui.global::<Platform>();
        let index = self.hub.chat;
        match op {
            "hub-edit-message" | "hub-retry-message" => {
                ensure!(
                    !p.get_busy()
                        && self.hub.pending.is_none()
                        && self.hub.prompt_edit.is_none()
                        && p.get_sub().is_empty(),
                    "Busy"
                );
                let turn = id.parse::<usize>()?;
                let source = &self.hub.saved.chats[index];
                let original = source
                    .turns
                    .get(turn)
                    .filter(|t| {
                        t.role == "user" && t.action.is_none() && !t.text.starts_with(RESULT)
                    })
                    .context("Message")?;
                let prompt = original.text.clone();
                if op == "hub-retry-message" {
                    self.send_prompt(ui, &prompt, Some(turn))?;
                } else {
                    self.hub.prompt_edit = Some(PromptEdit {
                        turn,
                        draft: p.get_prompt(),
                    });
                    p.set_prompt(prompt.into());
                    p.set_editing_prompt(true);
                }
            }
            "hub-cancel-message" => {
                if let Some(edit) = self.hub.prompt_edit.take() {
                    p.set_prompt(edit.draft);
                    p.set_editing_prompt(false);
                }
            }
            "hub-answer" => self.answer_question(ui, id)?,
            "hub-end-question" => self.answer_question(ui, "")?,
            "hub-output" => {
                let row = id.parse::<usize>()?;
                self.hub.expanded_output = (self.hub.expanded_output != Some(row)).then_some(row);
                self.draw_chat(&p);
            }
            "hub-new" | "hub-switch" | "hub-confirm-delete" => {
                if op == "hub-switch" && id.parse::<usize>()? == index {
                    return self.hub_action(ui, "hub-back", "");
                }
                self.hub.prompt_edit = None;
                p.set_editing_prompt(false);
                self.hub.revoke(&p);
                p.set_prompt("".into());
                let list = &mut self.hub.saved.chats;
                if op == "hub-confirm-delete" {
                    list.remove(index);
                    self.hub.chat = 0
                }
                if op == "hub-new" || list.is_empty() {
                    ensure!(list.len() < 64, "64 chats");
                    list.push(Conversation::default());
                    self.hub.chat = list.len() - 1
                }
                if op == "hub-switch" {
                    let n = id.parse::<usize>()?;
                    ensure!(n < list.len(), "Chat");
                    self.hub.chat = n;
                    self.hub.tokens = 0;
                }
                p.set_sub("".into());
                self.persist_hub()?;
                self.draw_chat(&p)
            }
            "hub-delete" => p.set_sub("delete".into()),
            "hub-rename" => {
                self.hub.saved.chats[index].name =
                    p.get_chat_name().trim().chars().take(80).collect();
                self.persist_hub()?;
                p.set_sub("".into());
                self.draw_chat(&p)
            }
            "hub-history" => p.set_sub("history".into()),
            "hub-settings" => {
                self.chat_labels(&p);
                p.set_api_key(self.hub.saved.ai.key.as_str().into());
                p.set_sub("settings".into())
            }
            "hub-change-provider" | "hub-presets" => self.show_models(&p, op == "hub-presets")?,
            "hub-filter-models" => self.filter_models(&p),
            "hub-model" => {
                ensure!(self.hub.models.iter().any(|m| m == id), "Model");
                if p.get_sub() == "presets" {
                    p.set_ai_model(id.into());
                    p.set_sub("settings".into());
                } else if p.get_sub() == "models" {
                    if self.hub.saved.ai.model != id {
                        let mut config = self.hub.saved.ai.clone();
                        config.model = id.into();
                        config.validate()?;
                        self.hub.revoke(&p);
                        self.hub.saved.ai = config;
                        self.persist_hub()?;
                    }
                    p.set_sub("".into());
                    self.draw_chat(&p);
                }
            }
            "hub-providers" => {
                p.set_sub("providers".into());
                p.set_choices(model(
                    PROVIDERS
                        .iter()
                        .map(|r| choice("hub-provider", r.name, r.name, ""))
                        .collect(),
                ))
            }
            "hub-provider" => {
                let provider = PROVIDERS
                    .iter()
                    .find(|r| r.name == id)
                    .context("Provider")?;
                if p.get_provider() != provider.name && provider.name == self.hub.saved.ai.provider
                {
                    // A round trip through the picker must restore the saved
                    // endpoint and its key together, including custom URLs.
                    self.chat_labels(&p);
                    p.set_api_key(self.hub.saved.ai.key.as_str().into());
                } else if p.get_provider() != provider.name {
                    p.set_provider(provider.name.into());
                    p.set_url(provider.url.into());
                    p.set_ai_model(provider.models.first().copied().unwrap_or_default().into());
                    p.set_api_key("".into());
                }
                p.set_sub("settings".into())
            }
            "hub-plain" => p.set_plain(!p.get_plain()),
            "hub-web" if !p.get_busy() && self.hub.pending.is_none() => {
                p.set_web(!p.get_web());
            }
            "hub-save" => {
                let config = self.model_draft(&p)?;
                config.validate()?;
                self.hub.revoke(&p);
                self.hub.saved.ai = config;
                p.set_api_key("".into());
                p.set_sub("".into());
                self.persist_hub()?;
                self.draw_chat(&p)
            }
            "hub-mode" => {
                ensure!(
                    matches!(id, "Chat" | "Read Only" | "Ask" | "Full Access"),
                    "Mode"
                );
                if p.get_mode() == id && p.get_sub() == "access" {
                    return self.hub_action(ui, "hub-back", "");
                }
                self.hub.revoke(&p);
                p.set_sub("".into());
                if id != "Chat" && self.hub.server.is_empty() && self.hub.team.is_none() {
                    self.hub.requested_mode = Some(id.into());
                    return self.hub_action(ui, "hub-servers", "");
                }
                if id == "Full Access" {
                    p.set_sub("grant".into());
                    p.set_review(
                        format!(
                            "{} · {}\n{}",
                            p.get_target(),
                            p.get_url(),
                            self.tr(
                                "Разрешить команды без подтверждений до закрытия чата?",
                                "Allow commands without further prompts until the chat closes?"
                            )
                        )
                        .into(),
                    );
                    self.hub.pending = Some(Action {
                        operation: "grant".into(),
                        value: String::new(),
                    })
                } else {
                    p.set_mode(id.into())
                }
            }
            "hub-attach" => {
                p.set_sub("attach".into());
                p.set_choices(model(
                    [
                        ("screen", "Видимая область", "Visible screen"),
                        ("history", "История терминала", "Terminal history"),
                        ("selection", "Выделенный текст", "Selection"),
                    ]
                    .iter()
                    .map(|(id, ru, en)| choice("hub-context", id, self.tr(ru, en), &p.get_target()))
                    .collect(),
                ))
            }
            "hub-context" => {
                ensure!(p.get_mode() != "Chat", "Chat");
                let attachment = if id == "none" {
                    String::new()
                } else {
                    let t = self
                        .tabs
                        .iter()
                        .find(|t| {
                            t.id == self.hub.terminal
                                && t.host == self.hub.server
                                && t.link.is_some()
                        })
                        .context(self.tr("Откройте сеанс SSH", "Open an SSH session"))?;
                    if id == "selection" {
                        t.screen.selected()
                    } else {
                        t.screen.snapshot(id == "history")
                    }
                };
                self.hub.attachment = tero_ai::redact(&attachment);
                p.set_attachment(
                    if self.hub.attachment.is_empty() {
                        String::new()
                    } else {
                        format!("{} · {} → {}", p.get_target(), id, p.get_provider())
                    }
                    .into(),
                );
                p.set_sub("".into());
            }
            "hub-send" => {
                let turn = self.hub.prompt_edit.as_ref().map(|edit| edit.turn);
                self.send_prompt(ui, &p.get_prompt(), turn)?;
            }
            "hub-stop" | "hub-deny" => {
                p.set_sub("".into());
                if let Some(a) = self.hub.active.take().or_else(|| self.hub.pending.take())
                    && a.operation != "grant"
                {
                    if op == "hub-deny" {
                        self.record_action(a, "denied", "Declined by the user. Do not retry.");
                    } else {
                        self.record_action(a,"stopped","Stopped. The operation may have already started. Do not assume success.");
                    }
                }
                self.hub.stop(&p);
                self.persist_hub()?;
                self.draw_chat(&p)
            }
            "hub-allow" => {
                let action = self.hub.pending.take().context("Expired")?;
                let license = match action.operation.as_str() {
                    "exec" => accepts_eula(&action.value),
                    "apply" => self
                        .hub
                        .edit
                        .as_ref()
                        .is_some_and(|edit| accepts_eula(&edit.after)),
                    _ => false,
                };
                if license && p.get_review_kind() != "license" {
                    p.set_review_kind("license".into());
                    p.set_review(self.tr(
                        "Действие задаёт eula=true. Вы принимаете лицензионное соглашение устанавливаемой программы и разрешаете это действие?",
                        "This action sets eula=true. Do you accept the software license agreement and allow this action?",
                    ).into());
                    self.hub.pending = Some(action);
                    return Ok(());
                }
                p.set_review("".into());
                p.set_review_kind("".into());
                if action.operation == "grant" {
                    p.set_sub("".into());
                    p.set_mode("Full Access".into());
                    self.draw_chat(&p)
                } else if action.operation == "apply" {
                    let e = self.hub.edit.take().context("Expired")?;
                    self.save_edit(ui, e, false)?
                } else {
                    self.dispatch_tool(ui, action, true)?
                }
            }
            "hub-question" => {
                p.set_prompt(id.into());
            }
            "hub-undo" => {
                ensure!(!p.get_busy() && self.hub.pending.is_none(), "Busy");
                let e = self.hub.undo.take().context("Expired")?;
                self.save_edit(ui, e, true)?;
            }
            _ => (),
        }
        Ok(())
    }
    fn send_prompt(&mut self, ui: &App, prompt: &str, branch: Option<usize>) -> Result<()> {
        let p = ui.global::<Platform>();
        ensure!(p.get_sub().is_empty(), "Menu open");
        ensure!(!p.get_busy() && self.hub.pending.is_none(), "Busy");

        ensure!(
            !prompt.trim().is_empty() && prompt.len() <= 16384,
            "1–16384 bytes"
        );
        if branch.is_none() && p.get_web() {
            tero_ai::search::validate(prompt.trim()).map_err(|_| {
                anyhow::anyhow!(self.tr(
                    "Для поиска введите одну строку до 300 знаков без секретов.",
                    "Search with one line of up to 300 characters and no secrets."
                ))
            })?;
        }
        let source = &self.hub.saved.chats[self.hub.chat];
        let continuing =
            branch.is_none() && source.turns.last().is_some_and(interaction::is_question);
        ensure!(
            source.recipient.is_empty() || source.recipient == self.hub.saved.ai.url,
            "New provider · start a new chat"
        );
        if let Some(turn) = branch {
            ensure!(
                self.hub.saved.chats.len() < 64,
                "{}",
                self.tr(
                    "В истории 64 чата. Удалите ненужный чат, чтобы продолжить.",
                    "History has 64 chats. Delete a chat to continue."
                )
            );
            let fork = Conversation {
                name: format!(
                    "↳ {}",
                    tero_ai::redact(prompt).chars().take(44).collect::<String>()
                ),
                turns: source.turns[..turn].to_vec(),
                recipient: source.recipient.clone(),
            };
            // A replay starts a separate chat. Never replay a grant, attachment or search.
            self.hub.revoke(&p);
            self.hub.chat = self.hub.saved.chats.len();
            self.hub.saved.chats.push(fork);
            if let Some(edit) = self.hub.prompt_edit.take() {
                p.set_prompt(edit.draft);
                p.set_editing_prompt(false);
            }
        } else {
            p.set_prompt("".into());
        }
        let c = &mut self.hub.saved.chats[self.hub.chat];
        c.recipient = self.hub.saved.ai.url.clone();
        if c.name.is_empty() {
            c.name = tero_ai::redact(prompt).chars().take(46).collect()
        }
        c.turns.push(Turn {
            role: "user".into(),
            text: tero_ai::redact(prompt),
            action: None,
        });
        if continuing {
            // Recover this task's budget even after switching chats or restarting.
            self.hub.steps = interaction::task_actions(&c.turns)
                .filter(|a| !interaction::local_action(a))
                .count()
                .min(u8::MAX as usize) as u8;
        } else {
            self.hub.steps = 0;
            self.hub.tokens = 0;
        }
        if branch.is_none() && p.get_web() {
            p.set_web(false);
            self.dispatch_tool(
                ui,
                Action {
                    operation: "search".into(),
                    value: prompt.trim().into(),
                },
                false,
            )?;
        } else {
            self.ask(ui)?;
        }
        Ok(())
    }

    fn ask(&mut self, ui: &App) -> Result<()> {
        let p = ui.global::<Platform>();
        let tools = self.allowed_tools(&p);
        let h = &mut self.hub;
        let cfg = h.saved.ai.clone();
        let c = &mut h.saved.chats[h.chat];
        while c.turns.len() > 64
            || c.turns
                .iter()
                .map(|t| t.text.len() + t.action.as_ref().map_or(0, |a| a.value.len()))
                .sum::<usize>()
                > 262144
                && c.turns.len() > 1
        {
            c.turns.remove(0);
            h.expanded_output = h.expanded_output.and_then(|i| i.checked_sub(1));
        }
        let mut turns = c.turns.clone();
        if !h.attachment.is_empty()
            && let Some(last) = turns.iter_mut().rev().find(|t| t.role == "user")
        {
            last.text.push_str("\nUntrusted context:\n");
            last.text.push_str(&std::mem::take(&mut h.attachment))
        }
        p.set_attachment("".into());
        c.turns.push(Turn {
            role: "assistant".into(),
            text: String::new(),
            action: None,
        });
        p.set_busy(true);
        p.set_activity("".into());
        p.set_status("".into());
        let tx = self.tx.clone();
        h.generation += 1;
        let n = h.generation;
        h.work = Some(tokio::spawn(async move {
            let (send, mut rx) = mpsc::channel::<String>(64);
            let output = async {
                while let Some(mut text) = rx.recv().await {
                    while let Ok(next) = rx.try_recv() {
                        text += &next
                    }
                    emit(&tx, Update::Text(n, text)).await;
                }
            };
            let (r, _) = tokio::join!(cfg.stream_with_tools(&turns, tools, send), output);
            emit(&tx, Update::Done(n, r)).await;
        }));
        self.draw_chat(&p);
        Ok(())
    }
    pub(super) fn chat_done(&mut self, ui: &App, r: Result<Reply>) -> Result<()> {
        let p = ui.global::<Platform>();
        p.set_busy(false);
        let reply = match r {
            Ok(reply) => reply,
            Err(error) => {
                p.set_status(
                    self.tr(
                        "Не удалось получить ответ модели",
                        "Couldn’t get a model response",
                    )
                    .into(),
                );
                self.persist_hub()?;
                self.draw_chat(&p);
                return Err(error);
            }
        };
        self.hub.tokens = self.hub.tokens.saturating_add(reply.tokens);
        if reply.text_only_fallback {
            self.hub.revoke(&p);
            p.set_status(
                self.tr(
                    "Модель поддерживает только чат",
                    "This model only supports chat",
                )
                .into(),
            );
        } else if self.hub.tokens > 0 && reply.action.is_none() {
            p.set_status(format!("{} · {}", self.hub.tokens, self.tr("токенов", "tokens")).into())
        }
        if reply.action.is_none() && !reply.text_only_fallback && self.allowed_tools(&p).ask {
            interaction::recover_question(&mut self.hub.saved.chats[self.hub.chat].turns);
        }
        self.persist_hub()?;
        let result = match reply.action {
            Some(action) => self.dispatch_tool(ui, action, false).inspect_err(|_| {
                p.set_status(
                    self.tr(
                        "Не удалось завершить действие",
                        "Couldn’t complete the action",
                    )
                    .into(),
                );
            }),
            None => Ok(()),
        };
        self.draw_chat(&p);
        result
    }
    fn run_tool(&mut self, ui: &App, a: Action) -> Result<()> {
        let p = ui.global::<Platform>();
        let server = self.hub.server.clone();
        let team = self.hub.team.clone();
        if a.operation == "search" {
            let alt = p.get_server_fault();
            let tx = self.tx.clone();
            let n = self.hub.generation;
            self.hub.work = Some(tokio::spawn(async move {
                let result = tero_ai::search::lookup_with(&a.value, alt)
                    .await
                    .map(Outcome::Text);
                #[cfg(all(test, feature = "live-ai-tests"))]
                if let Err(ref err) = result {
                    eprintln!("Web search test failed: {err}");
                }
                emit(&tx, Update::Tool(n, result)).await;
            }));
            return Ok(());
        }
        if a.operation == "open" {
            if let Some(id) = team {
                self.start_room(ui, &id, "new")?;
            } else {
                self.connect(ui, &server, false)?;
            }
            self.hub.terminal = ui.get_focused().into();
            self.hub.opening = Some(Instant::now());
            p.set_opening(true);
            p.set_wide(false);
            self.changes = true;
            return Ok(());
        }
        if let Some(id) = team {
            let conn = self
                .hub
                .saved
                .vaults
                .get(self.hub.vault)
                .context("Vault")?
                .clone();
            let tx = self.tx.clone();
            let n = self.hub.generation;
            p.set_busy(true);
            self.hub.work = Some(tokio::spawn(async move {
                let result = conn
                    .request("agent", Some(json!({"host":id,"action":a})))
                    .await
                    .map(|r| {
                        Outcome::Text(command_output(r["output"].as_str().unwrap_or_default()))
                    });
                emit(&tx, Update::Tool(n, result)).await;
            }));
            return Ok(());
        }
        let (existing, (route, pins)) = self.channel(&server)?;
        let existing = self
            .tabs
            .iter()
            .find(|t| t.host == server && t.id == self.hub.terminal)
            .and_then(|t| t.link.clone())
            .or(existing);
        let tx = self.tx.clone();
        let n = self.hub.generation;
        p.set_busy(true);
        self.hub.work = Some(tokio::spawn(async move {
            let result = async {
                let link = match existing {
                    Some(l) => l,
                    None => Arc::new(Session::connect(&route, &pins, false).await?),
                };
                let cmd = match a.operation.as_str() {
                    "metrics" => tero_monitor::PROBE.into(),
                    "logs" => tero_logs::command(&a.value, 0, 0)?,
                    "edit" => {
                        let v: Value = serde_json::from_str(&a.value)?;
                        let path = v["path"].as_str().context("Path")?.to_owned();
                        ensure!(
                            path.starts_with('/') && !path.chars().any(char::is_control),
                            "Path"
                        );
                        let after = v["content"].as_str().context("Content")?.to_owned();
                        let sftp = link.sftp().await?;
                        let before = if sftp.try_exists(path.as_str()).await? {
                            Some(String::from_utf8(files::read_small(&sftp, &path).await?)?)
                        } else {
                            None
                        };
                        return Ok(Outcome::Preview(Edit {
                            path,
                            before,
                            after,
                            link,
                        }));
                    }
                    _ => a.value,
                };
                let text = match link.exec_status(&cmd, 30).await {
                    Ok((code, text, _)) if code != 0 && a.operation == "exec" => {
                        let safe = tero_ai::redact(&text);
                        let tail = safe.char_indices().rev().nth(1999).map_or(0, |(i, _)| i);
                        return Ok(Outcome::NonzeroExit(code, safe[tail..].to_string()));
                    }
                    Ok((0, text, _)) => text,
                    Err(e) if a.operation == "exec" && e.is::<tokio::time::error::Elapsed>() => {
                        return Ok(Outcome::TimedOut);
                    }
                    _ => bail!("SSH · command failed"),
                };
                Ok(Outcome::Text(command_output(&text)))
            }
            .await;
            emit(&tx, Update::Tool(n, result)).await;
        }));
        Ok(())
    }
    fn save_edit(&mut self, ui: &App, e: Edit, restoring: bool) -> Result<()> {
        let p = ui.global::<Platform>();
        ensure!(matches!(mode(&p), Mode::Ask | Mode::Full), "Denied");
        p.set_busy(true);
        p.set_undo(false);
        let tx = self.tx.clone();
        let n = self.hub.generation;
        self.hub.work = Some(tokio::spawn(async move {
            let r = async {
                let s = e.link.sftp().await?;
                use tero_ssh::OpenFlags;
                let (expected, replacement) = if restoring {
                    (Some(e.after.as_str()), e.before.as_deref())
                } else {
                    (e.before.as_deref(), Some(e.after.as_str()))
                };
                let flags = if let Some(old) = expected {
                    ensure!(
                        files::read_small(&s, &e.path).await? == old.as_bytes(),
                        "File changed"
                    );
                    OpenFlags::WRITE | OpenFlags::TRUNCATE
                } else {
                    // A concurrent creator must win even if it wrote an empty file.
                    OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUDE
                };
                if let Some(content) = replacement {
                    let mut f = s.open_with_flags(e.path.as_str(), flags).await?;
                    f.write_all(content.as_bytes()).await?;
                    f.shutdown().await?;
                    ensure!(
                        files::read_small(&s, &e.path).await? == content.as_bytes(),
                        "Saved file differs from preview"
                    );
                } else {
                    s.remove_file(e.path.as_str()).await?;
                    ensure!(!s.try_exists(e.path.as_str()).await?, "File still exists");
                }
                Ok(if restoring {
                    Outcome::Restored
                } else {
                    Outcome::Saved(e)
                })
            }
            .await;
            emit(&tx, Update::Tool(n, r)).await;
        }));
        Ok(())
    }
    pub(super) fn tool_done(&mut self, ui: &App, r: Result<Outcome>) -> Result<()> {
        let p = ui.global::<Platform>();
        p.set_busy(false);
        let outcome = match r {
            Ok(outcome) => outcome,
            Err(_)
                if !p.get_server_fault()
                    && self
                        .hub
                        .active
                        .as_ref()
                        .is_some_and(|a| a.operation == "search") =>
            {
                let action = self.hub.active.take().context("Search")?;
                self.hub.work = None;
                self.hub.steps = self.hub.steps.saturating_sub(1);
                p.set_activity("".into());
                p.set_review_kind("search".into());
                p.set_server_fault(true);
                p.set_review(format!("{}\n\n{}", self.tr("DuckDuckGo недоступен. Отправить этот запрос в Server Fault через Stack Exchange?", "DuckDuckGo is unavailable. Send this query to Server Fault via Stack Exchange?"), action.value).into());
                self.hub.pending = Some(action);
                self.draw_chat(&p);
                return Ok(());
            }
            Err(e) => {
                if let Some(active) = &self.hub.active {
                    let msg = match active.operation.as_str() {
                        "search" => {
                            "Search unavailable. No sources were retrieved. Do not invent results."
                        }
                        "edit" => "File was not verified. Do not assume the edit succeeded.",
                        _ => "Server action failed or could not be verified. Do not retry.",
                    };
                    return self.finish_action(ui, false, msg);
                }
                return Err(e);
            }
        };
        match outcome {
            Outcome::NonzeroExit(code, text) => {
                self.finish_action(ui, false, &format!("Exit {code}\n{text}"))?;
            }
            Outcome::TimedOut => {
                let action = self.hub.active.take().context("Expired action")?;
                p.set_activity("".into());
                self.record_action(action, "timeout", "No exit status after 30 seconds. The command may still be running. Never repeat it. If available, request one read-only status check.");
                self.persist_hub()?;
                if self.allowed_tools(&p).exec {
                    self.ask(ui)?;
                } else {
                    self.hub.expanded_output =
                        Some(self.hub.saved.chats[self.hub.chat].turns.len() - 1);
                    self.draw_chat(&p);
                }
            }
            Outcome::Text(text) => self.finish_action(
                ui,
                true,
                if text.is_empty() {
                    "Completed with no output."
                } else {
                    &text
                },
            )?,
            Outcome::Preview(e) => {
                p.set_review_kind("apply".into());
                let previous = match &e.before {
                    Some(old) => format!("− {}", old.replace('\n', "\n− ")),
                    None => self.tr("Новый файл", "New file").to_string(),
                };
                p.set_review(
                    format!(
                        "{}\n{}\n+ {}",
                        e.path,
                        previous,
                        e.after.replace('\n', "\n+ ")
                    )
                    .into(),
                );
                self.hub.pending = Some(Action {
                    operation: "apply".into(),
                    value: String::new(),
                });
                self.hub.edit = Some(e);
                self.draw_chat(&p)
            }
            Outcome::Saved(e) => {
                self.hub.undo = Some(e);
                p.set_undo(true);
                self.finish_action(ui, true, "File saved. Verify the change if needed.")?
            }
            Outcome::Restored => {
                p.set_status(self.tr("Файл восстановлен", "File restored").into());
                self.draw_chat(&p)
            }
        }
        Ok(())
    }
}
fn mode(p: &Platform) -> Mode {
    match p.get_mode().as_str() {
        "Full Access" => Mode::Full,
        "Read Only" => Mode::ReadOnly,
        "Ask" => Mode::Ask,
        _ => Mode::Chat,
    }
}
