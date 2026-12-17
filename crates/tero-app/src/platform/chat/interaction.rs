use super::*;

pub(super) fn is_question(turn: &Turn) -> bool {
    turn.role == "assistant" && turn.action.as_ref().is_some_and(|a| a.operation == "ask")
}

fn paired_choices(text: &str) -> Option<String> {
    let mut lines = text.trim().lines();
    let head = lines.next()?.trim();
    if head.chars().count() > 320 || head.contains(['\r', '`']) {
        return None;
    }
    let choices = choice_prompt(head.trim_end_matches(['.', '?', ':']))?;
    // Some models echo the options below the prompt. Any other continuation
    // might change the meaning, so keep it as ordinary text.
    if let Some(first) = lines.next() {
        let matches = std::iter::once(first)
            .chain(lines)
            .map(|s| {
                let s = s.trim();
                s.strip_prefix('[')
                    .and_then(|v| v.strip_suffix(']'))
                    .unwrap_or(s)
            })
            .eq(choices.lines());
        if !matches {
            return None;
        }
    }
    Some(choices)
}

fn choice_prompt(text: &str) -> Option<String> {
    let (tail, separator) = if let Some(tail) = text
        .strip_prefix("Please choose ")
        .or_else(|| text.strip_prefix("Choose "))
    {
        let tail = tail.trim_end_matches(" to proceed");
        if let Some(pair) = tail.strip_prefix("between ") {
            (pair, " and ")
        } else if let Some(pair) = tail.strip_prefix("either ") {
            (pair, " or ")
        } else {
            (labelled_pair(tail)?, " or ")
        }
    } else {
        let tail = text.strip_prefix("Выберите ")?;
        if let Some(pair) = tail.strip_prefix("между ") {
            (pair.trim_end_matches(", чтобы продолжить"), " и ")
        } else {
            (labelled_pair(tail)?, " или ")
        }
    };
    for (open, close) in [('\'', '\''), ('"', '"'), ('«', '»')] {
        let Some(pair) = tail.strip_prefix(open).and_then(|s| s.strip_suffix(close)) else {
            continue;
        };
        let (a, b) = pair.split_once(&format!("{close}{separator}{open}"))?;
        if a != b
            && [a, b].iter().all(|s| {
                !s.trim().is_empty() && s.chars().count() <= 140 && !s.contains([open, close])
            })
        {
            return Some(format!("{a}\n{b}"));
        }
    }
    // Unquoted identifiers are common for services. Never split prose or shell syntax.
    let (a, b) = tail.split_once(separator)?;
    (a != b
        && [a, b].iter().all(|s| {
            !s.is_empty()
                && s.chars().count() <= 140
                && s.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c))
        }))
    .then(|| format!("{a}\n{b}"))
}

fn labelled_pair(text: &str) -> Option<&str> {
    let (label, list) = text.split_once(": ")?;
    if label.is_empty() || !label.chars().all(|c| c.is_alphabetic() || c == ' ') {
        return None;
    }
    Some(list.split_once(". ").map_or(list, |(pair, _)| pair))
}

// For an explicit two-identifier list, use the user's spelling on both
// buttons. Require an exact anchor and a complete list, never rewrite exec.
fn requested_pair(request: &str, options: &[&str]) -> Option<String> {
    let [a, b] = options else { return None };
    let mut pairs = ["с вариантами ", "with options ", "with choices "]
        .into_iter()
        .flat_map(|label| {
            request
                .match_indices(label)
                .map(move |(i, _)| &request[i + label.len()..])
        });
    let mut words = pairs.next()?.split_whitespace();
    if pairs.next().is_some() {
        return None;
    }
    let first = words.next()?;
    if !matches!(words.next()?, "и" | "или" | "and" | "or") {
        return None;
    }
    let tail = words.next()?;
    if words.next().is_some() && !tail.ends_with(['.', '?', ';']) {
        return None;
    }
    let second = tail.trim_end_matches(['.', '?', ';']);
    if ![first, second].iter().all(|s| {
        s.len() <= 140
            && s.starts_with(|c: char| c.is_ascii_alphanumeric())
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    }) || first == second
    {
        return None;
    }
    for (left, right) in [(first, second), (second, first)] {
        if *a == left || *b == right {
            return Some(format!("{left}\n{right}"));
        }
    }
    None
}

// Accept an explicit two-to-four-way choice on one line. A time, a URL,
// or a command in a code span must remain ordinary text.
fn inline_choices(text: &str) -> Option<(String, String)> {
    let (head, list) = text.trim().strip_suffix('?')?.split_once(": ")?;
    if text.contains(['\n', '\r', '\x60'])
        || head.is_empty()
        || head.contains('?')
        || head.chars().count() > 320
        || list.contains([':', '?', '!'])
        || list.contains(". ")
        || !(list.contains(" or ") || list.contains(" или "))
    {
        return None;
    }
    let items = list.replace(" or ", ",").replace(" или ", ",");
    let options: Vec<_> = items
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if !(2..=4).contains(&options.len())
        || options
            .iter()
            .enumerate()
            .any(|(i, s)| s.chars().count() > 140 || options[..i].contains(s))
    {
        return None;
    }
    Some((format!("{head}?"), options.join("\n")))
}

pub(super) fn recover_question(history: &mut [Turn]) {
    let Some((turn, earlier)) = history.split_last_mut() else {
        return;
    };
    text_question(turn);
    // A final answer can end in a courtesy question. Only keep a free-text
    // reply in the same task while the latest checklist has unfinished work.
    let question = turn.text.trim();
    if turn.role == "assistant"
        && turn.action.is_none()
        && question.ends_with('?')
        && question.matches('?').count() == 1
        && !question.contains(['\n', '`'])
        && !(question.contains(". ")
            && earlier.last().is_some_and(|t| {
                t.role == "ok" && t.action.as_ref().is_some_and(|a| !local_action(a))
            }))
        && question.chars().count() <= 320
        && task_actions(earlier)
            .find(|a| a.operation == "plan")
            .is_some_and(|a| {
                a.value
                    .lines()
                    .any(|line| line.trim_start().starts_with("[ ]"))
            })
    {
        turn.action = Some(Action {
            operation: "ask".into(),
            value: String::new(),
        });
    }
}

// Some tool-capable providers return a multiple-choice question as their final text.
// This only changes presentation. No text can dispatch a server operation.
pub(super) fn text_question(turn: &mut Turn) {
    if turn.role != "assistant" || turn.action.is_some() || turn.text.contains("```") {
        return;
    }
    if let Some((question, value)) = inline_choices(&turn.text) {
        turn.text = question;
        turn.action = Some(Action {
            operation: "ask".into(),
            value,
        });
        return;
    }
    if let Some(value) = paired_choices(&turn.text) {
        turn.action = Some(Action {
            operation: "ask".into(),
            value,
        });
        return;
    }
    let mut lines = turn.text.lines().map(str::trim).filter(|s| !s.is_empty());
    let Some(question) = lines
        .next()
        .filter(|s| s.ends_with('?') && s.chars().count() <= 320)
    else {
        return;
    };
    let mut lines = lines.peekable();
    if matches!(
        lines.peek().copied(),
        Some(
            "Выберите один вариант:"
                | "Выберите вариант:"
                | "Варианты:"
                | "Choose one:"
                | "Select one:"
                | "Options:"
        )
    ) {
        lines.next();
    }
    let choices = lines.take(5).collect::<Vec<_>>();
    if !(2..=4).contains(&choices.len()) {
        return;
    }
    let binary = matches!(choices.as_slice(), ["Да", "Нет"] | ["Yes", "No"]);
    let mut options = vec![];
    for (i, line) in choices.into_iter().enumerate() {
        if binary {
            options.push(line);
            continue;
        }
        let Some(rest) = line.strip_prefix(&(i + 1).to_string()) else {
            return;
        };
        let Some(option) = rest
            .strip_prefix(". ")
            .or_else(|| rest.strip_prefix(") "))
            .map(str::trim)
        else {
            return;
        };
        if option.is_empty() || option.chars().count() > 140 || options.contains(&option) {
            return;
        }
        options.push(option);
    }
    if options.len() >= 2 {
        turn.action = Some(Action {
            operation: "ask".into(),
            value: options.join("\n"),
        });
        turn.text = question.into();
    }
}

pub(super) fn starts_task(history: &[Turn], i: usize) -> bool {
    history[i].role == "user"
        && !history[i].text.starts_with(RESULT)
        && (i == 0 || !is_question(&history[i - 1]))
}

pub(super) fn task_actions(history: &[Turn]) -> impl Iterator<Item = &Action> {
    history
        .iter()
        .enumerate()
        .rev()
        .take_while(|(i, _)| !starts_task(history, *i))
        .filter_map(|(_, t)| t.action.as_ref())
}

pub(super) fn local_action(action: &Action) -> bool {
    matches!(action.operation.as_str(), "plan" | "ask")
}

fn answer_id(h: &Hub, index: usize) -> String {
    format!(
        "{}:{}:{}:{index}",
        h.chat,
        h.generation,
        h.saved.chats[h.chat].turns.len()
    )
}

// Small models sometimes flatten the whole list into one line. Only split
// explicit list markers and labelled choices, never ordinary prose or commands.
fn interaction_lines(text: &str, question: bool) -> String {
    let mut normalized = text.replace("[X]", "[x]");
    if question {
        if let Some((head, choices)) = inline_choices(&normalized) {
            normalized = format!("{head}\n{choices}");
        } else if let Some(choices) = paired_choices(&normalized) {
            normalized = format!(
                "{}\n{choices}",
                normalized.trim().lines().next().unwrap_or_default()
            );
        }
        for label in [
            "Варианты ответа:",
            "варианты ответа:",
            "Варианты:",
            "варианты:",
            "Options:",
            "options:",
            "Choices:",
            "choices:",
        ] {
            if let Some((head, tail)) = normalized.split_once(label) {
                let tail = tail.trim();
                if !tail.contains(['\n', '[']) {
                    let items = tail
                        .replace([',', ';'], "\n")
                        .replace(" или ", "\n")
                        .replace(" or ", "\n");
                    normalized = format!("{head}\n{items}");
                } else {
                    normalized = format!("{head}\n{tail}");
                }
                break;
            }
        }
    }
    if question && normalized.contains("[1]") && normalized.contains("[2]") {
        for marker in ["[1]", "[2]", "[3]", "[4]"] {
            normalized = normalized
                .replace(&format!(", {marker}"), "\n")
                .replace(&format!("; {marker}"), "\n")
                .replace(marker, "\n");
        }
    }
    for marker in ["[ ]", "[x]"] {
        let prefix = if question {
            "\n".to_string()
        } else {
            format!("\n{marker}")
        };
        normalized = normalized
            .replace(&format!("- {marker}"), marker)
            .replace(marker, &prefix);
    }
    normalized
        .lines()
        .map(str::trim)
        .map(|s| {
            let Some((prefix, body)) = s.split_once(' ') else {
                return s;
            };
            match prefix {
                "1." | "2." | "3." | "4." | "5." | "6." | "1)" | "2)" | "3)" | "4)" | "5)"
                | "6)" | "[1]" | "[2]" | "[3]" | "[4]" | "[5]" | "[6]" | "-" | "•" => {
                    body.trim_start()
                }
                _ => s,
            }
        })
        // Splitting "1. [ ] Step" at the checkbox leaves a standalone list number.
        .filter(|s| {
            question
                || !s
                    .trim_end_matches(['.', ')'])
                    .parse::<usize>()
                    .is_ok_and(|_| s.ends_with(['.', ')']))
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn plan_step(line: &str) -> (bool, &str) {
    let line = line.trim_start_matches("- ").trim();
    if let Some(title) = line
        .strip_prefix("[x]")
        .or_else(|| line.strip_prefix("[X]"))
    {
        (true, title.trim())
    } else {
        (false, line.trim_start_matches("[ ]").trim())
    }
}

impl State {
    // No action in this module contacts a host or approves an SSH operation.
    pub(super) fn interact(&mut self, ui: &App, a: Action) -> Result<()> {
        let p = ui.global::<Platform>();
        let text = interaction_lines(&tero_ai::redact(&a.value), a.operation == "ask");
        let mut lines = text.lines().map(str::trim).filter(|s| !s.is_empty());
        ensure!(self.hub.pending.is_none() && !p.get_busy(), "Busy");
        if a.operation == "ask" {
            let question = lines.next().context("Empty question")?;
            let mut options = vec![];
            for line in lines {
                if line.chars().count() <= 140 && !options.contains(&line) && options.len() < 4 {
                    options.push(line);
                }
            }
            let turns = &mut self.hub.saved.chats[self.hub.chat].turns;
            let choices = turns
                .iter()
                .rev()
                .find(|t| t.role == "user")
                .and_then(|t| requested_pair(&t.text, &options))
                .unwrap_or_else(|| options.join("\n"));
            let turn = turns
                .last_mut()
                .filter(|t| t.role == "assistant" && t.action.is_none())
                .context("No active response")?;
            if !turn.text.trim_end().ends_with(question) {
                if !turn.text.is_empty() {
                    turn.text.push_str("\n\n");
                }
                turn.text.push_str(question);
            }
            turn.action = Some(Action {
                operation: "ask".into(),
                value: choices,
            });
            self.persist_hub()?;
            self.draw_chat(&p);
            return Ok(());
        }
        let steps: Vec<_> = lines.map(plan_step).collect();
        ensure!(
            (1..=16).contains(&steps.len())
                && steps
                    .iter()
                    .all(|(_, title)| !title.is_empty() && title.chars().count() <= 320),
            "Invalid plan"
        );
        // A model can mark checks as done before Tero has even asked for access.
        // The initial checklist describes future work, including in the saved history.
        let turns = &self.hub.saved.chats[self.hub.chat].turns;
        let text = if task_actions(turns).next().is_none() {
            text.lines()
                .map(|s| {
                    s.strip_prefix("[x]")
                        .map_or_else(|| s.to_owned(), |step| format!("[ ]{step}"))
                })
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            text
        };
        self.record_action(
            Action { value: text, ..a },
            "ok",
            "Plan displayed. If a user decision is still needed, call server with operation ask now, one question at a time. Otherwise continue the task or summarize verified results. Do not repeat the plan.",
        );
        self.hub.expanded_output = Some(self.hub.saved.chats[self.hub.chat].turns.len() - 1);
        self.persist_hub()?;
        self.ask(ui)
    }

    pub(super) fn answer_question(&mut self, ui: &App, id: &str) -> Result<()> {
        let p = ui.global::<Platform>();
        ensure!(
            !p.get_busy()
                && self.hub.pending.is_none()
                && self.hub.prompt_edit.is_none()
                && p.get_sub().is_empty(),
            "Busy"
        );
        let h = &self.hub;
        let question = h.saved.chats[h.chat]
            .turns
            .last()
            .filter(|t| is_question(t))
            .context("Question closed")?;
        if id.is_empty() {
            let turn = self.hub.saved.chats[self.hub.chat]
                .turns
                .last_mut()
                .context("Question closed")?;
            turn.action = None;
            self.persist_hub()?;
            self.draw_chat(&p);
            return Ok(());
        }
        ensure!(!p.get_web() && h.attachment.is_empty(), "Context selected");
        let answer = question
            .action
            .as_ref()
            .context("Question closed")?
            .value
            .lines()
            .enumerate()
            .find(|(i, _)| id == answer_id(h, *i))
            .context("Expired answer")?
            .1
            .to_owned();
        let draft = p.get_prompt();
        let result = self.send_prompt(ui, &answer, None);
        p.set_prompt(draft);
        result
    }

    pub(super) fn plan_row(&self, i: usize, a: &Action) -> Item {
        let steps: Vec<_> = a
            .value
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(plan_step)
            .collect();
        let done = steps.iter().filter(|(checked, _)| *checked).count();
        let mut row = choice(
            "tool",
            &i.to_string(),
            self.tr("План", "Plan"),
            &format!("{done}/{}", steps.len()),
        );
        row.group = "plan".into();
        row.chosen = self.hub.expanded_output == Some(i);
        row.detail = steps
            .iter()
            .map(|(ok, title)| format!("{}  {title}", if *ok { "✓" } else { "○" }))
            .collect::<Vec<_>>()
            .join("\n")
            .into();
        row
    }
}

impl Hub {
    pub(in crate::platform) fn draw_answers(&self, p: &Platform) {
        let question = self.saved.chats[self.chat]
            .turns
            .last()
            .filter(|t| is_question(t))
            .and_then(|t| t.action.as_ref());
        p.set_answering(question.is_some());
        p.set_answers(model(
            question
                .into_iter()
                .flat_map(|a| a.value.lines())
                .enumerate()
                .map(|(i, option)| choice("hub-answer", &answer_id(self, i), option, ""))
                .collect(),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alternatives_require_a_complete_pair() {
        for text in [
            "Please choose the service name: one or two. Once selected, I will check it.",
            "Choose between 'one' and 'two' to proceed: \n\t[one]\n\t[two]",
            "Выберите службу: one или two.",
        ] {
            assert_eq!(paired_choices(text).as_deref(), Some("one\ntwo"));
        }
        assert_eq!(
            interaction_lines("Служба? варианты: one, two", true),
            "Служба?\none\ntwo"
        );
        assert_eq!(
            paired_choices("Please choose either 'tero-fixture' or 'tero-broken' to proceed.")
                .as_deref(),
            Some("tero-fixture\ntero-broken")
        );
        assert_eq!(
            paired_choices("Please choose between 'a' and 'b' to proceed.").as_deref(),
            Some("a\nb")
        );
        assert_eq!(
            paired_choices("Выберите между «Да» и «Нет».").as_deref(),
            Some("Да\nНет")
        );
        let pair = "Please choose between tero-fixture and tero-broken:";
        assert_eq!(
            paired_choices(pair).as_deref(),
            Some("tero-fixture\ntero-broken")
        );
        assert_eq!(
            interaction_lines(pair, true),
            format!("{pair}\ntero-fixture\ntero-broken")
        );
        assert_eq!(
            paired_choices("Выберите между nginx и redis.").as_deref(),
            Some("nginx\nredis")
        );
        for text in [
            "Choose between a and b and c",
            "Choose between a and b;exit",
            "Choose between a and a",
            "Choose between one and two:\n[one]\n[three]",
            "Choose a service: systemctl restart one or two.",
            "Choose between 'a' and 'a'",
            "Choose between 'a' and 'b' and 'c'",
            "Example: 'a' and 'b'",
            "Choose between 'a' and 'b'\nmore",
        ] {
            assert!(paired_choices(text).is_none());
        }
    }
    #[test]
    fn choice_buttons_preserve_unambiguous_user_identifiers() {
        let request = "Спроси с вариантами one-api и two-api. Затем проверь.";
        assert_eq!(
            requested_pair(request, &["one-api", "t-wo-api"]).as_deref(),
            Some("one-api\ntwo-api")
        );
        assert_eq!(
            requested_pair("Ask with options a-1 or b-2", &["b2", "a-1"]).as_deref(),
            Some("b-2\na-1")
        );
        for typo in ["tŵo-api", "wo-api", "two-apl"] {
            assert_eq!(
                requested_pair(request, &["one-api", typo]).as_deref(),
                Some("one-api\ntwo-api")
            );
        }
        assert!(requested_pair(request, &["yes", "no"]).is_none());
        assert!(requested_pair("Ask with options a or b or c", &["a", "b"]).is_none());
        assert!(requested_pair("Ask with options a or b two", &["a", "b"]).is_none());
        assert!(requested_pair("Ask with options a or a", &["a", "b"]).is_none());
        assert!(requested_pair(request, &["one-api", "two-api", "other"]).is_none());
    }

    #[test]
    fn a_result_and_an_offer_do_not_turn_into_choices() {
        for answer in [
            "Статус службы: failed. Могу помочь с диагностикой или другими действиями?",
            "Service status: active. Would you like more details or logs?",
        ] {
            let mut turns = [
                Turn {
                    role: "ok".into(),
                    action: Some(Action {
                        operation: "plan".into(),
                        value: "[ ] Check".into(),
                    }),
                    ..Default::default()
                },
                Turn {
                    role: "ok".into(),
                    text: "active".into(),
                    action: Some(Action {
                        operation: "exec".into(),
                        value: "status".into(),
                    }),
                },
                Turn {
                    role: "assistant".into(),
                    text: answer.into(),
                    ..Default::default()
                },
            ];
            recover_question(&mut turns);
            assert_eq!(turns[2].text, answer);
            assert!(!is_question(&turns[2]));
        }
    }

    #[test]
    fn inline_lists_keep_the_question_and_plan_status() {
        assert_eq!(
            interaction_lines("Which frequency: daily, weekly, or monthly?", true),
            "Which frequency?\ndaily\nweekly\nmonthly"
        );
        assert_eq!(
            interaction_lines("Какая служба: приложение или база?", true),
            "Какая служба?\nприложение\nбаза"
        );
        assert_eq!(
            interaction_lines("Время: 10:00 или 12:00?", true),
            "Время: 10:00 или 12:00?"
        );
        assert_eq!(
            interaction_lines("Частота? Варианты: [ ] Раз в день [ ] Раз в неделю", true),
            "Частота?\nРаз в день\nРаз в неделю"
        );
        assert_eq!(
            interaction_lines("Куда? Варианты: [1] A, [2] B, [3] C", true),
            "Куда?\nA\nB\nC"
        );
        assert_eq!(
            interaction_lines("Куда? Варианты: A или B", true),
            "Куда?\nA\nB"
        );
        assert_eq!(
            interaction_lines("Which?\n1. A\n2. B", true),
            "Which?\nA\nB"
        );
        assert_eq!(
            interaction_lines("Which one? Options: A, B", true),
            "Which one?\nA\nB"
        );
        assert_eq!(
            interaction_lines("Имя, если известно?", true),
            "Имя, если известно?"
        );
        assert_eq!(
            interaction_lines("[x] Open [ ] Check", false),
            "[x] Open\n[ ] Check"
        );
    }
}
