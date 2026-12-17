use super::*;
use futures_util::{SinkExt, StreamExt};
use tero_protocol::{decode, encode};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};
pub(crate) struct Synced {
    conn: Connection,
    catalog: Value,
    base: Objects,
    delta: Delta,
}
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Intent {
    #[default]
    Refresh,
    Connect {
        import: bool,
    },
    Import,
    Resolve(bool),
}
#[derive(Default)]
pub(super) struct Sync {
    task: Option<JoinHandle<()>>,
    subscription: Option<JoinHandle<()>>,
    intent: Intent,
    next: u64,
    conflict: String,
    error: String,
}
impl Sync {
    fn unsubscribe(&mut self) {
        if let Some(task) = self.subscription.take() {
            task.abort();
        }
    }
}
impl Drop for Sync {
    fn drop(&mut self) {
        self.unsubscribe();
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}
pub(super) struct Channel {
    original: Option<Sender<Input>>,
    guest: bool,
    size: (u32, u32),
    key: String,
    room: String,
    participants: String,
    task: tokio::task::AbortHandle,
    pub local: bool,
    pub tx: Sender<Frame>,
}
impl Channel {
    pub(super) fn stop(&self) {
        self.task.abort();
    }
}
impl Hub {
    pub(super) fn room_tab(&self, key: &str) -> Option<String> {
        self.channels
            .iter()
            .find(|(_, c)| c.key == key)
            .map(|(tab, _)| tab.clone())
    }

    pub(super) fn other_records(&self, device: &str) -> std::collections::BTreeSet<String> {
        self.saved
            .vaults
            .iter()
            .filter(|v| v.device != device && v.token.starts_with("my."))
            .flat_map(Connection::local_keys)
            .cloned()
            .collect()
    }
    pub(super) fn vault_busy(&self, device: &str) -> bool {
        self.syncs.get(device).is_some_and(|s| s.task.is_some())
    }
    pub(super) fn subscribed(&self, device: &str) -> bool {
        self.syncs
            .get(device)
            .is_some_and(|s| s.subscription.is_some())
    }
    pub(super) fn schedule_vault(&mut self, device: &str) {
        if let Some(sync) = self.syncs.get_mut(device) {
            sync.next = now() + 1;
        }
    }
    fn vault_due(&self, index: usize, vault_page: bool, at: u64) -> bool {
        let c = &self.saved.vaults[index];
        let enabled = if c.token.starts_with("my.") {
            c.background
        } else {
            self.vault == index && vault_page
        };
        enabled
            && !c.paused
            && self
                .syncs
                .get(&c.device)
                .is_none_or(|s| s.task.is_none() && s.conflict.is_empty() && s.next <= at)
    }
    fn select_vault(&mut self, index: usize) {
        if let Some(old) = self.saved.vaults.get(self.vault)
            && self.vault != index
            && !old.token.starts_with("my.")
            && let Some(s) = self.syncs.get_mut(&old.device)
        {
            s.unsubscribe();
        }
        self.vault = index;
        let c = &self.saved.vaults[index];
        self.saved.active_device.clone_from(&c.device);
        self.saved.paused = c.paused;
        self.remote = Value::Null;
    }
    pub(crate) fn remote_size(&self, id: &str) -> Option<(u32, u32)> {
        self.channels.get(id).filter(|c| c.guest).map(|c| c.size)
    }
    pub(crate) fn forward(&mut self, tab: &str, data: &[u8]) {
        if let Some(c) = self.channels.get(tab)
            && c.local
        {
            for chunk in data.chunks(65536) {
                if c.tx
                    .try_send(Frame::Output {
                        data: encode(chunk),
                    })
                    .is_err()
                {
                    c.stop();
                    break;
                }
            }
        }
    }
}
async fn observe(conn: Connection, events: Sender<Event>) {
    let mut backoff = 1;
    loop {
        let listen = async {
            let url = conn.endpoint("changes")?.replacen("http", "ws", 1);
            let mut req = url.into_client_request()?;
            req.headers_mut()
                .insert("authorization", format!("Bearer {}", conn.auth()).parse()?);
            req.headers_mut()
                .insert("x-tero-device", conn.device.parse()?);
            let (mut socket, _) = connect_async(req).await?;
            backoff = 1;
            while let Some(Ok(msg)) = socket.next().await {
                if let Message::Text(topic) = msg {
                    emit(
                        &events,
                        Update::Refresh(conn.device.clone(), topic == "logs"),
                    )
                    .await;
                }
            }
            Ok::<_, anyhow::Error>(())
        };
        let _ = listen.await;
        tokio::time::sleep(Duration::from_secs(backoff)).await;
        backoff = (backoff * 2).min(60);
    }
}
async fn socket(
    conn: Connection,
    host: String,
    room: String,
    mut controls: mpsc::Receiver<Frame>,
    mut input: mpsc::Receiver<Input>,
    tx: Sender<Event>,
    tab: String,
) -> Result<()> {
    let url = conn
        .endpoint(&format!("ws/{host}/{room}"))?
        .replacen("http", "ws", 1);
    let mut req = url.into_client_request()?;
    req.headers_mut()
        .insert("authorization", format!("Bearer {}", conn.auth()).parse()?);
    req.headers_mut()
        .insert("x-tero-device", conn.device.parse()?);
    let mut attempts = 0;
    let mut joined = false;
    loop {
        if attempts > 0 {
            tokio::time::sleep(Duration::from_secs(1 << (attempts - 1))).await;
        }
        let exchange = async {
            let (mut socket, _) = tokio::time::timeout(Duration::from_secs(6),connect_async(req.clone())).await??;
            let mut ready = room == "new";
            let idle = tokio::time::sleep(Duration::from_secs(12));
            tokio::pin!(idle);
            loop {
                let frame = tokio::select! {
                    _=&mut idle => anyhow::bail!("Connection timeout"),
                    frame=controls.recv(), if ready => match frame { Some(f)=>f,None=>return Ok(()) },
                    frame=input.recv(), if ready => match frame {
                        Some(Input::Data(b))=>Frame::Input{data:encode(b)},
                        Some(Input::Size(cols,rows))=>Frame::Size{cols,rows},None=>return Ok(())
                    },
                    msg=socket.next()=> {
                        idle.as_mut().reset(tokio::time::Instant::now()+Duration::from_secs(12));
                        match msg {
                            Some(Ok(Message::Text(text)))=>{
                                let f:Frame=serde_json::from_str(&text)?;
                                if let Frame::Room {id}=&f {
                                    ensure!(room=="new" || *id==room, "Room mismatch");
                                    if !ready {
                                        while controls.try_recv().is_ok() {}
                                        while input.try_recv().is_ok() {}
                                    }
                                    ready = true;
                                    joined = true;
                                }
                                emit(&tx,Update::Socket(tab.clone(),f)).await;
                                continue
                            }
                            Some(Ok(Message::Close(_))) => return Ok(()),
                            Some(Ok(Message::Ping(_)|Message::Pong(_)))=>continue,
                            _=>anyhow::bail!("Disconnected"),
                        }
                    }
                };
                tokio::time::timeout(Duration::from_secs(4),socket.send(Message::Text(serde_json::to_string(&frame)?.into()))).await??;
            }
        }.await;
        if exchange.is_ok() || !joined || room == "new" || attempts >= 3 {
            return exchange;
        }
        attempts += 1;
    }
}
impl State {
    pub(super) fn refresh_selected_vault(&mut self, ui: &App) -> Result<()> {
        if let Some(conn) = self.hub.saved.vaults.get(self.hub.vault)
            && !conn.paused
            && !self.hub.vault_busy(&conn.device)
        {
            self.sync_vault(ui, conn.clone(), Intent::Refresh)?;
        }
        Ok(())
    }
    pub(super) fn vault_tick(&mut self, ui: &App) {
        const MAX_RUNNING: usize = 4;
        let at = now();
        let page = ui.global::<Platform>().get_page() == "Vault";
        let mut running = self.hub.syncs.values().filter(|s| s.task.is_some()).count();
        for index in 0..self.hub.saved.vaults.len() {
            if running >= MAX_RUNNING {
                break;
            }
            if self.hub.vault_due(index, page, at) {
                let conn = self.hub.saved.vaults[index].clone();
                let device = conn.device.clone();
                if let Err(e) = self.sync_vault(ui, conn, Intent::Refresh) {
                    let s = self.hub.syncs.entry(device).or_default();
                    s.next = at + 30;
                    s.error = e.to_string();
                } else {
                    running += 1;
                }
            }
        }
    }
    fn sync_vault(&mut self, ui: &App, mut conn: Connection, intent: Intent) -> Result<()> {
        let p = ui.global::<Platform>();
        let device = conn.device.clone();
        ensure!(!self.hub.vault_busy(&device), "Vault busy");
        conn.endpoint("catalog")?;
        let personal = conn.token.starts_with("my.");
        let import = matches!(intent, Intent::Connect { import: true } | Intent::Import);
        let reserved = self.hub.other_records(&device);
        let mut base = Objects::new();
        if personal {
            conn.key()?;
            base = tero_vault::objects(&self.c)?;
            let owned = conn.local_keys().collect::<std::collections::BTreeSet<_>>();
            base.retain(|id, _| {
                if import {
                    !reserved.contains(id)
                } else {
                    owned.contains(id)
                }
            });
        }
        if matches!(intent, Intent::Connect { .. } | Intent::Import) {
            ensure!(!p.get_syncing(), "Vault busy");
            p.set_syncing(true);
        }
        let tx = self.tx.clone();
        let sync = self.hub.syncs.entry(device.clone()).or_default();
        let key = sync.conflict.clone();
        sync.intent = intent;
        sync.next = now() + 30;
        if device == self.hub.saved.active_device {
            p.set_vault_refreshing(true);
        }
        sync.task = Some(tokio::spawn(async move {
            let result = async {
                let catalog = conn.request("catalog", Some(json!({}))).await?;
                ensure!(personal == (catalog["role"] == "Personal"), "Vault role");
                let mut delta = Delta::default();
                if personal {
                    let all = conn.prepare_catalog(&base, &reserved, import)?;
                    let records =
                        serde_json::from_value(conn.request("records", Some(json!([]))).await?)?;
                    let resolution = match intent {
                        Intent::Resolve(local) => Some((key.as_str(), local)),
                        _ => None,
                    };
                    delta = conn.merge(&all, records, resolution)?;
                    if !delta.upload.is_empty() {
                        conn.request("records", Some(serde_json::to_value(&delta.upload)?))
                            .await?;
                    }
                }
                Ok(Box::new(Synced {
                    conn,
                    catalog,
                    base,
                    delta,
                }))
            }
            .await;
            emit(&tx, Update::Vault(device, result)).await;
        }));
        Ok(())
    }
    pub(super) fn vault_done(
        &mut self,
        ui: &App,
        device: &str,
        result: Result<Box<Synced>>,
    ) -> Result<()> {
        let p = ui.global::<Platform>();
        let sync = self.hub.syncs.get_mut(device).context("Vault task")?;
        sync.task = None;
        let intent = sync.intent;
        let connecting = matches!(intent, Intent::Connect { .. });
        if connecting || intent == Intent::Import {
            p.set_syncing(false);
        }
        let active = device == self.hub.saved.active_device;
        if active {
            p.set_vault_refreshing(false);
        }
        let result = result.and_then(|data| self.apply_vault(ui, *data, connecting));
        if let Err(e) = result {
            if self.hub.saved.vaults.iter().any(|v| v.device == device) {
                let sync = self.hub.syncs.entry(device.to_owned()).or_default();
                sync.error = e.to_string();
                sync.next = now() + 30;
            } else {
                self.hub.syncs.remove(device);
            }
            if p.get_page() == "Vault" {
                if connecting || (active && matches!(p.get_sub().as_str(), "" | "conflict")) {
                    p.set_status(e.to_string().into());
                }
                if p.get_sub().is_empty() {
                    self.vault_choices(&p);
                }
            }
        }
        Ok(())
    }
    fn apply_vault(&mut self, ui: &App, synced: Synced, connecting: bool) -> Result<()> {
        let p = ui.global::<Platform>();
        let Synced {
            mut conn,
            catalog,
            base,
            mut delta,
        } = synced;
        let device = conn.device.clone();
        let index = self
            .hub
            .saved
            .vaults
            .iter()
            .position(|v| v.device == device)
            .unwrap_or(self.hub.saved.vaults.len());
        let personal = conn.token.starts_with("my.");
        if personal {
            let reserved = self.hub.other_records(&device);
            let current = tero_vault::objects(&self.c)?;
            // A user edit made during the request must survive the response.
            // Keep the old revision so the normal conflict UI can resolve it.
            for (id, _) in delta.pull.extract_if(.., |id, _| {
                conn.bindings
                    .get(id)
                    .is_some_and(|local| current.get(local) != base.get(local))
            }) {
                if let Some(old) = self
                    .hub
                    .saved
                    .vaults
                    .get(index)
                    .and_then(|c| c.cursor.get(&id))
                {
                    conn.cursor.insert(id.clone(), old.clone());
                } else {
                    conn.cursor.remove(&id);
                }
                delta.conflicts.push(id);
            }
            let changes = conn.localize_catalog(delta.pull, &current, &reserved)?;
            if !changes.is_empty() {
                let routes = changes
                    .keys()
                    .any(|k| k.starts_with("host/") || k.starts_with("proxy/"));
                tero_vault::apply(&mut self.c, changes)?;
                if routes {
                    self.hub.revoke(&p);
                    self.hub.stop_logs(&p);
                }
                self.render(ui);
            }
        }
        if connecting {
            conn.paused = false;
        }
        let changed = self.hub.saved.vaults.get(index) != Some(&conn);
        if index == self.hub.saved.vaults.len() {
            self.hub.saved.vaults.push(conn);
        } else {
            self.hub.saved.vaults[index] = conn;
        }
        if connecting {
            self.hub.select_vault(index);
        }
        let active = self.hub.vault == index;
        let selected = &self.hub.saved.vaults[index];
        let sync = self.hub.syncs.entry(device).or_default();
        sync.error.clear();
        sync.conflict = delta.conflicts.into_iter().next().unwrap_or_default();
        if sync.subscription.is_none()
            && !selected.paused
            && if personal {
                selected.background
            } else {
                active
            }
        {
            let credentials = Connection {
                url: selected.url.clone(),
                token: selected.token.clone(),
                device: selected.device.clone(),
                ..Default::default()
            };
            sync.subscription = Some(tokio::spawn(observe(credentials, self.tx.clone())));
        }
        if active {
            self.hub.remote = catalog;
        }
        if changed || connecting {
            self.persist_hub()?;
        }
        if p.get_page() == "Vault" && active && p.get_sub() == "key-files" {
            self.vault_choices(&p);
        }
        if p.get_page() == "Vault" && matches!(p.get_sub().as_str(), "" | "conflict") {
            if active {
                let c = &self.hub.saved.vaults[index];
                let conflict = &self.hub.syncs[&c.device].conflict;
                if !conflict.is_empty() {
                    let name = c.bindings.get(conflict).unwrap_or(conflict);
                    p.set_status(format!("{} · {}", self.tr("Конфликт", "Conflict"), name).into());
                    p.set_sub("conflict".into());
                } else {
                    p.set_status(if personal || self.c.prefs.mask {
                        "".into()
                    } else {
                        list_role(&self.hub.remote).into()
                    });
                    p.set_sub("".into());
                }
            }
            if p.get_sub().is_empty() {
                self.vault_choices(&p);
            }
        }
        Ok(())
    }
    fn saved_vault_owner(&self, url: &str) -> Option<tero_storage::VaultOwner> {
        let origin = owner::endpoint(url).ok()?;
        self.db
            .as_ref()?
            .vault_owner(Some(&tero_protocol::digest(&origin)))
            .ok()
            .flatten()
            .filter(|item| item.ready && item.url == origin)
    }

    pub(super) fn vault_choices(&self, p: &Platform) {
        p.set_has_vault(!self.hub.saved.vaults.is_empty());
        let Some(selected) = self.hub.saved.vaults.get(self.hub.vault) else {
            p.set_choices(model(vec![]));
            return;
        };
        let personal = selected.token.starts_with("my.");
        let address = |url: &str| {
            if self.c.prefs.mask {
                "••••".to_string()
            } else {
                url.to_string()
            }
        };
        p.set_vault_address(address(&selected.url).into());
        p.set_personal_vault(personal);
        p.set_vault_paused(selected.paused);
        p.set_vault_background(selected.background);
        p.set_vault_owner(self.saved_vault_owner(&selected.url).is_some());
        p.set_vault_refreshing(self.hub.vault_busy(&selected.device));
        let sync = self.hub.syncs.get(&selected.device);
        p.set_vault_failed(sync.is_some_and(|s| !s.error.is_empty()));
        p.set_vault_conflict(sync.is_some_and(|s| !s.conflict.is_empty()));
        let linked = selected
            .local_keys()
            .filter_map(|s| s.strip_prefix("host/"))
            .collect::<std::collections::BTreeSet<_>>();
        let names = self
            .c
            .hosts
            .iter()
            .filter(|h| linked.contains(h.id.as_str()))
            .map(|h| self.host_item(h).title.to_string())
            .collect::<Vec<_>>();
        p.set_vault_count(names.len() as i32);
        p.set_vault_names(
            names
                .into_iter()
                .take(4)
                .collect::<Vec<_>>()
                .join(", ")
                .into(),
        );
        let mut vaults = vec![];
        for (n, v) in self.hub.saved.vaults.iter().enumerate() {
            let sync = self.hub.syncs.get(&v.device);
            let personal = v.token.starts_with("my.");
            let state = if v.paused {
                self.tr("Пауза", "Paused")
            } else if sync.is_some_and(|s| !s.conflict.is_empty()) {
                self.tr("Конфликт", "Conflict")
            } else if sync.is_some_and(|s| !s.error.is_empty()) {
                self.tr("Ошибка синхронизации", "Sync failed")
            } else if personal && v.background {
                self.tr("Фоновая синхронизация", "Background sync")
            } else if personal {
                self.tr("Вручную", "Manual")
            } else {
                "Team"
            };
            let label = if personal {
                format!("My Key · {state}")
            } else {
                state.to_owned()
            };
            let mut item = choice("hub-select", &n.to_string(), &address(&v.url), &label);
            item.chosen = n == self.hub.vault;
            vaults.push(item)
        }
        p.set_vault_list(model(vaults));
        let mut items = vec![];
        if !personal && !selected.paused {
            for r in self.hub.remote["rooms"].as_array().into_iter().flatten() {
                items.push(choice(
                    "hub-join",
                    r["id"].as_str().unwrap_or(""),
                    &format!("Multiplayer · {}", r["host"]),
                    &r["owner"].to_string(),
                ))
            }
            for h in self.hub.remote["hosts"].as_array().into_iter().flatten() {
                if h["rights"]
                    .as_array()
                    .is_some_and(|v| v.iter().any(|r| r == "ssh"))
                {
                    items.push(choice(
                        "hub-ssh",
                        h["id"].as_str().unwrap_or(""),
                        h["name"].as_str().unwrap_or(""),
                        &format!("SSH · {}", h["group"]),
                    ))
                }
            }
            if let Some(commands) = self.hub.remote["commands"].as_object() {
                for (name, cmd) in commands {
                    if let Some(text) = cmd.as_str() {
                        items.push(choice("hub-command", name, name, &tero_ai::redact(text)));
                    }
                }
            }
        }
        if personal && !selected.paused {
            let v = selected;
            items.push(choice(
                "hub-upload-key",
                "",
                self.tr("Добавить файл закрытого ключа", "Add private key file"),
                self.tr(
                    "Выбранный файл получат все устройства My Key.",
                    "All My Key devices will receive the selected file.",
                ),
            ));
            for (id, file) in &v.files {
                items.push(choice(
                    "hub-download-key",
                    id,
                    file["name"].as_str().unwrap_or("SSH"),
                    self.tr(
                        "Сохранить ключ на этом устройстве",
                        "Save key to this device",
                    ),
                ));
            }
        }
        p.set_choices(model(items))
    }
    pub(super) fn vault_action(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        let p = ui.global::<Platform>();
        match op {
            "hub-pause" | "hub-resume" | "hub-background" => {
                let device = self.hub.saved.active_device.clone();
                ensure!(
                    self.hub.channels.is_empty()
                        && !self.hub.vault_busy(&device)
                        && !p.get_syncing(),
                    "Vault busy"
                );
                let selected = self
                    .hub
                    .saved
                    .vaults
                    .get_mut(self.hub.vault)
                    .context("Vault")?;
                if op == "hub-background" {
                    ensure!(
                        selected.token.starts_with("my.") && !selected.paused,
                        "My Key"
                    );
                    selected.background = !selected.background;
                } else {
                    selected.paused = op == "hub-pause";
                    self.hub.saved.paused = selected.paused;
                }
                let refresh = !selected.paused && (selected.background || op == "hub-resume");
                if !refresh && let Some(s) = self.hub.syncs.get_mut(&device) {
                    s.unsubscribe();
                }
                if selected.paused {
                    self.hub.remote = Value::Null;
                    p.set_status(
                        self.tr("Подключение приостановлено", "Connection paused")
                            .into(),
                    );
                }
                self.persist_hub()?;
                self.vault_choices(&p);
                if refresh {
                    self.refresh_selected_vault(ui)?;
                }
            }
            "hub-upload-key" | "hub-download-key" => {
                let v = self.hub.saved.vaults.get(self.hub.vault).context("Vault")?;
                ensure!(
                    v.token.starts_with("my.") && !v.paused && !self.hub.vault_busy(&v.device),
                    "Vault busy"
                );
                let device = v.device.clone();
                let tx = self.tx.clone();
                if op == "hub-upload-key" {
                    tokio::task::spawn_blocking(move || {
                        let r = (|| -> Result<Option<Value>> {
                            let Some(path) = rfd::FileDialog::new().pick_file() else {
                                return Ok(None);
                            };
                            ensure!(path.metadata()?.len() < 65536, "64 KiB");
                            let bytes = std::fs::read_to_string(&path)?;
                            ensure!(
                                bytes.len() <= 65536
                                    && bytes
                                        .lines()
                                        .next()
                                        .is_some_and(|s| s.starts_with("-----BEGIN ")
                                            && s.ends_with("PRIVATE KEY-----")),
                                "SSH key required"
                            );
                            Ok(Some(
                                json!({"name":path.file_name().unwrap_or_default().to_string_lossy(),"body":bytes}),
                            ))
                        })();
                        let _ =
                            tx.blocking_send(Event::Platform(Box::new(Update::KeyFile(device, r))));
                    });
                } else {
                    let body = v
                        .files
                        .get(id)
                        .and_then(|f| f["body"].as_str())
                        .context("Key")?
                        .to_owned();
                    let ok = self.tr("Ключ сохранён", "Key saved").to_string();
                    let error = self
                        .tr(
                            "Не удалось сохранить ключ. Выберите новое имя файла.",
                            "Could not save the key. Choose a new file name.",
                        )
                        .to_string();
                    tokio::task::spawn_blocking(move || {
                        let Some(path) =
                            rfd::FileDialog::new().set_file_name("tero_ssh").save_file()
                        else {
                            return;
                        };
                        let result = std::fs::File::create_new(path)
                            .and_then(|mut f| std::io::Write::write_all(&mut f, body.as_bytes()));
                        let _ = tx.blocking_send(Event::Notice(if result.is_ok() {
                            ok
                        } else {
                            error
                        }));
                    });
                }
            }
            "hub-command" => {
                let text = self.hub.remote["commands"][id]
                    .as_str()
                    .context("Command")?
                    .to_owned();
                ensure!(
                    text.len() <= 8192 && !text.chars().any(char::is_control),
                    "Invalid command"
                );
                arboard::Clipboard::new()?.set_text(text)?;
                p.set_status(self.tr("Команда скопирована", "Command copied").into());
            }
            "hub-import" | "hub-confirm-import" => {
                let c = self.hub.saved.vaults.get(self.hub.vault).context("Vault")?;
                ensure!(c.token.starts_with("my.") && !c.paused, "My Key");
                if op == "hub-import" {
                    p.set_sub("confirm-sync".into());
                    p.set_status(self.tr(
                        "Добавить в этот Vault локальные профили, пароли, папки, прокси и команды, которые ещё не связаны с Vault?",
                        "Add local profiles, passwords, folders, proxies and commands not yet linked to a vault?",
                    ).into());
                    p.set_choices(model(vec![choice(
                        "hub-confirm-import",
                        &c.device,
                        self.tr("Добавить", "Add"),
                        &c.url,
                    )]));
                } else {
                    ensure!(id == c.device && p.get_sub() == "confirm-sync", "Vault");
                    self.sync_vault(ui, c.clone(), Intent::Import)?;
                    p.set_sub("".into());
                    p.set_status("".into());
                    self.vault_choices(&p);
                }
            }
            "hub-connect" | "hub-confirm-sync" | "hub-receive" => {
                ensure!(self.hub.channels.is_empty(), "End sharing first");
                let raw = p.get_endpoint();
                if !raw.trim().is_empty() && !raw.contains("://") {
                    p.set_endpoint(format!("https://{}", raw.trim()).into());
                }
                let token = p.get_access().trim().to_owned();
                let token = if let Some(seed) = token.strip_prefix("recovery.") {
                    ensure!(decode(seed)?.len() == 32, "Recovery key");
                    format!("my.{}", tero_protocol::digest(format!("my/{seed}")))
                } else {
                    token
                };
                ensure!(!token.is_empty(), "Key");
                if op == "hub-connect"
                    && self
                        .saved_vault_owner(&p.get_endpoint())
                        .is_some_and(|owner| owner.key == token)
                {
                    p.set_access("".into());
                    p.set_status(self.tr("Ключ владельца нужен для веб-панели. Для личной синхронизации нажмите «Создать My Key».","The owner key opens the web panel. For personal sync, select Create My Key.").into());
                    return Ok(());
                }
                if op == "hub-connect" && token.starts_with("my.") {
                    p.set_sub("confirm-sync".into());
                    p.set_status(
                        self.tr(
                            "Добавить в этот Vault локальные профили, пароли, папки, прокси и команды, которые ещё не связаны с Vault?",
                            "Add local profiles, passwords, folders, proxies and commands not yet linked to a vault?",
                        )
                        .into(),
                    );
                    p.set_choices(model(vec![
                        choice(
                            "hub-confirm-sync",
                            "",
                            self.tr("Подключить и добавить", "Connect and add"),
                            &p.get_endpoint(),
                        ),
                        choice(
                            "hub-receive",
                            "",
                            self.tr("Подключить без добавления", "Connect without adding"),
                            &p.get_endpoint(),
                        ),
                    ]));
                    return Ok(());
                }
                let url = p.get_endpoint().trim().trim_end_matches('/').to_owned();
                let conn = self
                    .hub
                    .saved
                    .vaults
                    .iter()
                    .find(|c| c.token == token && c.url == url)
                    .cloned()
                    .unwrap_or_else(|| Connection {
                        token,
                        url,
                        device: uid(),
                        ..Default::default()
                    });
                self.sync_vault(
                    ui,
                    conn,
                    Intent::Connect {
                        import: op == "hub-confirm-sync",
                    },
                )?;
                p.set_access("".into());
                p.set_sub("".into());
                p.set_status("".into());
                self.vault_choices(&p);
            }
            "hub-select" => {
                ensure!(self.hub.channels.is_empty() && !p.get_syncing(), "Busy");
                let i = id.parse::<usize>()?;
                ensure!(i < self.hub.saved.vaults.len(), "Vault");
                self.hub.select_vault(i);
                p.set_sub("".into());
                self.persist_hub()?;
                p.set_status("".into());
                self.vault_choices(&p);
                self.refresh_selected_vault(ui)?;
            }
            "hub-sync" => self.refresh_selected_vault(ui)?,
            "hub-local" | "hub-remote" => {
                let c = self.hub.saved.vaults.get(self.hub.vault).context("Vault")?;
                ensure!(!c.paused && p.get_sub() == "conflict", "Vault");
                self.sync_vault(ui, c.clone(), Intent::Resolve(op == "hub-local"))?;
            }
            "hub-vaults" => p.set_sub("vault-list".into()),
            "hub-key-files" => p.set_sub("key-files".into()),
            "hub-web-owner" | "hub-web-open" => {
                let v = self.hub.saved.vaults.get(self.hub.vault).context("Vault")?;
                let item = self.saved_vault_owner(&v.url).context("Owner")?;
                if op == "hub-web-open" {
                    desktop::open_vault(&item.url)?;
                } else {
                    arboard::Clipboard::new()?.set_text(item.key)?;
                    self.notify(ui, self.tr("Ключ владельца скопирован", "Owner key copied"));
                }
            }
            "hub-members" => {
                p.set_sub("members".into());
                p.set_choices(model(
                    self.hub.remote["members"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|m| {
                            choice(
                                "hub-member",
                                m["id"].as_str().unwrap_or(""),
                                m["name"].as_str().unwrap_or(""),
                                if m["online"] == true {
                                    self.tr("В сети", "Online")
                                } else {
                                    self.tr("Не в сети", "Offline")
                                },
                            )
                        })
                        .collect(),
                ))
            }
            "hub-member" => p.set_member(id.into()),
            "hub-share" => self.start_room(ui, "personal", "new")?,
            "hub-ssh" => self.start_room(ui, id, "new")?,
            "hub-join" => {
                let host = self.hub.remote["rooms"]
                    .as_array()
                    .context("Rooms")?
                    .iter()
                    .find(|r| r["id"] == id)
                    .context("Room")?["host"]
                    .as_str()
                    .context("Host")?
                    .to_owned();
                self.start_room(ui, &host, id)?
            }
            "hub-end" => self.leave_room(ui, &ui.get_focused()),
            "hub-request" | "hub-invite" | "hub-kick" => {
                let member = p.get_member().to_string();
                let f = match op {
                    "hub-kick" => Frame::Kick { member },
                    "hub-request" => Frame::Request,
                    _ => Frame::Invite {
                        member,
                        mode: id.into(),
                        seconds: p.get_ttl().parse()?,
                    },
                };
                self.hub
                    .channels
                    .get(ui.get_focused().as_str())
                    .context("Room")?
                    .tx
                    .try_send(f)?;
            }
            _ => (),
        }
        Ok(())
    }
    pub(super) fn tick_rooms(&mut self, ui: &App) {
        let p = ui.global::<Platform>();
        if self.hub.channels.is_empty() && !p.get_shared() {
            return;
        }
        let closed: Vec<_> = self
            .hub
            .channels
            .iter()
            .filter(|(id, c)| {
                c.task.is_finished()
                    || !self
                        .tabs
                        .iter()
                        .any(|t| t.id == **id && (!c.local || t.link.is_some()))
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in closed {
            self.leave_room(ui, &id);
        }
        self.display_room(ui);
    }

    fn display_room(&self, ui: &App) {
        let p = ui.global::<Platform>();
        let current = self.hub.channels.get(ui.get_focused().as_str());
        let room = current.map_or("", |c| c.room.as_str());
        let members = current.map_or("", |c| c.participants.as_str());
        if p.get_room() != room {
            p.set_member("".into());
            p.set_room(room.into());
        }
        if p.get_participants() != members {
            p.set_participants(members.into());
        }
        if p.get_shared() != current.is_some() {
            p.set_shared(current.is_some());
        }
    }

    pub(super) fn leave_room(&mut self, ui: &App, id: &str) {
        if let Some(c) = self.hub.channels.remove(id) {
            c.stop();
            if let Ok(t) = self.tab(id) {
                if let Some(input) = c.original {
                    t.tx = input;
                    t.status = "SSH".into();
                    t.dirty = true;
                } else {
                    t.phase.code = 6;
                    t.phase.title = "Disconnected".into();
                    t.dirty = true;
                    t.task.abort();
                }
            }
        }
        self.display_room(ui);
        self.changes = true
    }
    pub(super) fn start_room(&mut self, ui: &App, host: &str, room: &str) -> Result<()> {
        ensure!(!self.hub.saved.paused, "Vault paused");
        ensure!(self.hub.channels.len() < 16, "Session limit");
        if room != "new"
            && let Some((id, _)) = self.hub.channels.iter().find(|(_, c)| c.room == room)
        {
            let id = id.clone();
            self.show_tab(ui, &id, false);
            self.hub_action(ui, "hub-hide", "")?;
            self.display_room(ui);
            return Ok(());
        }
        ensure!(tero_recovery_id(host) && tero_recovery_id(room), "Room ID");
        let conn = self
            .hub
            .saved
            .vaults
            .get(self.hub.vault)
            .context("Vault")?
            .clone();
        let local = host == "personal" && room == "new";
        let tab = if local {
            let t = self.tab(&ui.get_focused())?;
            ensure!(t.link.is_some() && t.graphic.is_none(), "SSH");
            t.id.clone()
        } else {
            uid()
        };
        ensure!(!self.hub.channels.contains_key(&tab), "Already shared");
        let (tx, rx) = mpsc::channel(128);
        let (input, feed) = mpsc::channel(128);
        let events = self.tx.clone();
        let connection_key = uid();
        let key = connection_key.clone();
        let name = host.to_owned();
        let rid = room.to_owned();
        let input2 = input.clone();
        let task = tokio::spawn(async move {
            let _keep = input2;
            let _ = socket(conn, name, rid, rx, feed, events.clone(), key.clone()).await;
            emit(&events, Update::Disconnected(key)).await;
        });
        let channel = Channel {
            original: if local {
                Some(std::mem::replace(&mut self.tab(&tab)?.tx, input.clone()))
            } else {
                None
            },
            guest: room != "new",
            size: (100, 30),
            key: connection_key,
            room: if room == "new" {
                String::new()
            } else {
                room.into()
            },
            participants: String::new(),
            task: task.abort_handle(),
            local,
            tx,
        };
        self.hub.channels.insert(tab.clone(), channel);
        let p = ui.global::<Platform>();
        if local {
            self.changes = true;
        } else {
            self.tabs.push(Tab {
                graphic: None,
                phase: Phase {
                    code: 1,
                    title: "Vault".into(),
                    ..Default::default()
                },
                pending_key: None,
                changed_key: None,
                id: tab.clone(),
                host: format!("gateway/{host}"),
                screen: Screen::new(100, 30, self.c.prefs.history),
                bash: None,
                link: None,
                tx: input,
                status: "Vault".into(),
                dirty: true,
                task,
            });
            self.show_tab(ui, &tab, false);
            self.render_tabs(ui);
            if p.get_page() != "AI" {
                self.hub_action(ui, "hub-hide", "")?;
            }
        }
        self.display_room(ui);
        Ok(())
    }
    pub(super) fn room_event(&mut self, ui: &App, id: &str, f: Frame) -> Result<()> {
        let Some(tab) = self.hub.room_tab(id) else {
            return Ok(());
        };
        let id = tab.as_str();
        let c = self.hub.channels.get_mut(id).context("Room")?;
        let local = c.local;
        match f {
            Frame::Output { data } if !local => {
                let t = self.tab(id)?;
                let _ = t.screen.feed(&decode(&data)?);
                t.dirty = true
            }
            Frame::Input { data } if local => c
                .original
                .as_ref()
                .context("Detached")?
                .try_send(Input::Data(decode(&data)?))?,
            Frame::Size { cols, rows }
                if (1..=600).contains(&cols) && (1..=300).contains(&rows) =>
            {
                if let Some(input) = &c.original {
                    input.try_send(Input::Size(cols, rows))?;
                }
                if c.guest {
                    c.size = (cols, rows);
                    self.changes = true;
                }
            }
            Frame::Room { id: key } => {
                let resumed = c.guest && c.room == key;
                c.room = key;
                let history = self.c.prefs.history;
                if !local {
                    let t = self.tab(id)?;
                    if resumed {
                        t.screen = Screen::new(100, 30, history);
                    }
                    t.phase = Phase::default();
                    t.dirty = true;
                    self.render_tabs(ui)
                }
            }
            Frame::Members {
                online, control, ..
            } => {
                let name = |k: &str| {
                    self.hub.remote["members"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|m| m["id"] == k)
                        .and_then(|m| m["name"].as_str())
                        .unwrap_or("Guest")
                        .to_owned()
                };
                let label = format!(
                    "{} · {}",
                    name(&control),
                    online
                        .iter()
                        .map(|k| name(k))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                c.participants = label.clone();
                let t = self.tab(id)?;
                t.status = format!("Multiplayer · {label}");
                t.dirty = true;
                self.changes = true;
            }
            Frame::Notice { text } => self.notify(ui, &text),
            _ => (),
        }
        self.display_room(ui);
        Ok(())
    }
}
fn tero_recovery_id(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
        && s != ".."
        && s != "."
}
fn list_role(v: &Value) -> &str {
    v["role"].as_str().unwrap_or("Vault")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        sync::Barrier,
    };

    #[tokio::test]
    async fn guest_reconnect_discards_input_until_new_snapshot() -> Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let conn = Connection {
            device: "desktop".into(),
            token: tero_vault::random(),
            url: format!("http://{}", listener.local_addr()?),
            ..Default::default()
        };
        let (events, mut rx) = mpsc::channel(16);
        let (_control, controls) = mpsc::channel(16);
        let (keys, input) = mpsc::channel(16);
        let task = tokio::spawn(socket(
            conn,
            "node".into(),
            "demo".into(),
            controls,
            input,
            events,
            "epoch".into(),
        ));
        tokio::time::timeout(Duration::from_secs(8), async {
            for i in 0..2 {
                let (stream, _) = listener.accept().await?;
                let mut ws = tokio_tungstenite::accept_async(stream).await?;
                if i == 1 {
                    keys.send(Input::Data(b"stale".to_vec()))
                        .await
                        .ok()
                        .context("Input")?;
                }
                let room = Frame::Room { id: "demo".into() };
                ws.send(Message::Text(serde_json::to_string(&room)?.into()))
                    .await?;
                let Some(Event::Platform(event)) = rx.recv().await else {
                    anyhow::bail!("Room")
                };
                assert!(matches!(*event,Update::Socket(ref key,Frame::Room{..}) if key=="epoch"));
                if i == 0 {
                    drop(ws);
                    continue;
                }
                keys.send(Input::Data(b"fresh".to_vec()))
                    .await
                    .ok()
                    .context("Input")?;
                let data = ws.next().await.context("WebSocket")??;
                let frame: Frame = serde_json::from_str(data.to_text()?)?;
                let Frame::Input { data } = frame else {
                    anyhow::bail!("Input")
                };
                assert_eq!(decode(&data)?, b"fresh");
                ws.close(None).await?;
            }
            task.await?
        })
        .await?
    }

    async fn fixture(
        device: &'static str,
        both: Arc<Barrier>,
    ) -> Result<(Connection, JoinHandle<Result<()>>)> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let c = Connection {
            device: device.into(),
            token: format!("my.{}", tero_vault::random()),
            url: format!("http://{}", listener.local_addr()?),
            background: true,
            ..Default::default()
        };
        let records = c
            .clone()
            .merge(
                &Objects::from([("snippet/check".into(), json!(device))]),
                vec![],
                None,
            )?
            .upload;
        let task = tokio::spawn(async move {
            for (route, body) in [
                ("catalog", json!({"role":"Personal","name":device})),
                ("records", json!(records)),
            ] {
                let (mut client, _) = listener.accept().await?;
                let mut request = Vec::new();
                while !request.windows(6).any(|w| &w[..4] == b"\r\n\r\n") {
                    ensure!(
                        request.len() < 8192 && client.read_buf(&mut request).await? > 0,
                        "HTTP"
                    );
                }
                ensure!(
                    request.starts_with(format!("POST /api/v1/{route} ").as_bytes()),
                    "Route"
                );
                if route == "catalog" {
                    // Neither endpoint replies until both requests are in flight.
                    both.wait().await;
                }
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.to_string().len()
                );
                client.write_all(response.as_bytes()).await?;
            }
            Ok(())
        });
        Ok((c, task))
    }

    #[tokio::test]
    async fn vault_home_separates_sync_team_and_owner_by_origin() -> Result<()> {
        i_slint_backend_testing::init_no_event_loop();
        let ui = App::new()?;
        let p = ui.global::<Platform>();
        let temp = tempfile::tempdir()?;
        let db = Store::open(&temp.path().join("vault.db"))?;
        let owner = tero_storage::VaultOwner {
            url: "https://vault.example.org".into(),
            key: tero_vault::random(),
            ready: true,
        };
        db.save_vault_owner(&tero_protocol::digest(&owner.url), &owner)?;
        let (tx, _rx) = mpsc::channel(16);
        let mut state = State::new(Some(db), Catalog::default(), tx);
        state.act(&ui, "hub-vault", "")?;
        p.set_endpoint(owner.url.as_str().into());
        p.set_access(owner.key.as_str().into());
        state.act(&ui, "hub-connect", "")?;
        assert!(p.get_access().is_empty() && !p.get_syncing() && state.hub.syncs.is_empty());
        state.hub.saved.vaults = vec![
            Connection {
                url: owner.url,
                token: format!("my.{}", tero_vault::random()),
                device: uid(),
                ..Default::default()
            },
            Connection {
                url: "https://team.example.org".into(),
                token: tero_vault::random(),
                device: uid(),
                paused: true,
                ..Default::default()
            },
        ];
        state.hub.select_vault(0);
        state.vault_choices(&p);
        assert!(p.get_personal_vault() && p.get_vault_owner());
        assert_eq!(p.get_vault_list().row_count(), 2);
        state.act(&ui, "hub-vaults", "")?;
        assert_eq!(p.get_sub(), "vault-list");
        state.act(&ui, "hub-select", "1")?;
        assert!(p.get_sub().is_empty() && p.get_vault_paused());
        assert!(!p.get_personal_vault() && !p.get_vault_owner());
        assert_eq!(p.get_choices().row_count(), 0);
        assert!(state.vault_action(&ui, "hub-web-owner", "").is_err());
        Ok(())
    }

    #[tokio::test]
    async fn concurrent_background_sync_keeps_selection_scope_and_pause() -> Result<()> {
        i_slint_backend_testing::init_no_event_loop();
        let ui = App::new()?;
        let barrier = Arc::new(Barrier::new(2));
        let (one, server_one) = fixture("one", barrier.clone()).await?;
        let (two, server_two) = fixture("two", barrier).await?;
        let manual = Connection {
            device: "manual".into(),
            token: format!("my.{}", tero_vault::random()),
            ..Default::default()
        };
        let saved = Saved {
            vaults: vec![one, two, manual],
            active_device: "two".into(),
            ..Default::default()
        };
        let (tx, mut rx) = mpsc::channel(16);
        let mut state = State::new(
            None,
            Catalog {
                local_platform: serde_json::to_value(saved)?,
                snippets: [("local".into(), "untouched".into())].into(),
                ..Default::default()
            },
            tx,
        );
        state.vault_tick(&ui);
        assert!(state.hub.vault_busy("one") && state.hub.vault_busy("two"));
        assert!(!state.hub.syncs.contains_key("manual"));
        for _ in 0..2 {
            let event = tokio::time::timeout(Duration::from_secs(8), rx.recv())
                .await?
                .context("Event")?;
            state.handle(&ui, event)?;
        }
        server_one.await??;
        server_two.await??;
        assert_eq!(state.hub.saved.active_device, "two");
        assert_eq!(state.hub.remote["name"], "two");
        assert_eq!(state.c.snippets["local"], "untouched");
        assert_eq!(state.c.snippets.len(), 3);
        for c in &state.hub.saved.vaults[..2] {
            assert_eq!(c.bindings.len(), 1);
            let local = c.bindings["snippet/check"]
                .strip_prefix("snippet/")
                .unwrap();
            assert_eq!(state.c.snippets[local], c.device);
            assert!(state.hub.subscribed(&c.device));
        }
        state.vault_action(&ui, "hub-pause", "")?;
        assert!(state.hub.subscribed("one"));
        assert!(!state.hub.subscribed("two"));
        let restored = Hub::load(&state.c);
        assert!(restored.vault_due(0, false, now()));
        assert!(!restored.vault_due(1, false, now()));
        assert!(!restored.vault_due(2, false, now()));
        Ok(())
    }
}
