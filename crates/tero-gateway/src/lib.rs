use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use tero_ssh::Session;
#[derive(Clone, Serialize, Deserialize)]
pub struct Server {
    pub addr: String,
    pub user: String,
    pub port: u16,
    pub fingerprint: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub private_key: String,
}
impl Server {
    pub fn validate(&self) -> Result<tero_core::Host> {
        ensure!(
            self.fingerprint.starts_with("SHA256:") && self.fingerprint.len() == 50,
            "Pinned fingerprint required"
        );
        ensure!(
            !self.password.is_empty() || !self.private_key.is_empty(),
            "SSH credentials required"
        );
        let h = tero_core::Host {
            addr: self.addr.clone(),
            name: self.addr.clone(),
            port: self.port,
            user: self.user.clone(),
            secret: self.password.clone(),
            ..Default::default()
        };
        h.validate()?;
        Ok(h)
    }
    pub async fn connect(&self) -> Result<Session> {
        let h = self.validate()?;
        let pins = [(h.endpoint(), self.fingerprint.clone())].into();
        Session::gateway(h, &pins, &self.private_key).await
    }
}
