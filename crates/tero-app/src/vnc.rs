//! RFB is transported exclusively over the verified SSH session.
use super::*;
use des::cipher::{BlockCipherEncrypt, KeyInit};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::{Mutex, oneshot};
use tokio::time::{sleep, timeout};
use zeroize::Zeroizing;

const MAX_PIXELS: usize = 4096 * 2160;
const MAX_STRING: usize = 1 << 20;
pub struct Frame {
    pub width: u16,
    pub height: u16,
    pub pixels: Vec<u8>,
}
impl Frame {
    fn new(width: u16, height: u16) -> Result<Self> {
        let n = width as usize * height as usize;
        ensure!(
            (1..=MAX_PIXELS).contains(&n) && width <= 8192 && height <= 8192,
            "VNC size"
        );
        let mut pixels = vec![0; n * 4];
        for p in pixels.as_chunks_mut::<4>().0 {
            p[3] = 255
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }
    fn request(&self, incremental: bool) -> [u8; 10] {
        let [a, b] = self.width.to_be_bytes();
        let [c, d] = self.height.to_be_bytes();
        [3, incremental as u8, 0, 0, 0, 0, a, b, c, d]
    }
    async fn update(&mut self, r: &mut (impl AsyncRead + Unpin)) -> Result<bool> {
        r.read_u8().await?;
        let n = r.read_u16().await?;
        ensure!(n <= 4096, "VNC rectangles");
        let mut budget = MAX_PIXELS * 2;
        for i in 0..n {
            let x = r.read_u16().await? as usize;
            let y = r.read_u16().await? as usize;
            let w = r.read_u16().await?;
            let h = r.read_u16().await?;
            let encoding = r.read_i32().await?;
            if encoding == -223 {
                ensure!(i + 1 == n, "VNC desktop size");
                *self = Self::new(w, h)?;
                return Ok(false);
            }
            ensure!(
                encoding == 0
                    && w > 0
                    && h > 0
                    && x + w as usize <= self.width as usize
                    && y + h as usize <= self.height as usize,
                "VNC rectangle"
            );
            budget = budget
                .checked_sub(w as usize * h as usize)
                .context("VNC update")?;
            for row in y..y + h as usize {
                let start = (row * self.width as usize + x) * 4;
                let dst = &mut self.pixels[start..start + 4 * w as usize];
                r.read_exact(dst).await?;
                for px in dst.as_chunks_mut::<4>().0 {
                    px[3] = 255;
                }
            }
        }
        Ok(true)
    }
}
async fn skip_string(r: &mut (impl AsyncRead + Unpin)) -> Result<()> {
    let n = r.read_u32().await? as usize;
    ensure!(n <= MAX_STRING, "VNC length");
    let mut buffer = [0; 4096];
    let mut left = n;
    while left > 0 {
        let len = left.min(buffer.len());
        r.read_exact(&mut buffer[..len]).await?;
        left -= len;
    }
    Ok(())
}
async fn start(s: &mut (impl AsyncRead + AsyncWrite + Unpin), pass: &str) -> Result<Frame> {
    let mut version = [0u8; 12];
    s.read_exact(&mut version).await?;
    let level = match &version {
        b"RFB 003.008\n" => 8,
        b"RFB 003.007\n" => 7,
        b"RFB 003.003\n" => 3,
        _ => bail!("RFB version"),
    };
    s.write_all(&version).await?;
    let required = if pass.is_empty() { 1 } else { 2 };
    if level == 3 {
        ensure!(s.read_u32().await? == required, "VNC auth")
    } else {
        let mut methods = vec![0; s.read_u8().await? as usize];
        s.read_exact(&mut methods).await?;
        ensure!(methods.contains(&(required as u8)), "VNC auth");
        s.write_u8(required as u8).await?;
    }
    if required == 2 {
        ensure!(pass.len() <= 8, "VNC password");
        let mut key = Zeroizing::new([0u8; 8]);
        for (d, b) in key.iter_mut().zip(pass.bytes()) {
            *d = b.reverse_bits();
        }
        let des = des::Des::new_from_slice(key.as_ref()).map_err(|_| anyhow::anyhow!("VNC key"))?;
        let mut bytes = [0; 16];
        s.read_exact(&mut bytes).await?;
        for block in bytes.as_chunks_mut::<8>().0 {
            let mut item = des::cipher::Block::<des::Des>::default();
            item.copy_from_slice(block);
            des.encrypt_block(&mut item);
            block.copy_from_slice(&item);
        }
        s.write_all(&bytes).await?;
    }
    if required == 2 || level == 8 {
        ensure!(s.read_u32().await? == 0, "VNC auth");
    }
    s.write_u8(1).await?;
    let frame = Frame::new(s.read_u16().await?, s.read_u16().await?)?;
    s.read_exact(&mut [0; 16]).await?;
    skip_string(s).await?;
    // Little-endian, true colour, R G B padding. Raw + DesktopSize.
    s.write_all(&[
        0, 0, 0, 0, 32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 0, 8, 16, 0, 0, 0,
    ])
    .await?;
    s.write_all(&[2, 0, 0, 2, 0, 0, 0, 0, 255, 255, 255, 33])
        .await?;
    s.write_all(&frame.request(false)).await?;
    Ok(frame)
}
pub(super) async fn run(
    mut wire: impl AsyncRead + AsyncWrite + Unpin,
    pass: Zeroizing<String>,
    id: &str,
    tx: &Sender<Event>,
    mut rx: mpsc::Receiver<Vec<u8>>,
) -> Result<()> {
    let mut frame = timeout(Duration::from_secs(12), start(&mut wire, &pass)).await??;
    drop(pass);
    let (mut r, w) = tokio::io::split(wire);
    let w = Mutex::new(w);
    let send = async {
        while let Some(packet) = rx.recv().await {
            w.lock().await.write_all(&packet).await?;
        }
        Ok::<(), anyhow::Error>(())
    };
    let receive = async {
        loop {
            match r.read_u8().await? {
                0 => {
                    let incremental =
                        timeout(Duration::from_secs(45), frame.update(&mut r)).await??;
                    let packet = frame.request(incremental);
                    let (ack, done) = oneshot::channel();
                    let copy = Frame {
                        width: frame.width,
                        height: frame.height,
                        pixels: frame.pixels.clone(),
                    };
                    if tx
                        .send(Event::Picture(id.to_owned(), copy, ack))
                        .await
                        .is_err()
                    {
                        return Ok(());
                    }
                    done.await?;
                    sleep(Duration::from_millis(24)).await;
                    w.lock().await.write_all(&packet).await?;
                }
                2 => (),
                3 => {
                    r.read_exact(&mut [0; 3]).await?;
                    skip_string(&mut r).await?;
                }
                _ => bail!("VNC message"),
            }
        }
    };
    tokio::select! { result=receive=>result,result=send=>result }
}
pub(super) fn pointer(mask: u8, x: u16, y: u16) -> Vec<u8> {
    let [a, b] = x.to_be_bytes();
    let [c, d] = y.to_be_bytes();
    let mut packet = vec![5, mask, a, b, c, d];
    if mask & 24 != 0 {
        packet.extend_from_slice(&[5, mask & 7, a, b, c, d]);
    }
    packet
}
pub(super) fn key(text: &str, m: i32) -> Vec<u8> {
    fn event(out: &mut Vec<u8>, sym: u32, down: bool) {
        out.extend_from_slice(&[4, down as u8, 0, 0]);
        out.extend_from_slice(&sym.to_be_bytes());
    }
    let mut packet = vec![];
    let mods = [(1, 0xffe3), (2, 0xffe9), (4, 0xffe1)];
    for c in text.chars().take(32) {
        let sym = match c {
            '\x08' => 0xff08,
            '\t' => 0xff09,
            '\n' | '\r' => 0xff0d,
            '\x1b' => 0xff1b,
            '\x7f' => 0xffff,
            '\u{f700}'..='\u{f703}' => [0xff52, 0xff54, 0xff51, 0xff53][c as usize - 0xf700],
            '\u{f704}'..='\u{f70f}' => 0xffbe + (c as u32 - 0xf704),
            '\u{f729}' => 0xff50,
            '\u{f72b}' => 0xff57,
            '\u{f72c}' => 0xff55,
            '\u{f72d}' => 0xff56,
            '\u{f700}'..='\u{f8ff}' => continue,
            _ if c.is_control() => continue,
            _ if c as u32 > 255 => 0x01000000 | c as u32,
            _ => c as u32,
        };
        for &(flag, key) in &mods {
            if m & flag != 0 {
                event(&mut packet, key, true)
            }
        }
        event(&mut packet, sym, true);
        event(&mut packet, sym, false);
        for &(flag, key) in mods.iter().rev() {
            if m & flag != 0 {
                event(&mut packet, key, false)
            }
        }
    }
    packet
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_canvas_and_input() {
        assert!(Frame::new(0, 480).is_err());
        assert!(Frame::new(65535, 65535).is_err());
        assert_eq!(
            pointer(8, 11, 300),
            [5, 8, 0, 11, 1, 44, 5, 0, 0, 11, 1, 44]
        );
        assert_eq!(
            key("a", 0),
            [4, 1, 0, 0, 0, 0, 0, 97, 4, 0, 0, 0, 0, 0, 0, 97]
        );
        assert!(key("\u{11}", 1).is_empty());
        assert_eq!(key("я", 0)[4..8], [1, 0, 4, 79]);
    }
    #[tokio::test]
    async fn resize_and_invalid_rectangles() -> Result<()> {
        let mut frame = Frame::new(100, 50)?;
        let mut size = &[0, 0, 1, 0, 0, 0, 0, 0, 64, 0, 48, 255, 255, 255, 33][..];
        assert!(!frame.update(&mut size).await?);
        assert_eq!((frame.width, frame.height), (64, 48));
        let mut overflow = &[0, 0, 1, 0, 63, 0, 47, 0, 2, 0, 2, 0, 0, 0, 0][..];
        assert!(frame.update(&mut overflow).await.is_err());
        Ok(())
    }
    #[tokio::test]
    async fn classic_auth_for_supported_versions() -> Result<()> {
        // Independent test vector for a 16-byte challenge and a short, padded key.
        let response = [
            182, 205, 254, 172, 16, 166, 164, 86, 181, 213, 58, 22, 68, 167, 164, 117,
        ];
        for version in [b"RFB 003.003\n", b"RFB 003.007\n", b"RFB 003.008\n"] {
            let (mut server, mut client) = tokio::io::duplex(128);
            server.write_all(version).await?;
            if version == b"RFB 003.003\n" {
                server.write_u32(2).await?;
            } else {
                server.write_all(&[2, 1, 2]).await?;
            }
            server
                .write_all(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15])
                .await?;
            server.write_u32(0).await?;
            server.write_u16(8).await?;
            server.write_u16(6).await?;
            server.write_all(&[0; 20]).await?;
            server.shutdown().await?;
            let frame = start(&mut client, "fixture").await?;
            assert_eq!((frame.width, frame.height), (8, 6));
            drop(client);
            let mut hello = [0; 12];
            server.read_exact(&mut hello).await?;
            assert_eq!(&hello, version);
            if version != b"RFB 003.003\n" {
                assert_eq!(server.read_u8().await?, 2);
            }
            let mut answer = [0; 16];
            server.read_exact(&mut answer).await?;
            assert_eq!(answer, response);
            assert_eq!(server.read_u8().await?, 1);
        }
        Ok(())
    }

    #[tokio::test]
    async fn refuses_auth_downgrade_and_unknown_protocol() {
        for data in [b"RFB 003.008\n\x01\x01".as_slice(), b"RFB 009.000\n"] {
            let (mut a, mut b) = tokio::io::duplex(128);
            a.write_all(data).await.unwrap();
            a.shutdown().await.unwrap();
            assert!(start(&mut b, "test").await.is_err());
        }
    }
}
