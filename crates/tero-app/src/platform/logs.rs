use super::*;
use chrono::{DateTime, Local, NaiveDateTime, TimeZone};

fn timestamp(text: &str) -> Option<i64> {
    let text = text.trim();
    if text.is_empty() {
        return Some(0);
    }
    if let Ok(n) = text.parse::<i64>() {
        return (0..=253402300799).contains(&n).then_some(n);
    }
    if let Ok(date) = DateTime::parse_from_rfc3339(text) {
        return Some(date.timestamp()).filter(|n| *n > 0);
    }
    ["%Y-%m-%d %H:%M", "%Y-%m-%d %H:%M:%S", "%d.%m.%Y %H:%M"]
        .iter()
        .find_map(|fmt| NaiveDateTime::parse_from_str(text, fmt).ok())
        .and_then(|date| Local.from_local_datetime(&date).single())
        .map(|date| date.timestamp())
        .filter(|n| *n > 0)
}
fn range(p: &Platform) -> Option<(i64, i64)> {
    let start = timestamp(&p.get_since())?;
    let end = timestamp(&p.get_until())?;
    (end == 0 || start <= end).then_some((start, end))
}

#[test]
fn log_times_accept_local_and_explicit_offsets() {
    assert_eq!(timestamp(""), Some(0));
    assert_eq!(timestamp("1970-01-01T04:00:00+03:00"), Some(3600));
    assert_eq!(timestamp("3600"), Some(3600));
    assert!(timestamp("2026-12-16 21:15").is_some());
    assert_eq!(timestamp("2026-12-16 21:15"), timestamp("16.12.2026 21:15"));
    for invalid in ["-1", "2026-02-31 13:15", "26:01", "oops"] {
        assert!(timestamp(invalid).is_none());
    }
}

impl State {
    pub(super) fn logs_action(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        let p = ui.global::<Platform>();
        match op {
            "hub-source" => {
                p.set_source(id.into());
                p.set_sub("".into());
                return self.logs_action(ui, "hub-read", "");
            }
            "hub-live" => {
                if p.get_live() {
                    self.hub.stop_logs(&p)
                } else {
                    p.set_live(true);
                    self.hub.log_due = 0
                }
            }
            "hub-discover" | "hub-read" | "hub-archive" => {
                let discover = op == "hub-discover";
                let archive = op == "hub-archive";
                self.hub.archive = archive;
                if discover || archive {
                    self.hub.stop_logs(&p)
                }
                let Some((since, until)) = (if discover { Some((0, 0)) } else { range(&p) }) else {
                    self.hub.stop_logs(&p);
                    p.set_status(
                        self.tr(
                            "Проверьте период. Формат даты — 16.12.2026 14:30",
                            "Check the range. Use 2026-12-16 14:30",
                        )
                        .into(),
                    );
                    return Ok(());
                };
                if !archive
                    && !discover
                    && p.get_source().starts_with("file:")
                    && (since != 0 || until != 0)
                {
                    self.hub.stop_logs(&p);
                    p.set_status(
                        self.tr(
                            "Для файла очистите период или откройте архив",
                            "Clear the date range for files or open the archive",
                        )
                        .into(),
                    );
                    return Ok(());
                }
                let tx = self.tx.clone();
                let source = p.get_source().to_string();
                self.hub.log_id += 1;
                let n = self.hub.log_id;
                if let Some(task) = self.hub.log_task.take() {
                    task.abort()
                }
                let task = if archive {
                    let v = self
                        .hub
                        .saved
                        .vaults
                        .get(self.hub.vault)
                        .context("Vault")?
                        .clone();
                    let hosts = self.hub.remote["hosts"]
                        .as_array()
                        .context("Vault")?
                        .iter()
                        .filter(|h| {
                            h["rights"]
                                .as_array()
                                .is_some_and(|r| r.iter().any(|k| k == "logs"))
                        })
                        .map(|h| h["id"].clone())
                        .collect::<Vec<_>>();
                    let mut body = json!({"hosts":hosts,"query":p.get_query().to_string(),"regex":p.get_regex(),"since":since});
                    if until > 0 {
                        body["until"] = until.into()
                    }
                    tokio::spawn(async move {
                        let result = v.request("logs", Some(body)).await.map(|v| {
                            v.as_array()
                                .into_iter()
                                .flatten()
                                .map(|r| {
                                    format!(
                                        "{} · {} · {}",
                                        r["host"],
                                        r["source"],
                                        r["body"].as_str().unwrap_or("")
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join("\n")
                        });
                        emit(&tx, Update::Log(n, false, result)).await
                    })
                } else {
                    let cmd = if discover {
                        tero_logs::DISCOVER.into()
                    } else {
                        tero_logs::command(&source, since, until)?
                    };
                    let (link, (route, pins)) = self.channel(&self.hub.server)?;
                    tokio::spawn(async move {
                        let r = async {
                            let link = match link {
                                Some(l) => l,
                                None => Arc::new(Session::connect(&route, &pins, false).await?),
                            };
                            link.exec(&cmd, 15).await
                        }
                        .await;
                        emit(&tx, Update::Log(n, discover, r)).await
                    })
                };
                self.hub.log_task = Some(task);
            }
            "hub-level" | "hub-regex" | "hub-filter" => {
                if op == "hub-level" {
                    p.set_level(
                        match p.get_level().as_str() {
                            "ALL" => "INFO",
                            "INFO" => "WARN",
                            "WARN" => "ERROR",
                            "ERROR" => "CRITICAL",
                            _ => "ALL",
                        }
                        .into(),
                    )
                }
                if op == "hub-regex" {
                    p.set_regex(!p.get_regex())
                }
                let re = tero_logs::filter(&p.get_query(), p.get_regex())?;
                let rows: Vec<_> = self
                    .hub
                    .logs
                    .lines()
                    .filter(|l| {
                        re.is_match(l)
                            && (p.get_level() == "ALL"
                                || tero_logs::level(l) == p.get_level().as_str())
                    })
                    .take(500)
                    .map(|l| {
                        let mut row = choice("", "", tero_logs::level(l), l);
                        row.detail = l.into();
                        let event = match tero_logs::event(l) {
                            "login" => "↪ ",
                            "rejected" => "× ",
                            "restart" => "↻ ",
                            _ => "",
                        };
                        row.subtitle = format!("{event}{l}").into();
                        row
                    })
                    .collect();
                p.set_status(format!("{} · {}", p.get_source(), rows.len()).into());
                p.set_lines(model(rows))
            }
            "hub-log-chat" => {
                let text = p.get_selected().to_string();
                ensure!(!text.is_empty(), "Select a log entry");
                self.hub_action(ui, "hub-ai", "")?;
                self.hub.server.clear();
                self.hub.team = None;
                p.set_target("".into());
                self.hub.attachment = tero_ai::redact(&text).chars().take(16384).collect();
                p.set_attachment(format!("Logs → {}", p.get_provider()).into())
            }
            "hub-export" => {
                let tx = self.tx.clone();
                let text = if p.get_selected().is_empty() {
                    p.get_lines()
                        .iter()
                        .map(|r| r.detail.to_string())
                        .collect::<Vec<_>>()
                        .join("\n")
                } else {
                    p.get_selected().into()
                };
                tokio::task::spawn_blocking(move || {
                    let ok = rfd::FileDialog::new()
                        .set_file_name("tero.log")
                        .save_file()
                        .is_some_and(|path| std::fs::write(path, text).is_ok());
                    let _ = tx.blocking_send(Event::Platform(Box::new(Update::Export(ok))));
                });
            }
            _ => (),
        }
        Ok(())
    }
    pub(super) fn logs_done(&mut self, ui: &App, discover: bool, r: Result<String>) -> Result<()> {
        self.hub.log_task = None;
        self.hub.log_due = now() + if r.is_ok() { 3 } else { 15 };
        let raw = r?;
        let p = ui.global::<Platform>();
        if discover {
            let rows = raw
                .lines()
                .filter(|s| tero_logs::command(s, 0, 0).is_ok())
                .map(|s| {
                    let mut row = choice("hub-source", s, s, &p.get_target());
                    row.pic = [
                        "nginx",
                        "apache",
                        "mysql",
                        "postgresql",
                        "redis",
                        "docker",
                        "caddy",
                        "traefik",
                    ]
                    .iter()
                    .find(|brand| s.contains(**brand))
                    .map(|k| brands::load(k))
                    .unwrap_or_else(|| self.icons["terminal"].clone());
                    row
                })
                .collect();
            p.set_sources(model(rows));
            if p.get_sources().row_count() == 0 {
                p.set_status(
                    self.tr("Доступных источников нет", "No sources available")
                        .into(),
                );
            }
        } else {
            self.hub.logs = raw;
            self.logs_action(ui, "hub-filter", "")?
        }
        Ok(())
    }
}
