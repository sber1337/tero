use super::*;
use std::collections::BTreeMap;
use tero_ssh::{Message, Progress, Unknown};
use tokio::time::{sleep, timeout};
type Route = (Vec<Host>, BTreeMap<String, String>);
pub(super) fn key(t: &mut Tab, m: i32, k: &str) {
    let Some(ch) = k.chars().next() else { return };
    let mut s = match ch {
        // Slint represents bare modifiers as control characters. They are not PTY input.
        '\u{0010}'..='\u{0018}' => return,
        '\u{0019}' => "\x1b[Z".into(),
        '\t' if m & 4 != 0 => "\x1b[Z".into(),
        '\n' => "\r".into(),
        '\x08' => "\x7f".into(),
        '\x7f' => "\x1b[3~".into(),
        '\u{f729}' => "\x1b[H".into(),
        '\u{f72b}' => "\x1b[F".into(),
        '\u{f72c}' => "\x1b[5~".into(),
        '\u{f72d}' => "\x1b[6~".into(),
        '\u{f700}'..='\u{f703}' => format!(
            "\x1b{}{}",
            if t.screen.app_cursor() { "O" } else { "[" },
            ['A', 'B', 'D', 'C'][ch as usize - 0xf700]
        ),
        '\u{f704}'..='\u{f707}' => format!("\x1bO{}", ['P', 'Q', 'R', 'S'][ch as usize - 0xf704]),
        '\u{f708}'..='\u{f70f}' => format!(
            "\x1b[{}~",
            [15, 17, 18, 19, 20, 21, 23, 24][ch as usize - 0xf708]
        ),
        '\u{f700}'..='\u{f8ff}' => return,
        _ if m & 1 != 0 && ch.is_ascii() => String::from((ch as u8 & 31) as char),
        _ => k.into(),
    };
    if m & 2 != 0 {
        s.insert(0, '\x1b')
    }
    t.screen.bottom();
    t.dirty = true;
    let _ = t.tx.try_send(Input::Data(s.into_bytes()));
}
async fn pump(
    tx: &Sender<Event>,
    id: &str,
    link: Arc<Session>,
    rx: &mut mpsc::Receiver<Input>,
    bash: Option<tero_core::Prompt>,
) -> Result<bool> {
    let command = bash.map(prompt::command);
    let mut shell = timeout(
        Duration::from_secs(12),
        link.interactive(100, 30, command.as_deref()),
    )
    .await??;
    tx.send(Event::Ready(id.into(), link)).await.ok();
    interact(tx, id, rx, &mut shell).await
}
pub(super) async fn interact(
    tx: &Sender<Event>,
    id: &str,
    rx: &mut mpsc::Receiver<Input>,
    shell: &mut tero_ssh::Shell,
) -> Result<bool> {
    loop {
        tokio::select! {
        m=shell.wait()=>match m{
        Some(Message::Data{data}|Message::ExtendedData{data,..})=>{if tx.send(Event::Data(id.into(),data.to_vec())).await.is_err(){return Ok(true)}},
        Some(Message::ExitStatus{..}|Message::Eof)=>return Ok(true),
        None|Some(Message::Close)=>return Ok(false),_=>()
        },
        m=rx.recv()=>match m{Some(Input::Data(b))=>shell.data_bytes(b).await?,Some(Input::Size(w,h))=>shell.window_change(w,h,0,0).await?,None=>return Ok(true)}
        }
    }
}
fn unknown(id: &str, e: &anyhow::Error, action: &str) -> Option<Event> {
    e.downcast_ref::<Unknown>()
        .map(|u| Event::Trust(id.into(), u.0.clone(), u.1.clone(), action.into()))
}
impl State {
    pub(super) fn tab(&mut self, id: &str) -> Result<&mut Tab> {
        self.tabs
            .iter_mut()
            .find(|t| t.id == id)
            .context("Session closed")
    }
    pub(super) fn activate_tab(&mut self, ui: &App, id: &str, alongside: bool) -> Result<()> {
        use panes::Placement;
        self.tab(id)?;
        let current = ui.get_focused();
        if alongside
            && !current.is_empty()
            && !ui.get_prefs_active()
            && !ui.get_mcp_active()
            && !ui.get_lua_active()
        {
            let group = self.tiling.siblings(&current);
            if group.len() == 2 {
                let other = match panes::placement(&group[0], &group[1], &current, id, true) {
                    Placement::First => Some(&group[0]),
                    Placement::Second => Some(&group[1]),
                    Placement::Focus | Placement::Single => None,
                };
                if let Some(other) = other {
                    self.tiling.detach(id);
                    self.tiling.replace(other, id, false);
                    self.tiling.maximized = false;
                }
            } else if !self.tiling.together(&current, id) {
                return self.tile_action(ui, "tile-join", id);
            }
        }
        self.show_tab(ui, id, false);
        Ok(())
    }
    pub(super) fn show_tab(&mut self, ui: &App, id: &str, split: bool) {
        ui.set_lua_active(false);
        ui.set_mcp_active(false);
        ui.set_prefs_active(false);
        ui.set_browser(false);
        if split {
            self.tiling.add(
                &ui.get_focused(),
                id,
                self.style.ratio(),
                self.style.layout(&self.c.prefs),
            );
        } else if !self.tiling.together(&ui.get_focused(), id) {
            self.tiling.maximized = false;
        }
        self.focus_tile(ui, id);
        self.changes = true;
    }
    pub(super) fn connect(&mut self, ui: &App, id: &str, split: bool) -> Result<()> {
        let current = ui.get_focused();
        let bash = if split {
            self.tab(&current)?.bash
        } else {
            self.c.host(id)?.bash
        };
        self.open_terminal(ui, id, split, bash, split)
    }
    pub(super) fn open_terminal(
        &mut self,
        ui: &App,
        id: &str,
        split: bool,
        bash: Option<tero_core::Prompt>,
        reuse: bool,
    ) -> Result<()> {
        let route = self.c.route(id)?;
        let current = ui.get_focused();
        let shared = if reuse {
            self.tabs
                .iter()
                .find(|t| current == t.id && t.host == id)
                .and_then(|t| t.link.clone())
        } else {
            None
        };
        let mut pins = self.c.pins.clone();
        let tid = uid();
        let tab = tid.clone();
        let (input, mut rx) = mpsc::channel(128);
        let tx = self.tx.clone();
        let screen = Screen::new(100, 30, self.c.prefs.history);
        let task = tokio::spawn(async move {
            let progress = |stage| {
                let _ = tx.try_send(Event::Progress(tab.clone(), stage));
            };
            if let Some(link) = shared {
                let reason = match pump(&tx, &tab, link, &mut rx, bash).await {
                    Ok(true) => "Exit".into(),
                    Ok(false) => "Disconnected".into(),
                    Err(e) => e.to_string(),
                };
                let _ = tx.send(Event::End(tab, reason)).await;
                return;
            }
            let mut reason = String::new();
            for attempt in 0..=3 {
                if attempt > 0 {
                    let _ = tx
                        .send(Event::End(tab.clone(), format!("SSH · {attempt}/3")))
                        .await;
                    sleep(Duration::from_secs(1 << attempt)).await;
                    while rx.try_recv().is_ok() {}
                }
                match Session::open(&route, &mut pins, true, Some(&progress)).await {
                    Ok(s) => {
                        progress(Progress::Shell);
                        match pump(&tx, &tab, Arc::new(s), &mut rx, bash).await {
                            Ok(true) => {
                                reason = "Exit".into();
                                break;
                            }
                            Ok(false) => reason = "Disconnected".into(),
                            Err(e) => {
                                reason = e.to_string();
                                if reason.ends_with(" rejected") {
                                    break;
                                }
                            }
                        }
                    }
                    Err(e) => {
                        match e.downcast::<tero_ssh::ChangedKey>() {
                            Ok(change) => {
                                let _ = tx.send(Event::ChangedKey(tab, change)).await;
                                return;
                            }
                            Err(e) => reason = e.to_string(),
                        }
                        break;
                    }
                }
            }
            let _ = tx.send(Event::End(tab, reason)).await;
        });
        let next = Tab {
            graphic: None,
            phase: Phase {
                code: 1,
                title: self.tr("Подключение", "Connecting").into(),
                ..Default::default()
            },
            pending_key: None,
            changed_key: None,
            id: tid.clone(),
            host: id.into(),
            screen,
            bash,
            link: None,
            tx: input,
            status: self.tr("Подключение…", "Connecting…").into(),
            dirty: true,
            task,
        };
        if !split
            && let Some(slot) = self.tabs.iter_mut().find(|t| {
                t.id == current.as_str() && t.host == id && t.graphic.is_none() && t.phase.code >= 6
            })
        {
            self.tiling.replace(&slot.id, &tid, false);
            *slot = next;
        } else {
            self.tabs.push(next);
        }
        self.dismiss(ui);
        self.show_tab(ui, &tid, split);
        self.render(ui);
        Ok(())
    }
    pub(super) fn report(&self, id: &str) -> String {
        let Some(h) = self.health.get(id) else {
            return self.tr("Получаем данные…", "Fetching metrics…").into();
        };
        if h.failed {
            return self.tr("Нет связи с сервером", "Server unreachable").into();
        }
        let Some(s) = &h.sample else {
            return self.tr("Получаем данные…", "Fetching metrics…").into();
        };
        let val = |v: &str| {
            if v.is_empty() {
                "—".to_string()
            } else {
                v.to_owned()
            }
        };
        let graph = h
            .history
            .iter()
            .map(|n| ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][(*n as usize * 7 / 100).min(7)])
            .collect::<String>();
        format!(
            "{}\n{}\n\nRAM     {} MiB\nSwap    {} MiB\nGPU      {}\n{}     {}\n↓ MiB    {}\n{}      {} min\nLoad     {}\n\n{}",
            s.summary(),
            graph,
            val(&s.memory),
            val(&s.swap),
            val(&s.gpu),
            self.tr("Диск", "Disk"),
            val(&s.disk),
            val(&s.net),
            self.tr("В сети", "Uptime"),
            val(&s.uptime),
            val(&s.load),
            s.services
                .iter()
                .take(15)
                .map(|s| s.split_once(' ').map_or(s.as_str(), |v| v.1))
                .collect::<Vec<_>>()
                .join("\n")
        )
    }
    pub(super) fn channel(&self, id: &str) -> Result<(Option<Arc<Session>>, Route)> {
        let link = self
            .tabs
            .iter()
            .find(|t| t.host == id && t.link.is_some())
            .and_then(|t| t.link.clone());
        Ok((link, (self.c.route(id)?, self.c.pins.clone())))
    }
    pub(super) fn probe(&mut self, id: &str, manual: bool) -> Result<()> {
        if self.health.get(id).is_some_and(|h| h.busy)
            || self.health.values().filter(|h| h.busy).count() >= 5
        {
            return Ok(());
        }
        let (link, (route, pins)) = self.channel(id)?;
        let h = self.health.entry(id.into()).or_default();
        h.last = now();
        h.busy = true;
        let tx = self.tx.clone();
        let host = id.to_owned();
        tokio::spawn(async move {
            let result = async {
                let link = match link {
                    Some(s) => s,
                    None => Arc::new(Session::connect(&route, &pins, false).await?),
                };
                let (report, channel_ms) = link.exec_timed(tero_monitor::PROBE, 10).await?;
                Ok::<_, anyhow::Error>((Sample::parse(&report), channel_ms))
            }
            .await;
            if manual
                && let Err(e) = &result
                && let Some(event) = unknown(&host, e, "probe")
            {
                let _ = tx.send(event).await;
            }
            let _ = tx.send(Event::Metrics(host, result)).await;
        });
        Ok(())
    }
    pub(super) fn execute(&mut self, id: &str, kind: &str, command: &str) -> Result<()> {
        let (link, (route, pins)) = self.channel(id)?;
        ensure!(
            self.waiting.insert(id.into()),
            "A command is already running"
        );
        let host = id.to_string();
        let tx = self.tx.clone();
        let cmd = command.to_string();
        let kind = kind.to_owned();
        self.plans.insert(
            format!("pending/{id}"),
            serde_json::to_string(&(&kind, &cmd))?,
        );
        tokio::spawn(async move {
            let result = async {
                let link = match link {
                    Some(s) => s,
                    None => Arc::new(Session::connect(&route, &pins, false).await?),
                };
                link.exec(&cmd, 600).await
            }
            .await;
            if let Err(e) = &result
                && let Some(event) = unknown(&host, e, "exec")
            {
                let _ = tx.send(event).await;
                return;
            }
            let _ = tx.send(Event::Result(host, kind, result)).await;
        });
        Ok(())
    }
    pub(super) fn next_step(&mut self, id: &str) -> Result<()> {
        let h = self.c.host(id)?;
        let cmd = h
            .setup
            .lines()
            .filter(|s| !s.trim().is_empty())
            .nth(h.step)
            .context("No more steps")?
            .to_owned();
        self.execute(id, "setup", &cmd)
    }
    fn setup(&mut self, ui: &App, id: &str) -> Result<()> {
        let h = self.c.host(id)?;
        let rest = h
            .setup
            .lines()
            .filter(|s| !s.trim().is_empty())
            .skip(h.step)
            .collect::<Vec<_>>()
            .join("\n");
        if !rest.is_empty() && !self.waiting.contains(id) {
            self.sheet(
                ui,
                "setup",
                id,
                self.tr("Первый вход", "First login"),
                &rest,
                self.tr("Выполнить", "Run"),
                vec![],
            )
        }
        Ok(())
    }
    fn event(&mut self, id: &str, kind: &str) {
        let e = serde_json::json!({"event":uid(),"at":now(),"host":id,"kind":kind}).to_string();
        self.c.events.push(e.clone());
        if self.c.events.len() > 256 {
            self.c.events.remove(0);
        }
        let p = &self.c.prefs;
        if !p.webhook.is_empty() {
            let (url, key, tx) = (p.webhook.clone(), p.signing_key.clone(), self.tx.clone());
            tokio::spawn(async move {
                if let Err(err) = tero_monitor::deliver(&url, &key, &e).await {
                    let _ = tx.send(Event::Notice(err.to_string())).await;
                }
            });
        }
    }
    pub(super) fn approve_key(&mut self, ui: &App, id: &str) -> Result<()> {
        let pending = self
            .tab(id)?
            .pending_key
            .as_ref()
            .context("Fingerprint expired")?;
        ensure!(!pending.reply.is_closed(), "Fingerprint expired");
        let endpoint = pending.endpoint.clone();
        let fingerprint = pending.fingerprint.clone();
        if let Some(pin) = self.c.pins.get(&endpoint) {
            ensure!(pin == &fingerprint, "HOST KEY CHANGED");
        } else {
            self.c.pins.insert(endpoint.clone(), fingerprint);
            if let Err(e) = self.save(ui) {
                self.c.pins.remove(&endpoint);
                return Err(e);
            }
        }
        let title = self.tr("Проверка ключа", "Checking host key");
        let tab = self.tab(id)?;
        let pending = tab.pending_key.take().context("Fingerprint expired")?;
        pending
            .reply
            .send(true)
            .map_err(|_| anyhow::anyhow!("Fingerprint expired"))?;
        tab.phase = Phase {
            code: 2,
            title: title.into(),
            ..Default::default()
        };
        tab.dirty = true;
        Ok(())
    }
    pub(super) fn accept_changed_key(&mut self, ui: &App, id: &str) -> Result<()> {
        let tab = self.tab(id)?;
        ensure!(tab.phase.code == 7, "Fingerprint expired");
        let host = tab.host.clone();
        let change = tab.changed_key.clone().context("Fingerprint expired")?;
        let visible = self.tiling.together(&ui.get_focused(), id);
        // Another tab may have updated this endpoint since the failed handshake.
        if !visible
            || self.c.pins.get(&change.endpoint) != Some(&change.expected)
            || !self
                .c
                .route(&host)?
                .get(change.hop)
                .is_some_and(|h| h.endpoint() == change.endpoint)
        {
            self.notify(
                ui,
                self.tr(
                    "Данные подключения изменились. Закройте вкладку и подключитесь заново.",
                    "Connection details changed. Close this tab and reconnect.",
                ),
            );
            return Ok(());
        }
        self.c.pins.insert(change.endpoint.clone(), change.received);
        if let Err(e) = self.save(ui) {
            self.c.pins.insert(change.endpoint, change.expected);
            return Err(e);
        }
        self.focus_tile(ui, id);
        self.connect(ui, &host, false)
    }

    fn progress(&mut self, ui: &App, id: &str, stage: Progress) -> Result<()> {
        let mut pending = None;
        let mut info = String::new();
        let mut fp = String::new();
        let (code, title) = match stage {
            Progress::Opening(i) => {
                if i > 0 {
                    info = format!("{} {}", self.tr("Переход", "Hop"), i + 1);
                }
                (1, self.tr("Подключение", "Connecting"))
            }
            Progress::Verifying => (2, self.tr("Проверка ключа", "Checking host key")),
            Progress::Trust {
                endpoint,
                fingerprint,
                reply,
            } => {
                info = if self.c.prefs.mask {
                    self.c
                        .hosts
                        .iter()
                        .find(|h| h.endpoint() == endpoint && !h.name.contains(&h.addr))
                        .map_or("SSH", |h| &h.name)
                        .into()
                } else {
                    endpoint.clone()
                };
                fp = fingerprint.clone();
                pending = Some(PendingKey {
                    endpoint,
                    fingerprint,
                    reply,
                });
                (5, self.tr("Первое подключение", "First connection"))
            }
            Progress::Authenticating => (3, self.tr("Аутентификация", "Authenticating")),
            Progress::Shell => (4, self.tr("Запуск оболочки", "Starting shell")),
        };
        if let Ok(t) = self.tab(id) {
            t.pending_key = pending;
            t.status = title.to_string();
            t.phase = Phase {
                code,
                title: title.into(),
                info: info.into(),
                fingerprint: fp.into(),
                ..Default::default()
            };
            t.dirty = true;
            if code == 5 {
                self.render(ui)
            }
        }
        Ok(())
    }
    pub(super) fn handle(&mut self, ui: &App, e: Event) -> Result<()> {
        match e {
            Event::Platform(update) => return self.hub_update(ui, *update),
            Event::Graphic(id, success) => self.graphic_state(ui, &id, success),
            Event::Picture(id, frame, ack) => {
                if let Ok(t) = self.tab(&id)
                    && let Some(view) = &mut t.graphic
                {
                    let first = view.frame.is_none();
                    view.update(frame);
                    // Do not request further frames while a pane is hidden.
                    view.release = Some(ack);
                    t.dirty = true;
                    if first {
                        self.graphic_state(ui, &id, true);
                    }
                }
            }
            Event::Progress(id, stage) => return self.progress(ui, &id, stage),
            Event::ChangedKey(id, change) => {
                let title = self.tr("Ключ сервера изменился", "Host key changed");
                let mut info = format!("{} {}", self.tr("Узел", "Hop"), change.hop + 1);
                if !self.c.prefs.mask {
                    info.push_str(&format!(" · {}", change.endpoint));
                }
                info.push_str(&format!(" · {}", change.algorithm));
                if let Ok(t) = self.tab(&id) {
                    t.link = None;
                    t.pending_key = None;
                    t.status = title.into();
                    t.phase = Phase {
                        code: 7,
                        title: title.into(),
                        info: info.into(),
                        previous: change.expected.as_str().into(),
                        fingerprint: change.received.as_str().into(),
                    };
                    t.changed_key = Some(change);
                    t.dirty = true;
                    self.render(ui);
                }
            }
            Event::Ready(id, link) => {
                let Ok(tab) = self.tab(&id) else {
                    return Ok(());
                };
                tab.link = Some(link);
                tab.phase = Phase::default();
                tab.status = if tab.bash.is_some() {
                    "SSH · Bash"
                } else {
                    "SSH"
                }
                .into();
                tab.dirty = true;
                let host = tab.host.clone();
                if let Some(h) = self.c.hosts.iter_mut().find(|h| h.id == host) {
                    h.recent = now()
                }
                self.changes = true;
                self.save(ui)?;
                self.setup(ui, &host)?;
                self.probe(&host, false)?;
                if self
                    .graphics
                    .pending
                    .as_ref()
                    .is_some_and(|(key, _)| *key == id)
                {
                    if let Some((_, action)) = self.graphics.pending.take()
                        && ui.get_focused() == id
                        && self.dialog.kind.is_empty()
                    {
                        self.graphics_action(ui, &action, &host)?;
                    }
                } else if self.pending_sftp == id {
                    self.pending_sftp.clear();
                    self.file_action(ui, "files", &id)?;
                } else if self.db.is_some()
                    && self.dialog.kind.is_empty()
                    && ui.get_focused() == id
                    && !self.c.prefs.prompt_asked
                    && self.tabs.iter().any(|t| t.id == id && t.bash.is_none())
                    && !ui.get_prefs_active()
                    && !ui.get_lua_active()
                    && !ui.get_mcp_active()
                {
                    self.workspace(ui, "prompt", &id)?;
                    self.c.prefs.prompt_asked = true;
                    self.save(ui)?;
                }
            }
            Event::Data(id, b) => {
                self.hub.forward(&id, &b);
                if let Ok(tab) = self.tab(&id) {
                    let r = tab.screen.feed(&b);
                    if !r.is_empty() {
                        let _ = tab.tx.try_send(Input::Data(r));
                    }
                    tab.dirty = true
                }
            }
            Event::End(id, reason) => {
                if self
                    .graphics
                    .pending
                    .as_ref()
                    .is_some_and(|(key, _)| *key == id)
                {
                    self.graphics.pending = None;
                }
                let (code, title, info) = if reason.starts_with("SSH ·") {
                    (
                        1,
                        self.tr("Переподключение", "Reconnecting"),
                        reason.as_str(),
                    )
                } else if reason == "Exit" {
                    (8, self.tr("Сеанс завершён", "Session ended"), "")
                } else {
                    let info = match reason.as_str() {
                        "Password rejected" => self.tr(
                            "Сервер отклонил пароль. Проверьте пользователя и пароль.",
                            "Server rejected the password. Check the username and password.",
                        ),
                        "Key rejected" => self.tr(
                            "Сервер отклонил ключ. Проверьте пользователя и файл ключа.",
                            "Server rejected the key. Check the username and key file.",
                        ),
                        "OpenSSH agent" | "Agent has no accepted key" => self.tr(
                            "Нет подходящего ключа SSH-агента. Укажите пароль или файл ключа.",
                            "No usable SSH agent key. Enter a password or select a key file.",
                        ),
                        "Shell rejected" => self.tr(
                            "Сервер запретил запуск оболочки.",
                            "The server denied shell access.",
                        ),
                        "PTY rejected" => self.tr(
                            "Сервер не разрешил интерактивный терминал.",
                            "The server denied an interactive terminal.",
                        ),
                        "Fingerprint timed out" => self.tr(
                            "Время проверки отпечатка истекло.",
                            "Fingerprint confirmation expired.",
                        ),
                        "Disconnected" => {
                            self.tr("Сервер закрыл соединение.", "Server closed the connection.")
                        }
                        _ if self.c.prefs.mask => self.tr(
                            "Подробности скрыты в режиме приватности.",
                            "Details hidden in privacy mode.",
                        ),
                        _ => reason.as_str(),
                    };
                    (
                        6,
                        self.tr("Не удалось подключиться", "Connection failed"),
                        info,
                    )
                };
                if let Ok(t) = self.tab(&id) {
                    t.pending_key = None;
                    t.link = None;
                    t.status = title.into();
                    t.phase = Phase {
                        code,
                        title: title.into(),
                        info: info.into(),
                        ..Default::default()
                    };
                    t.dirty = true;
                }
                self.render(ui)
            }
            Event::Trust(id, endpoint, fp, action) => {
                self.waiting.remove(&id);
                self.plans.insert(
                    "trust".into(),
                    serde_json::to_string(&(&endpoint, &fp, action))?,
                );
                let target = if self.c.prefs.mask {
                    self.c
                        .hosts
                        .iter()
                        .find(|h| h.endpoint() == endpoint)
                        .map_or("SSH", |h| &h.name)
                } else {
                    &endpoint
                };
                self.sheet(
                    ui,
                    "trust",
                    &id,
                    self.tr("Доверять ключу?", "Trust host key?"),
                    &format!(
                        "{target}\n\n{fp}\n\n{}",
                        self.tr(
                            "Сверьте отпечаток с администратором.",
                            "Verify the fingerprint with the administrator."
                        )
                    ),
                    self.tr("Сохранить ключ", "Trust key"),
                    vec![],
                )
            }
            Event::Result(id, kind, res) => {
                self.waiting.remove(&id);
                self.plans.remove(&format!("pending/{id}"));
                let output = match res {
                    Ok(v) => v,
                    Err(err) if kind == "setup" => {
                        self.setup(ui, &id)?;
                        return Err(err);
                    }
                    Err(err) => return Err(err),
                };
                if let Some(pair) = kind.strip_prefix("update/") {
                    let (format, project) = pair.split_once('/').context("Project")?;
                    let sha = output.lines().next().context("Revision")?;
                    self.plans
                        .insert("update".into(), tero_deploy::update(project, format, sha)?);
                    self.sheet(
                        ui,
                        "update",
                        &id,
                        self.tr("Обновить из основной ветки?", "Update from default branch?"),
                        &output,
                        self.tr("Проверить команду", "Review command"),
                        vec![],
                    );
                    return Ok(());
                }
                if kind == "cmd" {
                    let _ = self.probe(&id, false);
                }
                if kind == "setup" {
                    let h = self
                        .c
                        .hosts
                        .iter_mut()
                        .find(|h| h.id == id)
                        .context("Host")?;
                    h.step += 1;
                    let more = h.setup.lines().filter(|s| !s.trim().is_empty()).count() > h.step;
                    self.save(ui)?;
                    if more {
                        return self.next_step(&id);
                    }
                }
                if let Some(project) = kind.strip_prefix("repo/") {
                    let mut lines = output.lines();
                    let sha = lines.next().context("Revision")?;
                    let file = lines.next().context("File")?;
                    self.plans.insert(
                        "project".into(),
                        serde_json::to_string(&(project, sha, file))?,
                    );
                    self.sheet(
                        ui,
                        "apply",
                        &id,
                        self.tr("Проверить проект", "Review project"),
                        &output,
                        self.tr("Далее", "Next"),
                        if file == "custom" {
                            vec![super::forms::field(
                                self.tr("Сборка и запуск", "Build and run"),
                                "",
                                "multi",
                            )]
                        } else {
                            vec![]
                        },
                    );
                } else {
                    self.sheet(
                        ui,
                        "result",
                        &id,
                        self.tr("Выполнено", "Completed"),
                        &output.chars().take(16000).collect::<String>(),
                        "",
                        vec![],
                    )
                }
            }
            Event::Metrics(id, result) => {
                let t = self.c.prefs.threshold;
                let h = self.health.entry(id.clone()).or_default();
                h.busy = false;
                let mut events = vec![];
                let mut persist = false;
                if let Ok((s, ms)) = result {
                    h.ping = Some(ms);
                    if h.failed {
                        events.push("online".to_string())
                    }
                    if h.sample.as_ref().is_some_and(|o| o.alarm(t)) != s.alarm(t) {
                        events.push(if s.alarm(t) { "threshold" } else { "normal" }.into())
                    }
                    if let Some(old) = &h.sample {
                        for svc in s
                            .services
                            .iter()
                            .filter(|v| !old.services.contains(v))
                            .take(8)
                        {
                            events.push(format!("started {svc}"))
                        }
                        for svc in old
                            .services
                            .iter()
                            .filter(|v| !s.services.contains(v))
                            .take(8)
                        {
                            events.push(format!("stopped {svc}"))
                        }
                    }
                    if let Some(n) = s.cpu {
                        h.history.push(n);
                        if h.history.len() > 26 {
                            h.history.remove(0);
                        }
                    }
                    if let Some(host) = self.c.hosts.iter_mut().find(|h| h.id == id)
                        && host.os.is_empty()
                        && !s.os.is_empty()
                    {
                        host.os = s.os.clone();
                        self.changes = true;
                        if self.dialog.kind == "prompt"
                            && self
                                .tabs
                                .iter()
                                .any(|t| t.id == self.dialog.id && t.host == id)
                        {
                            ui.global::<PromptUi>()
                                .set_logo(brands::load(brands::os(&s.os).0));
                        }
                        persist = true
                    }
                    h.failed = false;
                    h.sample = Some(s);
                } else {
                    if !h.failed && result.as_ref().err().is_some_and(|e| !e.is::<Unknown>()) {
                        events.push("unavailable".into())
                    }
                    h.failed = true;
                }
                for kind in events {
                    self.event(&id, &kind);
                    if let Ok(host) = self.c.host(&id) {
                        self.notify(ui, &format!("{} · {kind}", host.name))
                    }
                    persist = true
                }
                if persist {
                    self.save(ui)?
                } else {
                    self.render(ui)
                }
                if self.dialog.kind == "overview" && self.dialog.id == id {
                    ui.set_message(self.report(&id).into())
                } else if self.dialog.kind == "services" && self.dialog.id == id {
                    self.form(ui, "services", &id)?
                }
            }
            Event::Files(update) => self.file_update(ui, update)?,
            Event::Wallpaper(result) => self.wallpaper_loaded(ui, result),
            Event::Notice(s) => self.notify(ui, &s),
            Event::Agent(r) => self.request(ui, r),
            Event::AgentDone(id, ok) => self.finish_job(ui, id, ok),
        }
        Ok(())
    }
    pub(super) fn tick(&mut self, ui: &App) {
        self.hub_tick(ui);
        if self.last != now() {
            self.last = now();
            let p = &self.c.prefs;
            let due = self
                .c
                .hosts
                .iter()
                .filter(|h| {
                    let live = self.dialog.kind == "overview"
                        && self.dialog.id == h.id
                        && !ui.window().is_minimized();
                    (live || h.watch)
                        && self.health.get(&h.id).is_none_or(|m| {
                            !m.busy
                                && now().saturating_sub(m.last)
                                    >= if live { p.live.max(2) } else { p.poll.max(5) }
                        })
                })
                .map(|h| h.id.clone())
                .collect::<Vec<_>>();
            for id in due {
                let _ = self.probe(&id, false);
            }
        }
        self.paint(ui);
    }
    pub(super) fn terminal_mouse(&mut self, ui: &App, id: &str, kind: i32, x: i32, y: i32) {
        let bus = ui.global::<Bus>();
        let quick = self.c.prefs.quick_actions && kind == 2 && ui.get_focused() == id;
        if let Ok(t) = self.tab(id) {
            let seq = t.screen.mouse(kind, x.max(0) as usize, y.max(0) as usize);
            if !seq.is_empty() {
                let _ = t.tx.try_send(Input::Data(seq.into_bytes()));
            } else if quick && t.phase.code == 0 && t.graphic.is_none() && t.screen.has_selection()
            {
                bus.set_quick_copy(true);
                bus.set_quick_pane(id.into());
            }
            t.dirty = true;
            self.paint(ui);
        }
    }

    pub(super) fn paint(&mut self, ui: &App) {
        if ui.get_tool_full()
            || ui.get_prefs_active()
            || ui.get_lua_active()
            || ui.get_mcp_active()
            || ui.get_browser()
            || ui.window().is_minimized()
            || ui.get_tab().is_empty()
        {
            return;
        }
        let current = ui.get_focused();
        let gap = self.style.gap(&self.c.prefs) as i32;
        let plan = self
            .tiling
            .plan(&current, ui.get_surface_w(), ui.get_surface_h(), gap);
        let bars = ui.get_dividers();
        if bars.row_count() != plan.bars.len() {
            ui.set_dividers(model(plan.bars));
        } else {
            // Keep the delegate that owns the current pointer grab alive.
            for (i, bar) in plan.bars.into_iter().enumerate() {
                if bars.row_data(i).as_ref() != Some(&bar) {
                    bars.set_row_data(i, bar);
                }
            }
        }
        let studio = ui.global::<Studio>();
        studio.set_maximized(self.tiling.maximized);
        studio.set_count(self.tiling.siblings(&current).len() as i32);
        let tiles = ui.get_tiles();
        let rebuild = tiles.row_count() != plan.slots.len()
            || tiles
                .iter()
                .zip(&plan.slots)
                .any(|(t, (id, _))| t.id != id.as_str());
        if rebuild {
            ui.set_tiles(model(
                plan.slots
                    .iter()
                    .map(|(id, _)| Tile {
                        id: id.as_str().into(),
                        ..Default::default()
                    })
                    .collect(),
            ));
        }
        let tiles = ui.get_tiles();
        let pad = studio.get_padding() * 2 + 2;
        for (i, (id, r)) in plan.slots.into_iter().enumerate() {
            let w = (((r.w - pad) as f32 / ui.get_cell_w()).floor() as i32).max(4);
            let h = (((r.h - pad - if studio.get_status() { 32 } else { 0 }) as f32
                / ui.get_cell_h())
            .floor() as i32)
                .max(2);
            let mut tile = tiles.row_data(i).unwrap();
            let moved = (tile.x, tile.y, tile.w, tile.h) != (r.x, r.y, r.w, r.h);
            (tile.x, tile.y, tile.w, tile.h) = (r.x, r.y, r.w, r.h);
            let Some(t) = self.tabs.iter_mut().find(|t| t.id == id.as_str()) else {
                continue;
            };
            if current == t.id && ui.get_focus_phase() != t.phase {
                ui.set_focus_phase(t.phase.clone())
            }
            if let Some(view) = &t.graphic
                && view.vnc()
            {
                if moved || t.dirty || self.changes || rebuild {
                    tile.vnc = true;
                    tile.picture = view.frame.clone().unwrap_or_default();
                    tile.phase = t.phase.clone();
                    tile.online = t.link.is_some() && t.phase.code == 0;
                    tile.context = t.status.as_str().into();
                    tiles.set_row_data(i, tile);
                    t.dirty = false;
                    if let Some(done) = t.graphic.as_mut().and_then(|g| g.release.take()) {
                        let _ = done.send(());
                    }
                }
                continue;
            }
            let (w, h) = self.hub.remote_size(&t.id).unwrap_or((w as u32, h as u32));
            let resized = t.screen.resize(w as usize, h as usize);
            if resized || self.changes {
                let _ = t.tx.try_send(Input::Size(w, h));
            }
            if !resized && !self.changes && !t.dirty && !rebuild {
                if moved {
                    tiles.set_row_data(i, tile);
                }
                continue;
            }
            t.dirty = false;
            let host = self.c.host(&t.host).ok();
            let info = format!(
                "{}    ·    {}",
                host.map_or(
                    "SSH",
                    |h| if self.c.prefs.mask && h.name.contains(&h.addr) {
                        "SSH"
                    } else {
                        h.name.as_str()
                    }
                ),
                t.status
            );
            let p = &self.c.prefs;
            let previous = tile.runs.clone();
            let palette = self.style.palette(p.theme);
            let spans = t
                .screen
                .render(
                    &palette,
                    self.style.cursor(p.cursor),
                    self.changes || rebuild,
                )
                .map(|r| prompt::run(r, t.bash.is_some()));
            let runs = if let Some(model) = previous.as_any().downcast_ref::<VecModel<Run>>() {
                let mut count = 0;
                for (i, span) in spans.enumerate() {
                    if let Some(old) = model.row_data(i) {
                        if old != span {
                            model.set_row_data(i, span);
                        }
                    } else {
                        model.push(span)
                    }
                    count += 1;
                }
                while model.row_count() > count {
                    model.remove(model.row_count() - 1);
                }
                None
            } else {
                Some(model(spans.collect()))
            };
            let online = t.link.is_some() || t.host.starts_with("gateway/") && t.phase.code == 0;
            let update = moved
                || runs.is_some()
                || tile.phase != t.phase
                || tile.context != info.as_str()
                || tile.online != online
                || self.changes;
            if update {
                tile.phase = t.phase.clone();
                tile.online = online;
                tile.context = info.into();
                if let Some(runs) = runs {
                    tile.runs = runs
                }
                tile.logo = host
                    .and_then(|h| self.icons.get(brands::os(&h.os).0))
                    .unwrap_or(&self.icons["server"])
                    .clone();
                tiles.set_row_data(i, tile);
            }
        }
        self.changes = false
    }
}
