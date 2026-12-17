use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
pub const API: &str = "/api/v1";
pub fn encode(v: impl AsRef<[u8]>) -> String {
    B64.encode(v)
}
pub fn decode(v: &str) -> anyhow::Result<Vec<u8>> {
    Ok(B64.decode(v)?)
}
pub fn digest(v: impl AsRef<[u8]>) -> String {
    encode(Sha256::digest(v))
}
pub fn id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Record {
    pub id: String,
    pub revision: i64,
    pub data: String,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Frame {
    Input {
        data: String,
    },
    Output {
        data: String,
    },
    Size {
        cols: u32,
        rows: u32,
    },
    Invite {
        member: String,
        mode: String,
        seconds: u32,
    },
    Kick {
        member: String,
    },
    Request,
    Leave,
    Members {
        owner: String,
        control: String,
        online: Vec<String>,
    },
    Notice {
        text: String,
    },
    Room {
        id: String,
    },
    Changed,
}
