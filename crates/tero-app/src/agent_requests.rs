use super::*;
use serde_json::{Value, json};
use std::collections::VecDeque;
use tero_mcp::{Request, key_id};

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Activity {
    pub id: String,
    pub http: bool,
    name: String,
    host: String,
    tool: String,
    time: String,
    #[serde(default)]
    duration: u64,
    status: u8,
}
struct Pending {
    request: Request,
    job: Job,
    record: Activity,
    since: Instant,
}
struct Running {
    record: Activity,
    since: Instant,
    task: tokio::task::JoinHandle<()>,
}
#[derive(Default)]
pub(super) struct Queue {
    waiting: VecDeque<Pending>,
    prompt: Option<Pending>,
    active: HashMap<u128, Running>,
    calls: u64,
    failures: u64,
    http_denied: u64,
    dirty: bool,
    refresh: bool,
}
fn elapsed(start: Instant) -> u64 {
    start.elapsed().as_millis() as u64
}
#[derive(PartialEq)]
enum Job {
    Remote(String),
    Local(assistant::Review),
}
enum Plan {
    Reply(Value),
    Run(Job, bool),
}
fn plan(c: &Catalog, health: &HashMap<String, Health>, r: &Request) -> Result<Plan> {
    let g = c.agents.get(&r.key).context("Revoked")?;
    let arg = |k: &str| r.args[k].as_str().context("Argument");
    match r.tool.as_str() {
        "servers.list" => {
            return Ok(Plan::Reply(json!(
                c.hosts
                    .iter()
                    .filter(|h| g.hosts.contains(&h.id))
                    .map(|h| json!({"id":h.id,"name":h.name,"os":h.os}))
                    .collect::<Vec<_>>()
            )));
        }
        "events.list" => {
            return Ok(Plan::Reply(json!(
                c.events
                    .iter()
                    .filter_map(|s| serde_json::from_str::<Value>(s).ok())
                    .filter(|v| v["host"]
                        .as_str()
                        .is_some_and(|id| g.hosts.iter().any(|h| h == id)))
                    .collect::<Vec<_>>()
            )));
        }
        _ => {}
    }
    let id = arg("host")?;
    ensure!(g.hosts.iter().any(|h| h == id), "Denied");
    c.host(id)?;
    let mut auto = false;
    let cmd = match r.tool.as_str() {
        "servers.inspect" | "services.list" => {
            let sample = health.get(id).and_then(|h| h.sample.as_ref());
            return Ok(Plan::Reply(if r.tool == "servers.inspect" {
                json!(sample)
            } else {
                json!(sample.map(|s| &s.services))
            }));
        }
        "deploy.preview" => {
            return Ok(Plan::Reply(
                json!({"command":tero_deploy::recipe(arg("recipe")?)?}),
            ));
        }
        _ if tero_policy::decide(
            if g.read_only {
                tero_policy::Mode::ReadOnly
            } else {
                tero_policy::Mode::Ask
            },
            true,
            true,
            false,
        ) == tero_policy::Decision::Deny =>
        {
            bail!("Read only")
        }
        "ssh.execute" => arg("command")?.into(),
        "presets.run" => {
            let name = arg("name")?;
            let cmd = c.snippets.get(name).context("Missing preset")?.clone();
            auto = g.presets.contains(&format!("{name}\n{cmd}"));
            cmd
        }
        "services.logs" => format!(
            "journalctl --no-pager -n 100 -u {}",
            tero_deploy::quote(arg("service")?)
        ),
        "deploy.apply" => tero_deploy::recipe(arg("recipe")?)?,
        _ => bail!("Unknown tool"),
    };
    ensure!(
        !cmd.trim().is_empty()
            && cmd.len() <= 8192
            && !cmd.chars().any(|c| c.is_control() && c != '\n'
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')),
        "Invalid command"
    );
    Ok(Plan::Run(Job::Remote(cmd), auto))
}
impl State {
    fn agent_plan(&self, r: &Request) -> Result<Plan> {
        let local = matches!(
            r.tool.split('.').next(),
            Some("docs" | "access" | "sessions" | "terminal" | "lua" | "plugins")
        );
        if local {
            return Ok(match self.assistant_plan(r)? {
                assistant::Decision::Reply(v) => Plan::Reply(v),
                assistant::Decision::Ask(review) => Plan::Run(Job::Local(review), false),
            });
        }
        plan(&self.c, &self.health, r)
    }
    fn record_agent(&mut self, mut row: Activity, ok: bool, start: Instant) {
        row.duration = elapsed(start);
        row.status = if ok {
            1
        } else if row.status == 3 {
            2
        } else {
            5
        };
        let q = &mut self.mcp.queue;
        if !ok {
            q.failures += 1
        }
        if let Ok(s) = serde_json::to_string(&row) {
            self.c.audit.push(s);
            self.c.audit.drain(..self.c.audit.len().saturating_sub(500));
            q.dirty = true;
            q.refresh = true;
        }
    }
    pub(super) fn flush_audit(&mut self, ui: &App) {
        if !self.mcp.queue.dirty {
            return;
        }
        if let Some(db) = &self.db
            && let Err(e) = db.save(&self.c)
        {
            self.error(ui, e);
            return;
        }
        self.mcp.queue.dirty = false;
    }
    pub(super) fn request(&mut self, ui: &App, r: Request) {
        let Some(g) = self.c.agents.get(&r.key) else {
            r.reject();
            return;
        };
        let dest = r.args["host"].as_str().unwrap_or_default().to_owned();
        let host = self
            .c
            .host(&dest)
            .ok()
            .filter(|_| g.hosts.contains(&dest))
            .map(|h| h.name.clone())
            .unwrap_or_default();
        let row = Activity {
            id: key_id(&r.key),
            name: g.name.clone(),
            host,
            tool: if tero_mcp::known(&r.tool) {
                r.tool.clone()
            } else {
                "unknown".into()
            },
            http: r.http(),
            time: chrono::Local::now().format("%d.%m %H:%M:%S").to_string(),
            status: 0,
            duration: 0,
        };
        let since = Instant::now();
        self.mcp.queue.calls += 1;
        let transport = if r.http() {
            self.mcp.server.is_some()
        } else {
            self.c.mcp.stdio
        };
        if r.canceled() || !transport {
            r.reject();
            self.record_agent(row, false, since);
            return;
        }
        match self.agent_plan(&r) {
            Ok(Plan::Reply(v)) => {
                if matches!(r.tool.as_str(), "servers.inspect" | "services.list")
                    && self
                        .health
                        .get(&dest)
                        .is_none_or(|h| now().saturating_sub(h.last) >= self.c.prefs.live.max(2))
                {
                    let _ = self.probe(&dest, false);
                }
                r.send(v);
                self.record_agent(row, true, since);
            }
            Ok(Plan::Run(job, auto)) => {
                let p = Pending {
                    request: r,
                    job,
                    record: row,
                    since,
                };
                if auto {
                    self.launch_agent(ui, p)
                } else if self.mcp.queue.waiting.len() < 24
                    && self
                        .mcp
                        .queue
                        .waiting
                        .iter()
                        .filter(|v| v.record.id == p.record.id)
                        .count()
                        < 4
                {
                    self.mcp.queue.waiting.push_back(p);
                    self.mcp.queue.refresh = true;
                } else {
                    self.deny(p)
                }
            }
            Err(_) => {
                r.reject();
                self.record_agent(row, false, since)
            }
        }
    }
    fn deny(&mut self, p: Pending) {
        p.request.reject();
        self.record_agent(p.record, false, p.since);
    }
    pub(super) fn reject_prompt(&mut self, ui: &App) {
        if let Some(p) = self.mcp.queue.prompt.take() {
            self.deny(p);
            self.render_mcp(ui)
        }
    }
    pub(super) fn approve_agent(&mut self, ui: &App) -> Result<()> {
        let p = self.mcp.queue.prompt.take().context("Expired")?;
        self.dismiss(ui);
        self.launch_agent(ui, p);
        Ok(())
    }
    fn launch_agent(&mut self, ui: &App, p: Pending) {
        let request = &p.request;
        let available = if request.http() {
            self.mcp.server.is_some()
        } else {
            self.c.mcp.stdio
        };
        if !available
            || expired(&p)
            || !matches!(self.agent_plan(request),Ok(Plan::Run(job,_)) if job==p.job)
        {
            self.deny(p);
            return;
        }
        if let Job::Local(review) = p.job {
            let result = self.complete_review(ui, review);
            let ok = result.is_ok();
            p.request.send(result.unwrap_or_else(|_|json!({"error":"Could not apply. Check the current profile, unsaved edits and permissions."})));
            self.record_agent(p.record, ok, p.since);
            self.render_mcp(ui);
            return;
        }
        let Ok((link, (route, pins))) =
            self.channel(request.args["host"].as_str().unwrap_or_default())
        else {
            self.deny(p);
            return;
        };
        if self.mcp.queue.active.len() >= self.c.mcp.parallel.clamp(1, 16) {
            p.request.send(json!({"error":"Busy, retry later"}));
            self.record_agent(p.record, false, p.since);
            return;
        }
        let Pending {
            mut request,
            job: Job::Remote(cmd),
            mut record,
            since,
        } = p
        else {
            unreachable!()
        };
        record.status = 3;
        let tx = self.tx.clone();
        let id = Uuid::new_v4().as_u128();
        let seconds = self
            .c
            .mcp
            .timeout
            .clamp(5, 110)
            .min(119 - since.elapsed().as_secs().min(118));
        let task = tokio::spawn(async move {
            let exec = async {
                let link = match link {
                    Some(existing) => existing,
                    None => std::sync::Arc::new(Session::connect(&route, &pins, false).await?),
                };
                link.exec(&cmd, seconds).await
            };
            let ok = tokio::select! {
                biased;
                _=request.disconnected()=>false,
                v=tokio::time::timeout(Duration::from_secs(seconds),exec)=>match v{
                    Ok(Ok(out))=>{request.send(json!({"output":out}));true}
                    _=>{request.send(json!({"error":"Execution failed"}));false}
                }
            };
            let _ = tx.send(Event::AgentDone(id, ok)).await;
        });
        self.mcp.queue.active.insert(
            id,
            Running {
                task,
                since,
                record,
            },
        );
        self.render_mcp(ui)
    }
    pub(super) fn finish_job(&mut self, ui: &App, id: u128, ok: bool) {
        if let Some(job) = self.mcp.queue.active.remove(&id) {
            self.record_agent(job.record, ok, job.since);
            self.render_mcp(ui);
        }
    }
    pub(super) fn cancel_agent_work(&mut self, ui: &App, filter: impl Fn(&Activity) -> bool) {
        if self
            .mcp
            .queue
            .prompt
            .as_ref()
            .is_some_and(|p| filter(&p.record))
        {
            self.dismiss(ui)
        }
        for p in std::mem::take(&mut self.mcp.queue.waiting) {
            if filter(&p.record) {
                self.deny(p)
            } else {
                self.mcp.queue.waiting.push_back(p)
            }
        }
        for (k, v) in std::mem::take(&mut self.mcp.queue.active) {
            if filter(&v.record) {
                v.task.abort();
                self.record_agent(v.record, false, v.since)
            } else {
                self.mcp.queue.active.insert(k, v);
            }
        }
    }
    pub(super) fn service_agents(&mut self, ui: &App, hidden: bool) {
        let second = self.last != now();
        if second {
            self.flush_audit(ui);
            if self.mcp.queue.prompt.as_ref().is_some_and(expired) {
                self.dismiss(ui)
            }
            if self.mcp.queue.waiting.iter().any(expired) {
                for p in std::mem::take(&mut self.mcp.queue.waiting) {
                    if expired(&p) {
                        self.deny(p)
                    } else {
                        self.mcp.queue.waiting.push_back(p)
                    }
                }
            }
        }
        if !hidden
            && !ui.window().is_minimized()
            && self.dialog.kind.is_empty()
            && self.mcp.queue.prompt.is_none()
            && self.mcp.queue.active.len() < self.c.mcp.parallel.clamp(1, 16)
            && let Some(p) = self.mcp.queue.waiting.pop_front()
        {
            if expired(&p) {
                self.deny(p)
            } else {
                let title = self.tr("Запрос агента", "Agent request");
                let details = match &p.job {
                    Job::Local(review) => review.description.clone(),
                    Job::Remote(cmd) => {
                        let Ok(target) = self
                            .c
                            .host(p.request.args["host"].as_str().unwrap_or_default())
                        else {
                            self.deny(p);
                            return;
                        };
                        format!("{}${}\n\n{cmd}", target.user, target.name)
                    }
                };
                self.sheet(
                    ui,
                    "agent-confirm",
                    "",
                    title,
                    &format!("{}  ·  {}\n\n{}", p.record.name, p.record.tool, details),
                    self.tr("Разрешить один раз", "Allow once"),
                    vec![],
                );
                self.mcp.queue.prompt = Some(p);
                self.mcp.queue.refresh = true;
            }
        }
        if ui.get_mcp_active() && !hidden {
            if second {
                self.mcp_stats(ui)
            }
            if self.mcp.queue.refresh {
                self.render_mcp(ui);
                self.mcp.queue.refresh = false
            }
        }
    }
    pub(super) fn count_denied(&mut self) {
        if let Some(http) = &self.mcp.server {
            self.mcp.queue.http_denied += http
                .unauthorized
                .swap(0, std::sync::atomic::Ordering::Relaxed);
        }
    }
    fn mcp_stats(&self, ui: &App) {
        let m = ui.global::<Mcp>();
        let q = &self.mcp.queue;
        m.set_endpoint(self.endpoint().into());
        m.set_online(self.mcp.server.as_ref().is_some_and(|s| s.running()));
        m.set_stdio(self.c.mcp.stdio);
        let elapsed = now().saturating_sub(self.mcp.started);
        m.set_uptime(
            format!(
                "{:02}:{:02}:{:02}",
                elapsed / 3600,
                elapsed / 60 % 60,
                elapsed % 60
            )
            .into(),
        );
        let bad = q.http_denied
            + self.mcp.server.as_ref().map_or(0, |s| {
                s.unauthorized.load(std::sync::atomic::Ordering::Relaxed)
            });
        m.set_calls((q.calls + bad).to_string().into());
        m.set_errors((q.failures + bad).to_string().into());
        m.set_running(format!("{} / {}", q.active.len(), self.c.mcp.parallel).into());
        m.set_pending((q.waiting.len() + usize::from(q.prompt.is_some())) as i32);
    }
    fn operation(&self, tool: &str) -> &'static str {
        match tool {
            "servers.list" => self.tr("Список серверов", "List servers"),
            "servers.inspect" => self.tr("Метрики сервера", "Inspect server"),
            "services.list" => self.tr("Список служб", "List services"),
            "services.logs" => self.tr("Журнал службы", "Read service logs"),
            "ssh.execute" => self.tr("Команда SSH", "Run SSH command"),
            "presets.run" => self.tr("Сохранённая команда", "Run saved command"),
            "deploy.preview" => self.tr("План установки", "Preview installation"),
            "deploy.apply" => self.tr("Установка сервиса", "Install service"),
            "events.list" => self.tr("События мониторинга", "Read events"),
            "docs.list" => self.tr("Список документов", "List documents"),
            "docs.read" => self.tr("Чтение документации", "Read documentation"),
            "access.inspect" => self.tr("Проверка прав", "Check permissions"),
            "sessions.list" => self.tr("Список сеансов", "List sessions"),
            "terminal.selection" => self.tr("Выделенный текст", "Read selection"),
            "lua.read" => self.tr("Чтение профиля Lua", "Read Lua profile"),
            "lua.validate" => self.tr("Проверка профиля Lua", "Validate Lua profile"),
            "lua.apply" => self.tr("Изменение профиля Lua", "Change Lua profile"),
            "plugins.list" => self.tr("Список плагинов", "List plugins"),
            "plugins.read" => self.tr("Чтение плагина", "Read plugin"),
            "plugins.validate" => self.tr("Проверка плагина", "Validate plugin"),
            "plugins.install" => self.tr("Установка плагина", "Install plugin"),
            "plugins.remove" => self.tr("Удаление плагина", "Remove plugin"),
            _ => self.tr("Неизвестный запрос", "Unknown request"),
        }
    }
    pub(super) fn render_mcp(&self, ui: &App) {
        if !ui.get_mcp_active() {
            return;
        }
        self.mcp_stats(ui);
        let m = ui.global::<Mcp>();
        let q = &self.mcp.queue;
        let filter = &self.mcp.filter;
        m.set_filtered(!filter.is_empty());
        let mut logos = HashMap::new();
        let mut logo = |name: &str| {
            let name = name.to_lowercase();
            let brand = [
                "claude",
                "anthropic",
                "gemini",
                "copilot",
                "cursor",
                "ollama",
                "openai",
                "codex",
                "chatgpt",
            ]
            .into_iter()
            .find(|k| name.contains(k))
            .unwrap_or("");
            let key = match brand {
                "gemini" => "googlegemini",
                "copilot" => "githubcopilot",
                "codex" | "chatgpt" => "openai",
                s => s,
            };
            let pic = logos
                .entry(key)
                .or_insert_with(|| {
                    if key.is_empty() {
                        Image::default()
                    } else {
                        brands::load(key)
                    }
                })
                .clone();
            (pic, slint::SharedString::from(key))
        };
        m.set_query(self.mcp.query.as_str().into());
        m.set_failed_only(self.mcp.failed_only);
        let query = self.mcp.query.trim().to_lowercase();
        let mut grants = self
            .c
            .agents
            .iter()
            .map(|(key, g)| {
                let id = key_id(key);
                let mode = if g.hosts.is_empty() {
                    self.tr("Локально", "Local")
                } else if g.read_only {
                    self.tr("Чтение", "Read only")
                } else {
                    self.tr("Команды", "Commands")
                };
                let (pic, auth) = logo(&g.name);
                Item {
                    title: g.name.as_str().into(),
                    pic,
                    auth,
                    subtitle: format!("{}  ·  {mode}", &id[..8]).into(),
                    chosen: &id == filter,
                    mark: q.active.values().any(|a| a.record.id == id),
                    id: id.into(),
                    ..Default::default()
                }
            })
            .collect::<Vec<_>>();
        grants.sort_by(|a, b| a.title.as_str().cmp(b.title.as_str()));
        m.set_grants(model(grants));
        let mut rows = vec![];
        let mut outcomes = [0; 3];
        let mut push = |a: &Activity| {
            if !filter.is_empty() && filter != &a.id {
                return;
            }
            let status = match a.status {
                1 => self.tr("Готово", "Done"),
                2 => self.tr("Ошибка", "Failed"),
                5 => self.tr("Отклонено", "Denied"),
                3 => self.tr("Выполняется", "Running"),
                4 => self.tr("Архив", "Archive"),
                _ => self.tr("Ожидает", "Pending"),
            };
            let via = if a.http { "HTTP" } else { "stdio" };
            let dest = if a.host.is_empty() || self.c.prefs.mask {
                String::new()
            } else {
                format!("  ·  {}", a.host)
            };
            let ms = if matches!(a.status, 1 | 2 | 5) {
                format!("  ·  {} {}", a.duration, self.tr("мс", "ms"))
            } else {
                String::new()
            };
            if self.mcp.failed_only && !matches!(a.status, 2 | 5) {
                return;
            }
            let key = a.id.get(..8).unwrap_or("—");
            let title = if a.status == 4 {
                status
            } else {
                self.operation(&a.tool)
            };
            let subtitle = format!("{key}  ·  {}{ms}  ·  {via}{dest}", a.name);
            if !query.is_empty()
                && ![title, &subtitle, &a.tool, status, &a.time]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&query))
            {
                return;
            }
            match a.status {
                1 => outcomes[0] += 1,
                2 => outcomes[1] += 1,
                5 => outcomes[2] += 1,
                _ => {}
            }
            let (pic, auth) = logo(&a.name);
            rows.push(Item {
                pic,
                auth,
                id: a.id.as_str().into(),
                title: title.into(),
                user: a.tool.as_str().into(),
                subtitle: subtitle.into(),
                meta: status.into(),
                detail: a.time.as_str().into(),
                state: a.status.into(),
                ..Default::default()
            });
        };
        for p in q.prompt.iter().chain(&q.waiting) {
            push(&p.record)
        }
        for job in q.active.values() {
            push(&job.record)
        }
        for line in self.c.audit.iter().rev() {
            if let Ok(row) = serde_json::from_str::<Activity>(line) {
                push(&row)
            } else if filter.is_empty() && !self.c.prefs.mask {
                push(&Activity {
                    id: String::new(),
                    http: false,
                    name: "MCP".into(),
                    host: String::new(),
                    tool: String::new(),
                    time: String::new(),
                    duration: 0,
                    status: 4,
                })
            }
        }
        m.set_done(outcomes[0]);
        m.set_failed(outcomes[1]);
        m.set_denied(outcomes[2]);
        m.set_activity(model(rows));
    }
}
fn expired(p: &Pending) -> bool {
    p.since.elapsed().as_secs() >= 110 || p.request.canceled()
}
