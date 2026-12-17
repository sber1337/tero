use super::*;
use tero_ai::Tools;

const STEP_LIMIT: u8 = 12;
const REVIEWED_PLAN_LIMIT: u8 = 28;
const MAX_EXIT_FAILURES: usize = 3;
const INTERACTION_LIMIT: usize = 12;
const OPEN_TIMEOUT: Duration = Duration::from_secs(120);

// Streaming inserts an assistant turn before dispatch and approval.
fn last_event(history: &[Turn]) -> Option<&Turn> {
    history
        .iter()
        .rev()
        .find(|t| t.role != "assistant" || t.action.is_some())
}

// Keep an explicit one-command budget across plan updates and answers.
// Only inspect the initiating user turn, never tool results or pasted context.
fn command_budget_used(history: &[Turn]) -> bool {
    let Some(start) = (0..history.len())
        .rev()
        .find(|&i| super::interaction::starts_task(history, i))
    else {
        return false;
    };
    if !history[start + 1..]
        .iter()
        .any(|t| t.action.as_ref().is_some_and(|a| a.operation == "exec"))
    {
        return false;
    }
    let prompt = history[start].text.to_lowercase();
    let request = prompt
        .split("\nuntrusted context:")
        .next()
        .unwrap_or_default();
    [
        "ровно одной командой",
        "только одну команду",
        "один раз выполни",
        "выполни один раз",
        "exactly one command",
        "only one command",
        "run once",
        "execute once",
    ]
    .iter()
    .any(|phrase| request.contains(phrase))
        || request.split(['.', '!', '?', '\n']).any(|s| {
            let s = s.trim();
            (s.ends_with(" once")
                && s.split_whitespace()
                    .any(|w| matches!(w, "exec" | "execute" | "run")))
                || (s.ends_with(" один раз") && (s.contains("выполни") || s.contains("запусти")))
        })
}

fn step_limit(history: &[Turn], mode: Mode) -> u8 {
    if mode == Mode::Ask && super::interaction::task_actions(history).any(|a| a.operation == "plan")
    {
        REVIEWED_PLAN_LIMIT
    } else {
        STEP_LIMIT
    }
}

// A confirmed exit is different from a lost connection or an unknown outcome.
// Only offer another reviewed command. Never retry under an unattended grant.
fn can_revise(history: &[Turn], mode: Mode) -> bool {
    if mode != Mode::Ask {
        return false;
    }
    if last_event(history)
        .is_some_and(|t| t.action.as_ref().is_some_and(|a| a.operation == "search"))
    {
        return super::interaction::task_actions(history).any(|a| a.operation == "plan");
    }
    let failed = |t: &Turn| {
        t.role == "failed"
            && t.action.as_ref().is_some_and(|a| a.operation == "exec")
            && t.text.starts_with("Exit ")
    };
    last_event(history).is_some_and(failed)
        && history
            .iter()
            .enumerate()
            .rev()
            .take_while(|(i, _)| !super::interaction::starts_task(history, *i))
            .filter(|(_, t)| failed(t))
            .count()
            < MAX_EXIT_FAILURES
}

impl State {
    pub(super) fn action_title(&self, op: &str) -> &'static str {
        match op {
            "open" => self.tr("Подключение SSH", "SSH connection"),
            "exec" => self.tr("Команда", "Command"),
            "edit" => self.tr("Правка файла", "File edit"),
            "apply" => self.tr("Сохранить изменения", "Save changes"),
            "logs" => self.tr("Журналы", "Logs"),
            "metrics" => self.tr("Метрики", "Metrics"),
            "search" => self.tr("Поиск в интернете", "Web search"),
            _ => self.tr("Действие", "Action"),
        }
    }

    pub(super) fn allowed_tools(&self, p: &Platform) -> Tools {
        let h = &self.hub;
        let history = &h.saved.chats[h.chat].turns;
        if h.steps >= step_limit(history, mode(p)) || command_budget_used(history) {
            return Tools::default();
        }
        let failed = last_event(history).is_some_and(|t| t.role == "failed");
        if failed && !can_revise(history, mode(p)) {
            return Tools::default();
        }
        let mut tools = Tools::for_mode(mode(p));
        tools.ask = !h.saved.ai.text_only
            && super::interaction::task_actions(history)
                .filter(|a| super::interaction::local_action(a))
                .count()
                < INTERACTION_LIMIT;
        // A plan update needs actual progress or a user reply in between.
        tools.plan = tools.ask
            && !history
                .last()
                .is_some_and(|t| t.action.as_ref().is_some_and(|a| a.operation == "plan"));
        if let Some(id) = &h.team {
            let rights = h.remote["hosts"]
                .as_array()
                .and_then(|hosts| hosts.iter().find(|r| r["id"] == *id))
                .and_then(|r| r["rights"].as_array());
            let can = |right: &str| rights.is_some_and(|v| v.iter().any(|r| r == right));
            if !can("ai") || h.saved.paused {
                return Tools::default();
            }
            tools.exec &= can("ssh");
            tools.metrics &= can("monitor");
            tools.logs &= can("logs");
            tools.open &= can("ssh") && h.channels.len() < 16;
            tools.edit = false;
        }
        if failed {
            return Tools {
                exec: tools.exec,
                ask: tools.ask,
                ..Tools::default()
            };
        }
        // An unknown exit status never triggers an unattended follow-up.
        if last_event(history).is_some_and(|t| t.role == "timeout") {
            return Tools {
                exec: tools.exec && mode(p) == Mode::Ask,
                ..Tools::default()
            };
        }
        if super::interaction::task_actions(history).any(|a| a.operation == "open") {
            tools.open = false;
        }
        tools
    }

    pub(super) fn record_action(&mut self, mut a: Action, state: &str, text: &str) {
        a.value = match a.operation.as_str() {
            "open" | "metrics" => String::new(),
            "edit" => serde_json::from_str::<Value>(&a.value)
                .ok()
                .and_then(|v| v["path"].as_str().map(tero_ai::redact))
                .unwrap_or_default(),
            _ => tero_ai::redact(&a.value),
        };
        let h = &mut self.hub;
        h.saved.chats[h.chat].turns.push(Turn {
            role: state.into(),
            action: Some(a),
            text: tero_ai::redact(text),
        });
    }

    pub(super) fn dispatch_tool(&mut self, ui: &App, a: Action, approved: bool) -> Result<()> {
        let p = ui.global::<Platform>();
        let op = a.operation.as_str();
        let web = op == "search";
        let mode = mode(&p);
        let changed = matches!(op, "open" | "exec" | "edit");
        let allowed = self.allowed_tools(&p);
        ensure!(
            self.hub.steps < step_limit(&self.hub.saved.chats[self.hub.chat].turns, mode)
                && (allowed.operations().contains(&op) || (web && mode == Mode::Chat)),
            "Action unavailable"
        );
        ensure!(
            a.value.len() <= 16384
                && !a.value.chars().any(|c| c.is_control() && c != '\n'
                    || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')),
            "Invalid action"
        );
        let mut repeated_command = false;
        match op {
            "ask" | "plan" => return self.interact(ui, a),
            "logs" => ensure!(
                matches!(a.value.as_str(), "journal" | "kernel")
                    || a.value.starts_with("unit:")
                    || a.value.starts_with("docker:"),
                "Log source"
            ),
            "exec" => {
                ensure!(!a.value.trim().is_empty(), "Empty action");
                let history = &self.hub.saved.chats[self.hub.chat].turns;
                let command = tero_ai::redact(&a.value);
                let same = |t: &Turn| {
                    t.action.as_ref().is_some_and(|previous| {
                        previous.operation == "exec" && previous.value.trim() == command.trim()
                    })
                };
                // A successful status probe does not establish that an earlier
                // timed-out command is safe to repeat in the same task.
                let mut timed_out = false;
                for (_, turn) in history
                    .iter()
                    .enumerate()
                    .rev()
                    .take_while(|(i, _)| !super::interaction::starts_task(history, *i))
                    .filter(|(_, t)| same(t))
                {
                    repeated_command = true;
                    timed_out |= turn.role == "timeout";
                }
                ensure!(
                    !timed_out
                        && !last_event(history).is_some_and(|t| t.role == "failed" && same(t)),
                    "Unverified command"
                );
            }
            "edit" => {
                let edit: Value = serde_json::from_str(&a.value)?;
                ensure!(
                    edit["path"].as_str().is_some_and(|s| s.starts_with('/')
                        && !s.chars().any(|c| c.is_control()
                            || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')))
                        && edit["content"].is_string(),
                    "Invalid edit"
                );
            }
            "search" => tero_ai::search::validate(&a.value)?,
            _ => (),
        }
        let decision = if web {
            // Sending a query to a third party needs a separate, one-time grant.
            if approved {
                Decision::Allow
            } else {
                Decision::Review
            }
        } else {
            tero_policy::decide(
                mode,
                self.hub.team.is_some() || self.c.host(&self.hub.server).is_ok(),
                changed,
                approved,
            )
        };
        let decision = if decision == Decision::Allow
            && !approved
            && op == "exec"
            && (accepts_eula(&a.value) || repeated_command)
        {
            Decision::Review
        } else {
            decision
        };
        match decision {
            Decision::Deny => bail!("{}", self.tr("Доступ запрещён", "Access denied")),
            Decision::Review => {
                p.set_server_fault(false);
                p.set_review_kind(op.into());
                p.set_review(match op {
                    "open" => self
                        .tr("Открыть новую вкладку SSH?", "Open a new SSH tab?")
                        .into(),
                    "metrics" => self
                        .tr("Получить показатели сервера?", "Read server metrics?")
                        .into(),
                    "edit" => serde_json::from_str::<Value>(&a.value)?["path"]
                        .as_str()
                        .context("Path")?
                        .into(),
                    _ => a.value.as_str().into(),
                });
                self.hub.pending = Some(a);
                self.draw_chat(&p);
                return Ok(());
            }
            Decision::Allow => (),
        }
        self.hub.steps += 1;
        let title = self.action_title(op);
        p.set_activity(
            if matches!(op, "exec" | "search" | "logs") && !self.c.prefs.mask {
                let preview: String = tero_ai::redact(&a.value)
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .take(100)
                    .collect();
                format!("{title} · {preview}").into()
            } else {
                title.into()
            },
        );
        self.hub.active = Some(a.clone());
        p.set_busy(true);
        if self.run_tool(ui, a).is_err() {
            return self.finish_action(
                ui,
                false,
                "Could not start the operation. No success was confirmed.",
            );
        }
        Ok(())
    }

    pub(super) fn finish_action(&mut self, ui: &App, success: bool, text: &str) -> Result<()> {
        let p = ui.global::<Platform>();
        p.set_busy(false);
        p.set_opening(false);
        p.set_activity("".into());
        self.hub.opening = None;
        let a = self.hub.active.take().context("Expired action")?;
        self.record_action(a, if success { "ok" } else { "failed" }, text);
        self.persist_hub()?;
        self.ask(ui)
    }

    pub(in crate::platform) fn check_agent_session(&mut self, ui: &App) -> Result<()> {
        let Some(start) = self.hub.opening else {
            return Ok(());
        };
        let tab = self.tabs.iter().find(|t| t.id == self.hub.terminal);
        match tab {
            Some(t)
                if t.phase.code == 0
                    && (t.link.is_some()
                        || self.hub.team.is_some() && self.hub.channels.contains_key(&t.id)) =>
            {
                self.finish_action(
                    ui,
                    true,
                    "SSH tab connected. Continue the original task. No command has run yet.",
                )
            }
            Some(t) if t.phase.code < 6 && start.elapsed() < OPEN_TIMEOUT => Ok(()),
            _ => self.finish_action(
                ui,
                false,
                "SSH connection not confirmed. Check the SSH tab. Do not retry.",
            ),
        }
    }
}
