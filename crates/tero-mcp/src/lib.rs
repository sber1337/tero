mod bridge;
mod http;
mod tools;
use anyhow::{Context, Result, ensure};
pub use bridge::stdio;
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305,
    aead::{Aead, OsRng, rand_core::RngCore},
};
pub use http::{LocalServer, key_id, new_key};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions},
    sync::{mpsc, oneshot},
};
pub use tools::{DOCS, document, known};
fn pipe(key: &str) -> String {
    format!(r"\\.\pipe\tero-{:x}", Sha256::digest(key))
}
fn cipher(key: &str) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new(&Sha256::digest(format!("tero/1/{key}")))
}
pub struct Request {
    pub key: String,
    pub tool: String,
    pub args: Value,
    pub(crate) stop: Option<tokio_util::sync::CancellationToken>,
    answer: oneshot::Sender<Value>,
}
impl Request {
    pub fn send(self, value: Value) {
        let _ = self.answer.send(value);
    }
    pub fn reject(self) {
        self.send(json!({"error":"Denied"}))
    }
    pub fn canceled(&self) -> bool {
        self.answer.is_closed() || self.stop.as_ref().is_some_and(|s| s.is_cancelled())
    }
    pub fn http(&self) -> bool {
        self.stop.is_some()
    }
    pub async fn disconnected(&mut self) {
        if let Some(stop) = &self.stop {
            tokio::select! { _=self.answer.closed()=>{}, _=stop.cancelled()=>{} }
        } else {
            self.answer.closed().await
        }
    }
}
pub async fn listen(key: String, tx: mpsc::Sender<Request>) -> Result<()> {
    let path = pipe(&key);
    let open = |first| {
        ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .create(&path)
    };
    let mut server = open(true)?;
    let mut set = tokio::task::JoinSet::new();
    loop {
        if set.len() >= 8 {
            set.join_next().await;
        }
        server.connect().await?;
        let active = std::mem::replace(&mut server, open(false)?);
        let tx = tx.clone();
        let k = key.clone();
        set.spawn(async move {
            let _ = tokio::time::timeout(Duration::from_secs(130), respond(active, k, tx)).await;
        });
    }
}
async fn respond(
    mut stream: NamedPipeServer,
    key: String,
    tx: mpsc::Sender<Request>,
) -> Result<()> {
    let c = cipher(&key);
    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut nonce);
    stream.write_all(&nonce).await?;
    let len = stream.read_u32().await? as usize;
    ensure!(len <= 65536, "Too large");
    let mut buf = vec![0; len];
    stream.read_exact(&mut buf).await?;
    let clear = c
        .decrypt((&nonce).into(), &buf[..])
        .ok()
        .context("Unauthorized")?;
    let (tool, args): (String, Value) = serde_json::from_slice(&clear)?;
    let (answer, rx) = oneshot::channel();
    tx.send(Request {
        key,
        stop: None,
        tool,
        args,
        answer,
    })
    .await
    .ok()
    .context("Tero closed")?;
    let value = tokio::select! { result=rx=>result?, _=stream.read_u8()=>return Ok(()) };
    let response = serde_json::to_vec(&value)?;
    nonce[0] ^= 1;
    let buf = c
        .encrypt((&nonce).into(), &response[..])
        .ok()
        .context("Encryption")?;
    stream.write_u32(buf.len() as u32).await?;
    stream.write_all(&buf).await?;
    let _ = stream.read_u8().await;
    Ok(())
}
pub async fn invoke(key: &str, name: &str, args: Value) -> Result<Value> {
    let mut stream = ClientOptions::new().open(pipe(key))?;
    let c = cipher(key);
    let mut nonce = [0; 24];
    stream.read_exact(&mut nonce).await?;
    let clear = serde_json::to_vec(&(name, args))?;
    let b = c
        .encrypt((&nonce).into(), &clear[..])
        .ok()
        .context("Encryption")?;
    ensure!(b.len() <= 65536, "Request too large");
    stream.write_u32(b.len() as u32).await?;
    stream.write_all(&b).await?;
    let n = stream.read_u32().await? as usize;
    ensure!(n <= 2_097_152, "Response too large");
    let mut b = vec![0; n];
    stream.read_exact(&mut b).await?;
    stream.write_u8(1).await?;
    nonce[0] ^= 1;
    let decoded = c
        .decrypt((&nonce).into(), &b[..])
        .ok()
        .context("Invalid response")?;
    Ok(serde_json::from_slice(&decoded)?)
}
