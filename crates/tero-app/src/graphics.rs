use super::*;
use forms::{button, entry, field, toggle};
use tokio::{net::TcpListener, time::timeout};
use zeroize::Zeroizing;

#[derive(Default)]
pub(super) struct Manager {
    pub pending: Option<(String, String)>,
    bridges: Vec<tokio::task::JoinHandle<()>>,
}
impl Drop for Manager {
    fn drop(&mut self) {
        for task in &self.bridges {
            task.abort()
        }
    }
}

pub(super) struct Surface {
    input: Option<mpsc::Sender<Vec<u8>>>,
    pub frame: Option<Image>,
    pub release: Option<tokio::sync::oneshot::Sender<()>>,
}
impl Surface {
    pub fn vnc(&self) -> bool {
        self.input.is_some()
    }
    pub fn protocol(&self) -> &'static str {
        if self.vnc() { "VNC" } else { "X11" }
    }
    pub fn action(&self) -> &'static str {
        if self.vnc() { "gfx-vnc" } else { "gfx-x11" }
    }
    pub fn update(&mut self, frame: vnc::Frame) {
        let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
            &frame.pixels,
            frame.width.into(),
            frame.height.into(),
        );
        self.frame = Some(Image::from_rgba8(buf));
    }
    pub fn pointer(&self, buttons: i32, x: i32, y: i32) {
        if let (Some(tx), Some(img)) = (&self.input, &self.frame) {
            let point = |i: i32, n: u32| i.clamp(0, n.saturating_sub(1) as i32) as u16;
            let size = img.size();
            let _ = tx.try_send(vnc::pointer(
                (buttons & 31) as u8,
                point(x, size.width),
                point(y, size.height),
            ));
        }
    }
    pub fn key(&self, m: i32, k: &str) {
        if let Some(tx) = &self.input {
            let packet = vnc::key(k, m);
            if !packet.is_empty() {
                let _ = tx.try_send(packet);
            }
        }
    }
}
enum Request {
    Vnc(u16, Zeroizing<String>),
    X11(u16, PathBuf),
}
impl State {
    fn linked(&self, host: &str) -> Option<Arc<Session>> {
        self.tabs
            .iter()
            .find(|t| t.host == host && t.link.is_some() && t.phase.code == 0)
            .and_then(|t| t.link.clone())
    }
    pub(super) fn graphics_action(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        let ru = self.c.prefs.ru;
        let tr = |ru_text: &'static str, en: &'static str| if ru { ru_text } else { en };
        let key = if op == "graphics" && id.is_empty() {
            self.tabs
                .iter()
                .find(|t| t.id == ui.get_focused().as_str())
                .map(|t| t.host.clone())
                .unwrap_or_else(|| ui.get_chosen().to_string())
        } else if op.starts_with("gfx-") && id.is_empty() && self.dialog.kind.starts_with("gfx-") {
            self.dialog.id.clone()
        } else {
            id.to_string()
        };
        let op = if op == "graphics" { "gfx-rdp" } else { op };
        let h = self.c.host(&key).ok();
        let host_name = h
            .map(|h| self.host_item(h).title.to_string())
            .unwrap_or_default();
        let heading = if host_name.is_empty() {
            tr("Рабочий стол", "Remote desktop").to_owned()
        } else {
            host_name
        };
        let online = self.linked(&key).is_some();
        let connect = tr("Подключиться", "Connect");
        let (msg, ok, fields) = match op {
            "gfx-rdp" => {
                let mut fields = vec![];
                if h.is_none() || !self.c.prefs.mask {
                    fields.push(field(
                        tr("Компьютер", "Computer"),
                        h.map_or("", |h| &h.addr),
                        "computer",
                    ));
                }
                fields.push(entry(tr("Порт RDP", "RDP port"), 3389));
                fields.push(toggle(tr("На весь экран", "Full screen"), false));
                if online {
                    fields.push(toggle(
                        tr("Через SSH на этом сервере", "Via SSH on this server"),
                        false,
                    ));
                }
                (
                    tr(
                        "Windows откроет отдельное окно и запросит данные для входа.",
                        "Windows will open a separate window and prompt for credentials.",
                    ),
                    connect,
                    fields,
                )
            }
            "gfx-vnc" | "gfx-x11" if h.is_none() || !online => {
                if h.is_none() {
                    let mut fields = vec![];
                    for host in &self.c.hosts {
                        let row = self.host_item(host);
                        let mut b = button(&row.title, op, &host.id);
                        b.brand = row.pic;
                        fields.push(b);
                    }
                    if fields.is_empty() {
                        fields.push(button(tr("Добавить сервер", "Add server"), "new", ""));
                    }
                    (
                        tr("Выберите сервер SSH.", "Choose an SSH server."),
                        "",
                        fields,
                    )
                } else {
                    (
                        tr(
                            "Сначала подключитесь по SSH. После входа Tero вернётся к настройкам графики.",
                            "Connect via SSH first. Tero will return to the display settings after sign-in.",
                        ),
                        tr("Открыть SSH", "Open SSH"),
                        vec![],
                    )
                }
            }
            "gfx-vnc" => (
                tr(
                    "Tero откроет рабочий стол в панели через SSH. На сервере должен работать VNC с доступом через 127.0.0.1.",
                    "Tero opens a pane over SSH. The VNC server must be reachable at 127.0.0.1 on the remote host.",
                ),
                connect,
                vec![
                    entry(tr("Порт VNC", "VNC port"), 5900),
                    field(
                        tr("Пароль VNC, до 8 байт", "VNC password, up to 8 bytes"),
                        "",
                        "secret",
                    ),
                    toggle(tr("Рядом с терминалом", "Beside terminal"), true),
                ],
            ),
            "gfx-x11" => (
                tr(
                    "Откроется терминал с X11. Запустите приложение в нём. Нужны локальный X-сервер с Xauthority и разрешённый X11 на сервере. Подключайте только доверенные серверы.",
                    "Start a GUI app in the new X11 terminal. Requires a local X server with Xauthority and SSH X11 forwarding. Use trusted servers only.",
                ),
                tr("Открыть X11", "Open X11"),
                vec![
                    entry(tr("Номер дисплея на ПК", "Local display number"), 0),
                    {
                        let mut f = entry(tr("Файл Xauthority на ПК", "Local Xauthority file"), "");
                        f.hint = tr("Автоматически", "Automatic").into();
                        f
                    },
                    toggle(tr("Рядом с терминалом", "Beside terminal"), true),
                ],
            ),
            _ => bail!("Graphics"),
        };
        self.sheet(ui, op, &key, &heading, msg, ok, fields);
        Ok(())
    }
    pub(super) fn graphics_submit(&mut self, ui: &App) -> Result<()> {
        let host = self.dialog.id.clone();
        let action = self.dialog.kind.clone();
        let v = &self.dialog.values;
        let port = |s: &str| {
            s.trim()
                .parse::<u16>()
                .ok()
                .filter(|n| *n != 0)
                .context(self.tr(
                    "Укажите порт от 1 до 65535.",
                    "Enter a port from 1 to 65535.",
                ))
        };
        if action == "gfx-rdp" {
            let masked = ui.get_fields().row_data(0).context("RDP")?.kind != "computer";
            let off = usize::from(!masked);
            let name = if masked {
                self.c.host(&host)?.addr.as_str()
            } else {
                v[0].trim()
            };
            ensure!(v.len() >= off + 2, "RDP");
            let port = port(&v[off])?;
            let full = v[off + 1] == "1";
            if v.get(off + 2).is_some_and(|s| s == "1") {
                ensure!(
                    name == self.c.host(&host)?.addr,
                    "{}",
                    self.tr(
                        "Для туннеля верните адрес выбранного сервера.",
                        "Use the selected server address for a tunnel."
                    )
                );
                let link = self.linked(&host).context("SSH")?;
                self.graphics.bridges.retain(|t| !t.is_finished());
                ensure!(self.graphics.bridges.len() < 8, "RDP · 8");
                let tx = self.tx.clone();
                let msg = self.tr(
                    "Не удалось открыть RDP через SSH.",
                    "Could not open RDP over SSH.",
                );
                self.graphics.bridges.push(tokio::spawn(async move {
                    if rdp_tunnel(link, port, full).await.is_err() {
                        let _ = tx.send(Event::Notice(msg.into())).await;
                    }
                }));
            } else {
                desktop::rdp(name, port, full)?;
            }
            self.dismiss(ui);
            return Ok(());
        }
        if v.is_empty() {
            ensure!(!host.is_empty(), "SSH");
            self.connect(ui, &host, false)?;
            self.graphics.pending = Some((ui.get_focused().to_string(), action));
            return Ok(());
        }
        let link = self
            .linked(&host)
            .context(self.tr("Откройте сеанс SSH заново.", "Reconnect to SSH."))?;
        let split = v.last().is_some_and(|s| s == "1");
        let request = if action == "gfx-vnc" {
            let port = port(&v[0])?;
            ensure!(
                v[1].len() <= 8,
                "{}",
                self.tr(
                    "Пароль VNC длиннее 8 байт.",
                    "The VNC password exceeds 8 bytes."
                )
            );
            ensure!(
                self.tabs
                    .iter()
                    .filter(|t| t.graphic.as_ref().is_some_and(Surface::vnc))
                    .count()
                    < 4,
                "VNC · 4"
            );
            Request::Vnc(port, Zeroizing::new(v[1].clone()))
        } else {
            let display = v[0]
                .trim()
                .parse::<u16>()
                .ok()
                .filter(|n| *n <= 99)
                .context("DISPLAY · 0–99")?;
            let path = if v[1].trim().is_empty() {
                std::env::var_os("XAUTHORITY")
                    .map(PathBuf::from)
                    .or_else(|| dirs::home_dir().map(|p| p.join(".Xauthority")))
                    .context("Xauthority")?
            } else {
                PathBuf::from(v[1].trim())
            };
            ensure!(
                matches!(path.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)))
                    && path.is_absolute(),
                "Xauthority"
            );
            Request::X11(display, path)
        };
        self.begin_graphic(ui, host, link, request, split)
    }
    fn begin_graphic(
        &mut self,
        ui: &App,
        host: String,
        link: Arc<Session>,
        request: Request,
        split: bool,
    ) -> Result<()> {
        let current = ui.get_focused().to_string();
        let previous = self
            .tabs
            .iter()
            .find(|t| t.id == current && t.host == host && t.graphic.is_some() && t.phase.code >= 6)
            .map(|t| t.id.clone());
        let target = self
            .tabs
            .iter()
            .find(|t| t.id == current && t.host == host)
            .or_else(|| {
                self.tabs
                    .iter()
                    .find(|t| t.host == host && t.link.is_some())
            })
            .map(|t| t.id.clone());
        let split = split && target.is_some() && previous.is_none();
        if split {
            let target = target.unwrap();
            ensure!(
                self.tiling.siblings(&target).len() < tiling::MAX_PANES,
                "{}",
                self.tr(
                    "В одной раскладке до восьми панелей.",
                    "A layout can have up to eight panes."
                )
            );
            self.focus_tile(ui, &target);
            self.tiling.stacked = false;
        }
        let (input, mut rx) = mpsc::channel(128);
        let (user, commands) = mpsc::channel(128);
        let view = Surface {
            input: matches!(request, Request::Vnc(..)).then_some(user),
            frame: None,
            release: None,
        };
        let id = uid();
        let tid = id.clone();
        let tx = self.tx.clone();
        let remote = link.clone();
        let task = tokio::spawn(async move {
            let run = async {
                match request {
                    Request::Vnc(port, password) => {
                        let stream = remote.desktop_stream(port).await?;
                        vnc::run(stream, password, &tid, &tx, commands).await?;
                    }
                    Request::X11(display, path) => {
                        let (mut shell, _permit) =
                            timeout(Duration::from_secs(12), remote.x11_shell(display, &path))
                                .await??;
                        tx.send(Event::Graphic(tid.clone(), true)).await.ok();
                        sessions::interact(&tx, &tid, &mut rx, &mut shell).await?;
                    }
                }
                Ok::<_, anyhow::Error>(())
            };
            let ok = run.await.is_ok();
            let _ = tx
                .send(if ok {
                    Event::End(tid, "Exit".into())
                } else {
                    Event::Graphic(tid, false)
                })
                .await;
        });
        let tab = Tab {
            phase: Phase {
                code: 1,
                title: self.tr("Подключение", "Connecting").into(),
                ..Default::default()
            },
            pending_key: None,
            changed_key: None,
            id: id.clone(),
            host,
            screen: Screen::new(100, 30, self.c.prefs.history),
            bash: None,
            link: Some(link),
            tx: input,
            status: view.protocol().into(),
            dirty: true,
            task,
            graphic: Some(view),
        };
        if let Some(prev) = previous {
            self.tiling.replace(&prev, &id, false);
            *self.tab(&prev)? = tab;
        } else {
            self.tabs.push(tab);
        }
        self.dismiss(ui);
        self.show_tab(ui, &id, split);
        self.render(ui);
        Ok(())
    }
    pub(super) fn graphic_state(&mut self, ui: &App, id: &str, ok: bool) {
        let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        let Some(view) = &mut t.graphic else { return };
        let ru = self.c.prefs.ru;
        if ok {
            t.phase = Phase::default();
            t.status = format!("{} · SSH", view.protocol())
        } else {
            t.link = None;
            view.frame = None;
            let info = match (view.vnc(), ru) {
                (true, true) => {
                    "Проверьте порт, пароль VNC и доступ через SSH. Поддерживаются RFB 3.3, 3.7 и 3.8."
                }
                (true, false) => {
                    "Check the VNC port, password and SSH forwarding. Supported RFB versions are 3.3, 3.7 and 3.8."
                }
                (false, true) => {
                    "Проверьте X-сервер на ПК, дисплей и Xauthority. На сервере нужны X11Forwarding и xauth."
                }
                (false, false) => {
                    "Check the local X server, display and Xauthority. The SSH server needs X11Forwarding and xauth."
                }
            };
            t.phase = Phase {
                code: 6,
                title: if ru {
                    "Не удалось открыть сеанс"
                } else {
                    "Could not open session"
                }
                .into(),
                info: info.into(),
                ..Default::default()
            };
        }
        t.dirty = true;
        self.changes = true;
        self.render(ui);
    }
}
async fn rdp_tunnel(link: Arc<Session>, port: u16, full: bool) -> Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let mut child = desktop::rdp("127.0.0.1", listener.local_addr()?.port(), full)?;
    let mut copies = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            _=child.wait()=>break,
            socket=listener.accept(),if copies.len()<4=>{
                let (mut socket,_)=socket?;
                let session=link.clone();
                copies.spawn(async move{
                    let mut target=session.desktop_stream(port).await?;
                    tokio::io::copy_bidirectional(&mut socket,&mut target).await?;
                    Ok::<_,anyhow::Error>(())
                });
            }
            Some(result)=copies.join_next(),if !copies.is_empty()=>result??,
        }
    }
    Ok(())
}
