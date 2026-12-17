use anyhow::{Context, Result, bail, ensure};
mod x11;
pub use russh::ChannelMsg as Message;
use russh::{Channel, ChannelMsg, client, keys};
pub use russh_sftp::client::SftpSession;
pub use russh_sftp::protocol::{FileAttributes, OpenFlags};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tero_core::Host;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt, copy_bidirectional},
    net::{TcpListener, TcpStream},
    time::timeout,
};
pub use x11::X11Permit;
pub fn generate(path: &std::path::Path, password: &str) -> Result<()> {
    use keys::ssh_key::LineEnding;
    use std::io::Write;
    let mut rng = rand::rng();
    let mut key = keys::PrivateKey::random(&mut rng, keys::Algorithm::Ed25519)?;
    if !password.is_empty() {
        key = key.encrypt(&mut rng, password.as_bytes())?
    }
    let pem = key.to_openssh(LineEnding::LF)?;
    let public = key.public_key().to_openssh()?;
    let mut public_file = path.as_os_str().to_os_string();
    public_file.push(".pub");
    ensure!(
        !std::path::Path::new(&public_file).exists(),
        "Public key already exists"
    );
    std::fs::File::create_new(path)?.write_all(pem.as_bytes())?;
    std::fs::File::create_new(public_file)?.write_all(public.as_bytes())?;
    Ok(())
}
pub type Shell = Channel<client::Msg>;
type Link = client::Handle<Verifier>;
#[derive(Debug)]
pub struct Unknown(pub String, pub String);
impl std::fmt::Display for Unknown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Unverified key for {}: {}", self.0, self.1)
    }
}
impl std::error::Error for Unknown {}

#[derive(Debug, Clone)]
pub struct ChangedKey {
    pub endpoint: String,
    pub hop: usize,
    pub algorithm: String,
    pub expected: String,
    pub received: String,
}
impl std::fmt::Display for ChangedKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HOST KEY CHANGED · {}", self.algorithm)
    }
}
impl std::error::Error for ChangedKey {}

struct ObservedKey {
    fingerprint: String,
    algorithm: String,
}
use tokio::sync::oneshot;
type Challenge = (String, oneshot::Sender<bool>);
pub enum Progress {
    Opening(usize),
    Verifying,
    Trust {
        endpoint: String,
        fingerprint: String,
        reply: oneshot::Sender<bool>,
    },
    Authenticating,
    Shell,
}
struct Verifier {
    displays: x11::Displays,
    challenge: Option<oneshot::Sender<Challenge>>,
    expected: Option<String>,
    received: Arc<Mutex<Option<ObservedKey>>>,
    reverse: BTreeMap<u32, String>,
}
impl client::Handler for Verifier {
    type Error = russh::Error;
    async fn check_server_key(
        &mut self,
        key: &keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let fp = key
            .public_key()
            .fingerprint(keys::HashAlg::Sha256)
            .to_string();
        *self.received.lock().unwrap() = Some(ObservedKey {
            fingerprint: fp.clone(),
            algorithm: key.public_key().algorithm().to_string(),
        });
        if self.expected.is_none()
            && let Some(challenge) = self.challenge.take()
        {
            let (reply, answer) = oneshot::channel();
            if challenge.send((fp.clone(), reply)).is_ok() && answer.await.unwrap_or(false) {
                self.expected = Some(fp.clone());
            }
        }
        Ok(self.expected.as_ref() == Some(&fp))
    }
    async fn server_channel_open_x11(
        &mut self,
        ch: Shell,
        _: &str,
        _: u32,
        reply: client::ChannelOpenHandle,
        _: &mut client::Session,
    ) -> Result<(), Self::Error> {
        self.displays.accept(ch, reply).await;
        Ok(())
    }
    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        ch: Shell,
        _: &str,
        port: u32,
        _: &str,
        _: u32,
        reply: client::ChannelOpenHandle,
        _: &mut client::Session,
    ) -> Result<(), Self::Error> {
        if let Some(target) = self.reverse.get(&port).cloned() {
            tokio::spawn(async move {
                if let Ok(mut local) = TcpStream::connect(target).await {
                    reply.accept().await;
                    let _ = copy_bidirectional(&mut local, &mut ch.into_stream()).await;
                } else {
                    reply.reject(russh::ChannelOpenFailure::ConnectFailed).await
                }
            });
        } else {
            reply
                .reject(russh::ChannelOpenFailure::AdministrativelyProhibited)
                .await;
        }
        Ok(())
    }
}
async fn first(h: &Host) -> Result<TcpStream> {
    if h.proxy.is_empty() {
        return Ok(TcpStream::connect((h.addr.as_str(), h.port)).await?);
    }
    let (kind, rest) = h
        .proxy
        .split_once("://")
        .context("Expected socks5:// or http://")?;
    let (credentials, proxy) = rest.rsplit_once('@').unwrap_or(("", rest));
    let dst = (h.addr.as_str(), h.port);
    if kind == "socks5" {
        let s = if let Some((u, p)) = credentials.split_once(':') {
            tokio_socks::tcp::Socks5Stream::connect_with_password(proxy, dst, u, p).await?
        } else {
            tokio_socks::tcp::Socks5Stream::connect(proxy, dst).await?
        };
        return Ok(s.into_inner());
    }
    ensure!(kind == "http", "Unsupported proxy");
    let mut s = TcpStream::connect(proxy).await?;
    let addr = if h.addr.contains(':') {
        h.endpoint()
    } else {
        format!("{}:{}", h.addr, h.port)
    };
    use base64::Engine;
    let auth = if credentials.is_empty() {
        String::new()
    } else {
        format!(
            "Proxy-Authorization: Basic {}\r\n",
            base64::engine::general_purpose::STANDARD.encode(credentials)
        )
    };
    s.write_all(format!("CONNECT {addr} HTTP/1.1\r\nHost: {addr}\r\n{auth}\r\n").as_bytes())
        .await?;
    let mut header = vec![];
    while !header.ends_with(b"\r\n\r\n") {
        ensure!(header.len() < 16384, "Proxy response too large");
        header.push(s.read_u8().await?)
    }
    ensure!(
        String::from_utf8_lossy(&header).split_whitespace().nth(1) == Some("200"),
        "CONNECT rejected"
    );
    Ok(s)
}
async fn auth(link: &mut Link, h: &Host, inline: &str) -> Result<()> {
    let u = h.user.as_str();
    if !h.key.is_empty() || !inline.is_empty() {
        let password = (!h.secret.is_empty()).then_some(h.secret.as_str());
        let key = if inline.is_empty() {
            keys::load_secret_key(&h.key, password)?
        } else {
            keys::decode_secret_key(inline, password)?
        };
        let hash = link.best_supported_rsa_hash().await?.flatten();
        ensure!(
            link.authenticate_publickey(u, keys::PrivateKeyWithHashAlg::new(Arc::new(key), hash))
                .await?
                .success(),
            "Key rejected"
        )
    } else if !h.secret.is_empty() {
        ensure!(
            link.authenticate_password(u, h.secret.as_str())
                .await?
                .success(),
            "Password rejected"
        )
    } else {
        #[cfg(windows)]
        let mut agent =
            keys::agent::client::AgentClient::connect_named_pipe(r"\\.\pipe\openssh-ssh-agent")
                .await
                .context("OpenSSH agent")?;
        #[cfg(unix)]
        let mut agent = keys::agent::client::AgentClient::connect_env().await?;
        let hash = link.best_supported_rsa_hash().await?.flatten();
        for id in agent.request_identities().await? {
            if link
                .authenticate_publickey_with(u, id.public_key().into_owned(), hash, &mut agent)
                .await?
                .success()
            {
                return Ok(());
            }
        }
        bail!("Agent has no accepted key")
    }
    Ok(())
}
async fn wait_for_request(channel: &mut Shell, request: &str) -> Result<()> {
    // OpenSSH can expand its initial channel window before replying to a PTY or shell request.
    loop {
        match channel.wait().await {
            Some(ChannelMsg::WindowAdjusted { .. }) => continue,
            Some(ChannelMsg::Success) => return Ok(()),
            Some(ChannelMsg::Failure) => bail!("{request} rejected"),
            _ => bail!("Channel closed or unexpected reply during {request}"),
        }
    }
}
pub struct Session {
    displays: x11::Displays,
    links: Vec<Arc<Link>>,
    tunnels: Vec<tokio::task::JoinHandle<()>>,
}
impl Drop for Session {
    fn drop(&mut self) {
        for t in &self.tunnels {
            t.abort()
        }
    }
}
impl Session {
    fn link(&self) -> &Arc<Link> {
        self.links.last().unwrap()
    }
    pub async fn connect(
        route: &[Host],
        pins: &BTreeMap<String, String>,
        interactive: bool,
    ) -> Result<Self> {
        Self::open(route, &mut pins.clone(), interactive, None).await
    }
    pub async fn open(
        route: &[Host],
        pins: &mut BTreeMap<String, String>,
        interactive: bool,
        notify: Option<&(dyn Fn(Progress) + Sync)>,
    ) -> Result<Self> {
        Self::open_inner(route, pins, interactive, notify, "").await
    }
    pub async fn gateway(h: Host, pins: &BTreeMap<String, String>, key: &str) -> Result<Self> {
        ensure!(
            pins.contains_key(&h.endpoint()) && (!key.is_empty() || !h.secret.is_empty()),
            "Missing credentials or trust"
        );
        Self::open_inner(&[h], &mut pins.clone(), false, None, key).await
    }
    async fn open_inner(
        route: &[Host],
        pins: &mut BTreeMap<String, String>,
        interactive: bool,
        notify: Option<&(dyn Fn(Progress) + Sync)>,
        inline: &str,
    ) -> Result<Self> {
        ensure!(!route.is_empty(), "No route");
        let mut links: Vec<Arc<Link>> = vec![];
        let displays = x11::Displays::default();
        let mut pending = Vec::new();
        for (i, h) in route.iter().enumerate() {
            h.validate()?;
            let mut reverse = BTreeMap::new();
            if interactive && i + 1 == route.len() {
                for spec in h.tunnels.lines().filter(|l| !l.trim().is_empty()) {
                    let mut words = spec.split_whitespace();
                    let kind = words.next().unwrap();
                    let port = words.next().context("Port")?.parse::<u16>()?;
                    let addr = words.next().unwrap_or("").to_string();
                    ensure!(
                        port > 0
                            && matches!(kind, "L" | "R" | "D")
                            && (kind == "D" || addr.contains(':')),
                        "L/R port host:port or D port"
                    );
                    if kind == "R" {
                        reverse.insert(port as u32, addr.clone());
                    }
                    pending.push((kind, port, addr));
                }
            }
            let received = Arc::new(Mutex::new(None));
            let expected = pins.get(&h.endpoint()).cloned();
            if let Some(report) = notify {
                report(Progress::Opening(i));
            }
            let (challenge, mut pending_key) = oneshot::channel();
            let ask = notify.is_some() && interactive && expected.is_none();
            let handler = Verifier {
                displays: if interactive && i + 1 == route.len() {
                    displays.clone()
                } else {
                    Default::default()
                },
                challenge: ask.then_some(challenge),
                expected: expected.clone(),
                received: received.clone(),
                reverse,
            };
            let config = Arc::new(client::Config {
                keepalive_interval: Some(Duration::from_secs(30)),
                ..Default::default()
            });
            let result = {
                let handshake = async {
                    let link = if let Some(prev) = links.last() {
                        let ch = prev
                            .channel_open_direct_tcpip(&h.addr, h.port as u32, "127.0.0.1", 0)
                            .await?;
                        if let Some(report) = notify {
                            report(Progress::Verifying);
                        }
                        client::connect_stream(config, ch.into_stream(), handler).await?
                    } else {
                        let stream = first(h).await?;
                        stream.set_nodelay(true)?;
                        if let Some(report) = notify {
                            report(Progress::Verifying);
                        }
                        client::connect_stream(config, stream, handler).await?
                    };
                    Ok::<_, anyhow::Error>(link)
                };
                tokio::pin!(handshake);
                let deadline = Duration::from_secs(20);
                tokio::select! {
                    result=timeout(deadline,&mut handshake)=>result.context("SSH handshake timed out")?,
                    Ok((fingerprint,accept))=&mut pending_key, if ask=>{
                        let (reply,answer)=oneshot::channel();
                        let endpoint=h.endpoint();
                        if let Some(report)=notify{
                            report(Progress::Trust{endpoint:endpoint.clone(),fingerprint:fingerprint.clone(),reply});
                        }
                        // Suspend the handshake deadline while the user checks the fingerprint.
                        ensure!(timeout(Duration::from_secs(120),answer).await.context("Fingerprint timed out")?.unwrap_or(false),"Host key not accepted");
                        accept.send(true).map_err(|_|anyhow::anyhow!("Handshake closed"))?;
                        pins.insert(endpoint,fingerprint);
                        timeout(deadline,&mut handshake).await.context("SSH handshake timed out")?
                    }
                }
            };
            let mut link = match result {
                Ok(l) => l,
                Err(e) => {
                    if let Some(key) = received.lock().unwrap().take() {
                        let fp = key.fingerprint;
                        match expected {
                            None if !ask => return Err(Unknown(h.endpoint(), fp).into()),
                            Some(old) if old != fp => {
                                return Err(ChangedKey {
                                    endpoint: h.endpoint(),
                                    hop: i,
                                    algorithm: key.algorithm,
                                    expected: old,
                                    received: fp,
                                }
                                .into());
                            }
                            _ => (),
                        }
                    }
                    return Err(e);
                }
            };
            if let Some(report) = notify {
                report(Progress::Authenticating);
            }
            timeout(Duration::from_secs(30), auth(&mut link, h, inline))
                .await
                .context("Authentication timed out")??;
            links.push(Arc::new(link))
        }
        let mut session = Self {
            displays,
            links,
            tunnels: vec![],
        };
        for (kind, port, addr) in pending {
            let link = session.link().clone();
            if kind == "R" {
                link.tcpip_forward("127.0.0.1", port as u32).await?;
                continue;
            }
            let listener = TcpListener::bind(("127.0.0.1", port)).await?;
            let dynamic = kind == "D";
            session.tunnels.push(tokio::spawn(async move{
 let mut tasks=tokio::task::JoinSet::new();
 loop{tokio::select!{
 Ok((socket,_))=listener.accept(),if tasks.len()<64=>{let l=link.clone();let a=addr.clone();tasks.spawn(async move{forward(l,socket,dynamic,a).await});}
 _=tasks.join_next(),if !tasks.is_empty()=>{}
 }}
 }));
        }
        Ok(session)
    }
    pub async fn desktop_stream(
        &self,
        port: u16,
    ) -> Result<impl tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin + use<>> {
        ensure!(port > 0, "Port");
        Ok(timeout(
            Duration::from_secs(12),
            self.link()
                .channel_open_direct_tcpip("127.0.0.1", port as u32, "127.0.0.1", 0),
        )
        .await??
        .into_stream())
    }
    pub async fn shell(&self, w: u32, h: u32) -> Result<Shell> {
        self.interactive(w, h, None).await
    }
    pub async fn interactive(&self, w: u32, h: u32, command: Option<&str>) -> Result<Shell> {
        let mut ch = self.link().channel_open_session().await?;
        ch.request_pty(true, "xterm-256color", w, h, 0, 0, &[])
            .await?;
        wait_for_request(&mut ch, "PTY").await?;
        if let Some(command) = command {
            ch.exec(true, command.as_bytes()).await?;
        } else {
            ch.request_shell(true).await?;
        }
        wait_for_request(&mut ch, "Shell").await?;
        Ok(ch)
    }
    pub async fn sftp(&self) -> Result<SftpSession> {
        let ch = self.link().channel_open_session().await?;
        ch.request_subsystem(true, "sftp").await?;
        Ok(SftpSession::new(ch.into_stream()).await?)
    }
    // The remote interpreter is only requested after the ZIP option is confirmed.
    pub async fn download_zip(
        &self,
        directory: &str,
        entries: &[&str],
        out: &mut tokio::fs::File,
        max_bytes: u64,
    ) -> Result<()> {
        const HELPER: &str = include_str!("download_zip.py");
        ensure!(!HELPER.contains('\''), "Invalid helper");
        let manifest = serde_json::to_vec(&(directory, entries))?;
        ensure!(manifest.len() <= 8 * 1024 * 1024, "Manifest exceeds 8 MiB");
        let mut ch = self.link().channel_open_session().await?;
        ch.exec(true, format!("python3 -I -c '{HELPER}'").as_bytes())
            .await?;
        ch.data_bytes(manifest).await?;
        ch.eof().await?;
        let mut size = 0u64;
        let mut code = None;
        while let Some(m) = timeout(Duration::from_secs(120), ch.wait()).await? {
            match m {
                ChannelMsg::Data { data } => {
                    if size == 0 {
                        ensure!(
                            data.starts_with(b"PK") || data.as_ref() == b"P",
                            "Invalid ZIP response"
                        );
                    }
                    size = size.saturating_add(data.len() as u64);
                    ensure!(size <= max_bytes, "ZIP exceeds transfer limit");
                    out.write_all(&data).await?;
                }
                ChannelMsg::ExitStatus { exit_status } => code = Some(exit_status),
                ChannelMsg::Failure => bail!("ZIP exec rejected"),
                _ => (),
            }
        }
        ensure!(code == Some(0) && size >= 22, "ZIP · python3");
        out.flush().await?;
        Ok(())
    }
    pub async fn exec(&self, cmd: &str, seconds: u64) -> Result<String> {
        Ok(self.exec_timed(cmd, seconds).await?.0)
    }
    pub async fn exec_timed(&self, cmd: &str, seconds: u64) -> Result<(String, u64)> {
        let (code, text, channel_ms) = self.exec_status(cmd, seconds).await?;
        ensure!(code == 0, "Exit Some({code}): {text}");
        Ok((text, channel_ms))
    }
    /// Return a confirmed exit code separately from transport and timeout errors.
    pub async fn exec_status(&self, cmd: &str, seconds: u64) -> Result<(u32, String, u64)> {
        timeout(Duration::from_secs(seconds), async {
            let start = std::time::Instant::now();
            let mut ch = self.link().channel_open_session().await?;
            let channel_ms = start.elapsed().as_millis() as u64;
            ch.exec(true, cmd.as_bytes()).await?;
            ch.eof().await?;
            let mut bytes = Vec::new();
            let mut code = None;
            while let Some(m) = ch.wait().await {
                match m {
                    ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => {
                        ensure!(
                            bytes.len() + data.len() <= 1024 * 1024,
                            "Output exceeds 1 MiB"
                        );
                        bytes.extend_from_slice(&data)
                    }
                    ChannelMsg::ExitStatus { exit_status } => code = Some(exit_status),
                    ChannelMsg::Failure => bail!("Exec rejected"),
                    _ => (),
                }
            }
            let text = String::from_utf8_lossy(&bytes).into_owned();
            Ok((code.context("Missing SSH exit status")?, text, channel_ms))
        })
        .await?
    }
}
async fn forward(link: Arc<Link>, mut s: TcpStream, dynamic: bool, addr: String) -> Result<()> {
    let (host, port) = if dynamic {
        ensure!(s.read_u8().await? == 5, "SOCKS5 expected");
        let mut auth = vec![0; s.read_u8().await? as usize];
        s.read_exact(&mut auth).await?;
        ensure!(auth.contains(&0), "No supported auth");
        s.write_all(&[5, 0]).await?;
        let mut header = [0; 4];
        s.read_exact(&mut header).await?;
        ensure!(header[..3] == [5, 1, 0], "Only CONNECT supported");
        let host = match header[3] {
            1 => std::net::Ipv4Addr::from(s.read_u32().await?).to_string(),
            4 => std::net::Ipv6Addr::from(s.read_u128().await?).to_string(),
            3 => {
                let mut b = vec![0; s.read_u8().await? as usize];
                s.read_exact(&mut b).await?;
                String::from_utf8(b)?
            }
            _ => bail!("Address type"),
        };
        (host, s.read_u16().await?)
    } else {
        let (h, p) = addr.rsplit_once(':').context("Destination")?;
        (h.into(), p.parse::<u16>()?)
    };
    let ch = link
        .channel_open_direct_tcpip(host, port as u32, "127.0.0.1", 0)
        .await?;
    if dynamic {
        s.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
    }
    copy_bidirectional(&mut s, &mut ch.into_stream()).await?;
    Ok(())
}
