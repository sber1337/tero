use super::*;
use plugins::Plugin;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tero_mcp::Request;

#[derive(PartialEq)]
pub(super) enum Work {
    Share(Value),
    Apply(String),
    Plugin(String, Option<String>),
}
#[derive(PartialEq)]
pub(super) struct Review {
    pub description: String,
    pub work: Work,
}
pub(super) enum Decision {
    Reply(Value),
    Ask(Review),
}
fn revision(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
fn valid_text(s: &str, limit: usize) -> bool {
    !s.is_empty()
        && s.len() <= limit
        && !s.chars().any(|c| {
            (c.is_control() && !matches!(c, '\n' | '\t' | '\r'))
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
}
fn check_source(src: &str, plugin: bool, theme: usize) -> Result<Value> {
    ensure!(
        valid_text(src, if plugin { plugins::MAX_SOURCE } else { 32768 }),
        "Invalid characters or source too large"
    );
    if plugin {
        let p = Plugin::parse(src)?;
        Ok(json!({"valid":true,"id":p.id,"summary":p.description()}))
    } else {
        let style = profile::Style::parse(src, theme)?;
        Ok(json!({"valid":true,"panes":style.pane_count()}))
    }
}
impl State {
    pub(super) fn assistant_plan(&self, r: &Request) -> Result<Decision> {
        use Decision::{Ask, Reply};
        let g = self.c.agents.get(&r.key).context("Access")?;
        let arg = |k: &str| r.args[k].as_str().context("Argument");
        let ru = self.c.prefs.ru;
        let tr = |ru_text: &'static str, en: &'static str| if ru { ru_text } else { en };
        let grant = |id: &str| g.hosts.iter().any(|h| h == id) && self.c.host(id).is_ok();
        let tool = r.tool.as_str();
        let plugin = tool.starts_with("plugins.");
        if plugin {
            ensure!(g.plugins, "Access")
        }
        if tool.starts_with("lua.") {
            ensure!(g.lua, "Access")
        }
        let theme = self.c.prefs.theme;
        Ok(match tool {
            "docs.list" => Reply(json!(
                tero_mcp::DOCS
                    .iter()
                    .map(|(id, name, _)| json!({"id":id,"filename":name}))
                    .collect::<Vec<_>>()
            )),
            "docs.read" => {
                let (name, text) = tero_mcp::document(arg("id")?).context("Document")?;
                Reply(json!({"filename":name,"text":text}))
            }
            "access.inspect" => Reply(
                json!({"read_only":g.read_only,"lua":g.lua,"plugins":g.plugins,"selection":g.selection,"hosts":g.hosts.len()}),
            ),
            "sessions.list" => Reply(json!(
                self.tabs
                    .iter()
                    .filter(|t| grant(&t.host) && t.graphic.is_none())
                    .map(|t| json!({"session":t.id,"host":t.host,"connected":t.link.is_some()}))
                    .collect::<Vec<_>>()
            )),
            "terminal.selection" => {
                let session = arg("session")?;
                let tab = self
                    .tabs
                    .iter()
                    .find(|t| t.id == session)
                    .context("Session")?;
                ensure!(
                    g.selection
                        && grant(&tab.host)
                        && tab.host == arg("host")?
                        && tab.graphic.is_none(),
                    "Access"
                );
                let text = tab.screen.selected();
                if !valid_text(&text, 8192) {
                    return Ok(Reply(
                        json!({"error":"Select up to 8192 bytes in this terminal first"}),
                    ));
                }
                let name = &self.c.host(&tab.host)?.name;
                let label = tr(
                    "Передать агенту выделенный текст? Проверьте, нет ли в нём секретов.",
                    "Share this selection? Check for secrets first.",
                );
                Ask(Review {
                    description: format!("{name}\n{label}\n\n{text}"),
                    work: Work::Share(json!({"text":text})),
                })
            }
            "lua.validate" | "plugins.validate" => {
                let result=check_source(arg("source")?,plugin,theme).unwrap_or_else(|e|json!({"valid":false,"error":e.to_string().chars().take(500).collect::<String>()}));
                Reply(result)
            }
            "lua.read" | "lua.apply" => {
                ensure!(tool == "lua.read" || !g.read_only, "Read only");
                let name = &self.c.prefs.profile;
                let original = profile::active_source(&self.c.prefs)?;
                let rev = revision(&format!("{name}\0{original}"));
                if tool == "lua.read" {
                    let label = tr(
                        "Передать агенту текст профиля, включая комментарии?",
                        "Share the entire profile, including comments?",
                    );
                    let file = if name.is_empty() {
                        tr("Пример Tero", "Tero example")
                    } else {
                        name
                    };
                    Ask(Review {
                        description: format!("{label}\n{file} · {} B", original.len()),
                        work: Work::Share(
                            json!({"source":original,"name":name,"revision":rev,"example":name.is_empty()}),
                        ),
                    })
                } else {
                    if arg("revision")? != rev {
                        return Ok(Reply(
                            json!({"error":"Profile changed. Call lua.read again."}),
                        ));
                    }
                    let source = arg("source")?;
                    check_source(source, false, theme)?;
                    let label = tr(
                        "Сохранить новый профиль и применить его ко всем терминалам? Предыдущий файл сохранится.",
                        "Save a new profile and apply it to all terminals? The previous file will remain.",
                    );
                    Ask(Review {
                        description: format!("{label}\n\n{source}"),
                        work: Work::Apply(source.into()),
                    })
                }
            }
            "plugins.list" => Reply(json!(
                self.c
                    .plugins
                    .iter()
                    .map(|(id, s)| json!({"id":id,"revision":revision(s),"enabled":self.c.plugin_layers.contains(id),"layer":self.c.plugin_layers.iter().position(|v|v==id).map(|i|i+1)}))
                    .collect::<Vec<_>>()
            )),
            "plugins.read" | "plugins.remove" => {
                let id = arg("id")?;
                let src = self.c.plugins.get(id).context("Plugin")?;
                let summary = Plugin::parse(src)?.description();
                let rev = revision(src);
                if tool == "plugins.read" {
                    let label = tr("Передать исходный код плагина?", "Share the plugin source?");
                    Ask(Review {
                        description: format!("{label}\n{summary}"),
                        work: Work::Share(json!({"source":src,"revision":rev})),
                    })
                } else {
                    ensure!(!g.read_only && arg("revision")? == rev, "Access");
                    let label = tr("Удалить плагин?", "Remove plugin?");
                    Ask(Review {
                        description: format!("{label}\n{summary}"),
                        work: Work::Plugin(id.into(), None),
                    })
                }
            }
            "plugins.install" => {
                ensure!(!g.read_only, "Read only");
                let source = arg("source")?;
                ensure!(valid_text(source, plugins::MAX_SOURCE), "Source");
                let p = Plugin::parse(source)?;
                let old = self.c.plugins.get(&p.id);
                let rev = old.map(|s| revision(s)).unwrap_or_else(|| "new".into());
                if arg("revision")? != rev {
                    return Ok(Reply(
                        json!({"error":"Revision changed. Call plugins.list first."}),
                    ));
                }
                ensure!(
                    old.is_some() || self.c.plugins.len() < plugins::MAX_PLUGINS,
                    "Limit"
                );
                let label = if old.is_some() {
                    tr("Обновить плагин?", "Update plugin?")
                } else {
                    tr("Установить плагин?", "Install plugin?")
                };
                let limit = tr(
                    "Включение вручную. При обновлении плагин отключится.",
                    "Enable manually. Updating a plugin disables it.",
                );
                Ask(Review {
                    description: format!("{label}\n{}\n{limit}\n\n{source}", p.description()),
                    work: Work::Plugin(p.id, Some(source.into())),
                })
            }
            _ => bail!("Tool"),
        })
    }
    pub(super) fn complete_review(&mut self, ui: &App, review: Review) -> Result<Value> {
        Ok(match review.work {
            Work::Share(result) => result,
            Work::Apply(source) => {
                let file = self.install_agent_profile(ui, &source)?;
                json!({"applied":true,"name":file,"revision":revision(&format!("{file}\0{source}"))})
            }
            Work::Plugin(id, source) => {
                let rev = source.as_deref().map(revision);
                self.set_plugin(ui, &id, source)?;
                json!({"id":id,"installed":rev.is_some(),"revision":rev})
            }
        })
    }
}
