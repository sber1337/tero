use super::*;
use std::sync::Weak;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::{Semaphore, watch},
};

const MIT: &[u8] = b"MIT-MAGIC-COOKIE-1";
const MAX_DISPLAYS: usize = 8;
const MAX_CONNECTIONS: usize = 32;
const HANDSHAKE: Duration = Duration::from_secs(5);

struct Display {
    port: u16,
    token: [u8; 16],
    cookie: [u8; 16],
    lifetime: watch::Sender<()>,
}
pub struct X11Permit(Arc<Display>);
#[derive(Clone)]
pub(super) struct Displays {
    entries: Arc<Mutex<Vec<Weak<Display>>>>,
    limit: Arc<Semaphore>,
}
impl Default for Displays {
    fn default() -> Self {
        Self {
            entries: Default::default(),
            limit: Arc::new(Semaphore::new(MAX_CONNECTIONS)),
        }
    }
}
impl Displays {
    fn register(&self, port: u16, cookie: [u8; 16]) -> Result<X11Permit> {
        let mut entries = self.entries.lock().unwrap();
        entries.retain(|d| d.strong_count() != 0);
        ensure!(entries.len() < MAX_DISPLAYS, "X11 limit");
        let d = Arc::new(Display {
            port,
            cookie,
            token: rand::random(),
            lifetime: watch::channel(()).0,
        });
        entries.push(Arc::downgrade(&d));
        Ok(X11Permit(d))
    }
    pub(super) async fn accept(&self, ch: Shell, reply: client::ChannelOpenHandle) {
        let allowed = self
            .entries
            .lock()
            .unwrap()
            .iter()
            .any(|entry| entry.strong_count() != 0);
        if allowed && let Ok(slot) = self.limit.clone().try_acquire_owned() {
            let displays = self.clone();
            tokio::spawn(async move {
                let _guard = slot;
                reply.accept().await;
                let _ = displays.relay(ch.into_stream()).await;
            });
        } else {
            reply
                .reject(russh::ChannelOpenFailure::AdministrativelyProhibited)
                .await;
        }
    }
    async fn relay(&self, mut source: impl AsyncRead + AsyncWrite + Unpin) -> Result<()> {
        // Only a live, explicitly opened X11 shell can authorise a local socket.
        let mut packet = [0u8; 48];
        timeout(HANDSHAKE, source.read_exact(&mut packet)).await??;
        let (port, mut done) = {
            let entries = self.entries.lock().unwrap();
            let d = entries
                .iter()
                .filter_map(Weak::upgrade)
                .find(|d| d.token == packet[32..])
                .context("X11")?;
            rewrite(&mut packet, &d.token, &d.cookie)?;
            (d.port, d.lifetime.subscribe())
        };
        tokio::select! {
            biased;
            _=done.changed()=>(),
            result=async{
                let mut local=timeout(HANDSHAKE,TcpStream::connect(("127.0.0.1",port))).await??;
                local.set_nodelay(true)?;
                local.write_all(&packet).await?;
                copy_bidirectional(&mut local,&mut source).await?;
                Ok::<_,anyhow::Error>(())
            }=>result?,
        };
        Ok(())
    }
}
fn rewrite(packet: &mut [u8; 48], token: &[u8; 16], local: &[u8; 16]) -> Result<()> {
    let n = match packet[0] {
        b'l' => u16::from_le_bytes,
        b'B' => u16::from_be_bytes,
        _ => bail!("X11 byte order"),
    };
    ensure!(
        n([packet[2], packet[3]]) == 11
            && n([packet[6], packet[7]]) == MIT.len() as u16
            && n([packet[8], packet[9]]) == 16
            && &packet[12..30] == MIT
            && &packet[32..] == token,
        "X11 authentication"
    );
    packet[32..].copy_from_slice(local);
    Ok(())
}
fn xauth(mut b: &[u8], display: u16) -> Result<[u8; 16]> {
    fn bytes<'a>(s: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
        let (v, rest) = s.split_at_checked(n).context("Xauthority")?;
        *s = rest;
        Ok(v)
    }
    fn field<'a>(s: &mut &'a [u8]) -> Result<&'a [u8]> {
        let size = u16::from_be_bytes(bytes(s, 2)?.try_into()?) as usize;
        bytes(s, size)
    }
    while !b.is_empty() {
        let family = u16::from_be_bytes(bytes(&mut b, 2)?.try_into()?);
        let address = field(&mut b)?;
        let number = field(&mut b)?;
        let protocol = field(&mut b)?;
        let cookie = field(&mut b)?;
        if (matches!(family, 256 | 65535) || (family == 0 && address == [127, 0, 0, 1]))
            && number == display.to_string().as_bytes()
            && protocol == MIT
            && cookie.len() == 16
        {
            return Ok(cookie.try_into()?);
        }
    }
    bail!("Xauthority")
}
impl Session {
    pub async fn x11_shell(
        &self,
        display: u16,
        path: &std::path::Path,
    ) -> Result<(Shell, X11Permit)> {
        ensure!(display <= 99, "DISPLAY");
        let port = 6000 + display;
        let mut data = vec![];
        tokio::fs::File::open(path)
            .await?
            .take(65537)
            .read_to_end(&mut data)
            .await?;
        ensure!(data.len() <= 65536, "Xauthority");
        let cookie = xauth(&data, display)?;
        let mut probe = TcpStream::connect(("127.0.0.1", port)).await?;
        let mut packet = [0u8; 48];
        packet[..10].copy_from_slice(&[b'l', 0, 11, 0, 0, 0, 18, 0, 16, 0]);
        packet[12..30].copy_from_slice(MIT);
        packet[32..].copy_from_slice(&cookie);
        probe.write_all(&packet).await?;
        ensure!(probe.read_u8().await? == 1, "Xauthority");
        drop(probe);
        let permit = self.displays.register(port, cookie)?;
        let token = permit
            .0
            .token
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let mut ch = self.link().channel_open_session().await?;
        ch.request_pty(true, "xterm-256color", 100, 30, 0, 0, &[])
            .await?;
        wait_for_request(&mut ch, "PTY").await?;
        ch.request_x11(true, false, "MIT-MAGIC-COOKIE-1", token, 0)
            .await?;
        wait_for_request(&mut ch, "X11").await?;
        ch.request_shell(true).await?;
        wait_for_request(&mut ch, "Shell").await?;
        Ok((ch, permit))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn cookies_are_session_bound() -> Result<()> {
        let server = TcpListener::bind("127.0.0.1:0").await?;
        let displays = Displays::default();
        let lease = displays.register(server.local_addr()?.port(), [42; 16])?;
        let mut packet = [0u8; 48];
        packet[..10].copy_from_slice(&[b'B', 0, 0, 11, 0, 0, 0, 18, 0, 16]);
        packet[12..30].copy_from_slice(MIT);
        let (mut client, remote) = tokio::io::duplex(128);
        client.write_all(&packet).await?;
        assert!(displays.relay(remote).await.is_err());
        packet[32..].copy_from_slice(&lease.0.token);
        let (mut client, remote) = tokio::io::duplex(128);
        client.write_all(&packet).await?;
        let task = tokio::spawn(async move { displays.relay(remote).await });
        let (mut peer, _) = timeout(HANDSHAKE, server.accept()).await??;
        let mut buf = [0; 48];
        peer.read_exact(&mut buf).await?;
        assert_eq!(&buf[32..], &[42; 16]);
        peer.write_all(b"ok").await?;
        assert_eq!(client.read_u16().await?, u16::from_be_bytes(*b"ok"));
        drop(lease);
        timeout(HANDSHAKE, task).await???;
        Ok(())
    }
    #[test]
    fn local_cookie_for_matching_display_only() {
        let mut data = vec![1, 0, 0, 0, 0, 1, b'2', 0, 18];
        data.extend(MIT);
        data.extend([0, 16]);
        data.extend([9; 16]);
        assert_eq!(xauth(&data, 2).unwrap(), [9; 16]);
        assert!(xauth(&data, 0).is_err());
        assert!(xauth(&data[..data.len() - 1], 2).is_err());
    }
}
