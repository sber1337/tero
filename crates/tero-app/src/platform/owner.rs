use super::*;
use tero_protocol::digest;
use tero_storage::VaultOwner;

pub(super) fn endpoint(url: &str) -> Result<String> {
    let c = Connection {
        url: url.trim().to_owned(),
        ..Default::default()
    };
    ensure!(c.url.len() <= 2048, "Vault URL");
    let base = c.endpoint("setup")?;
    let parsed = reqwest::Url::parse(&base)?;
    ensure!(
        parsed.path() == "/api/v1/setup" && parsed.host_str().is_some(),
        "Vault URL"
    );
    Ok(parsed.origin().ascii_serialization())
}

async fn create_owner(url: &str, setup: &str, owner_hash: &str) -> Result<()> {
    let c = Connection {
        url: url.into(),
        ..Default::default()
    };
    let status = c.request("setup", None).await?;
    ensure!(status["required"] == true, "Vault HTTP 409");
    let reply = c
        .request("setup", Some(json!({"key":setup,"owner_hash":owner_hash})))
        .await?;
    ensure!(reply["created"] == true, "Setup failed");
    Ok(())
}

impl State {
    pub(crate) fn owner_settings(&self, ui: &App) -> Result<()> {
        let d = ui.global::<Draft>();
        if d.get_owner_url().is_empty()
            && let Some(db) = &self.db
            && let Some(owner) = db.vault_owner(None)?
        {
            d.set_owner_url(owner.url.into());
            d.set_owner_ready(owner.ready);
            d.set_owner_pending(!owner.ready);
        }
        Ok(())
    }

    pub(crate) fn owner_action(&mut self, ui: &App, op: &str) -> Result<()> {
        ensure!(
            ui.get_page() == "vault-setup" && ui.get_prefs_active(),
            "Settings"
        );
        let d = ui.global::<Draft>();
        if self.hub.owner_task.is_some() || (op == "owner-create" && self.hub.setup.task.is_some())
        {
            return Ok(());
        }
        d.set_owner_notice("".into());
        if op == "owner-changed" {
            d.set_owner_code("".into());
            let owner = if let (Ok(url), Some(db)) = (endpoint(&d.get_owner_url()), &self.db) {
                db.vault_owner(Some(&digest(&url)))?
            } else {
                None
            };
            d.set_owner_ready(owner.as_ref().is_some_and(|o| o.ready));
            d.set_owner_pending(owner.is_some_and(|o| !o.ready));
            return Ok(());
        }
        let Ok(url) = endpoint(&d.get_owner_url()) else {
            d.set_owner_notice(
                self.tr(
                    "Укажите адрес HTTPS. Для локального сервера подойдёт HTTP.",
                    "Enter an HTTPS URL. Local servers can use HTTP.",
                )
                .into(),
            );
            return Ok(());
        };
        let id = digest(&url);
        let db = self.db.as_ref().context(self.tr(
            "В деморежиме ключ не сохраняется",
            "Cannot save keys in demo mode",
        ))?;
        let owner = db.vault_owner(Some(&id))?;
        if op == "owner-open" {
            desktop::open_vault(&url)?;
        } else if op == "owner-copy" {
            let item = owner.filter(|o| o.url == url).context("Owner key")?;
            arboard::Clipboard::new()?.set_text(item.key)?;
            self.notify(ui, self.tr("Ключ владельца скопирован", "Owner key copied"));
        } else if op == "owner-create" {
            let setup = zeroize::Zeroizing::new(d.get_owner_code().trim().to_owned());
            if !(32..=4096).contains(&setup.len()) {
                d.set_owner_notice(
                    self.tr("Проверьте ключ установки.", "Check the setup key.")
                        .into(),
                );
                return Ok(());
            }
            // Save before sending. A lost response must not strand the owner.
            let item = owner.unwrap_or_else(|| VaultOwner {
                url: url.clone(),
                key: tero_vault::random(),
                ready: false,
            });
            ensure!(item.url == url && !item.ready, "Already configured");
            db.save_vault_owner(&id, &item)?;
            let hash = digest(&item.key);
            d.set_owner_url(url.as_str().into());
            d.set_owner_code("".into());
            d.set_owner_busy(true);
            let tx = self.tx.clone();
            self.hub.owner_task = Some(tokio::spawn(async move {
                let result = create_owner(&url, &setup, &hash).await;
                emit(&tx, Update::Owner(url, result)).await;
            }));
        }
        Ok(())
    }

    pub(super) fn owner_done(&mut self, ui: &App, url: &str, result: Result<()>) -> Result<()> {
        self.hub.owner_task = None;
        let d = ui.global::<Draft>();
        d.set_owner_busy(false);
        let id = digest(url);
        let db = self.db.as_ref().context("Storage")?;
        let mut owner = db.vault_owner(Some(&id))?.context("Owner key")?;
        if result.is_ok() {
            owner.ready = true;
            db.save_vault_owner(&id, &owner)?;
        }
        if d.get_owner_url() != url {
            return Ok(());
        }
        d.set_owner_ready(owner.ready);
        d.set_owner_pending(
            !owner.ready
                && !result
                    .as_ref()
                    .is_err_and(|e| e.to_string() == "Vault HTTP 401"),
        );
        if let Err(e) = result {
            d.set_owner_notice(
                match e.to_string().as_str() {
                    "Vault HTTP 401" => self.tr(
                        "Сервер отклонил ключ установки.",
                        "The server rejected the setup key.",
                    ),
                    "Vault HTTP 409" => self.tr(
                        "Владелец уже создан. Войдите с его ключом.",
                        "An owner already exists. Sign in with the owner key.",
                    ),
                    _ => self.tr(
                        "Не удалось подтвердить настройку. Проверьте адрес и подключение.",
                        "Could not confirm setup. Check the URL and connection.",
                    ),
                }
                .into(),
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn owner_url_is_bound_to_a_single_origin() {
        assert_eq!(
            endpoint("https://Vault.example.com:443/").unwrap(),
            "https://vault.example.com"
        );
        for bad in [
            "http://example.org",
            "https://name@example.org",
            "https://example.org/subpath",
            "https://example.org/?token=test",
            "file:///tmp",
        ] {
            assert!(endpoint(bad).is_err());
        }
    }

    #[tokio::test]
    async fn owner_setup_persists_before_sending_and_keeps_keys_local() -> Result<()> {
        i_slint_backend_testing::init_no_event_loop();
        let ui = App::new()?;
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("setup.db");
        let (tx, mut rx) = mpsc::channel(16);
        let mut state = State::new(Some(Store::open(&file)?), Catalog::default(), tx);
        state.act(&ui, "vault-setup", "")?;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let origin = format!("http://{}", listener.local_addr()?);
        let d = ui.global::<Draft>();
        d.set_owner_url(origin.clone().into());
        state.act(&ui, "owner-changed", "")?;
        let bootstrap = tero_vault::random();
        d.set_owner_code(bootstrap.clone().into());
        state.act(&ui, "owner-create", "")?;
        assert!(d.get_owner_busy() && d.get_owner_code().is_empty());
        let stored = Store::open(&file)?.vault_owner(None)?.unwrap();
        assert!(!stored.ready && stored.url == origin && stored.key != bootstrap);
        tokio::time::timeout(Duration::from_secs(8),async{
            for verb in ["GET","POST"] {
                let (mut client,_)=listener.accept().await?;
                let mut buf=Vec::new();
                while !buf.ends_with(b"\r\n\r\n") {ensure!(buf.len()<8192,"header too large");buf.push(client.read_u8().await?);}
                let headers=std::str::from_utf8(&buf)?;
                assert!(headers.starts_with(&format!("{verb} /api/v1/setup ")));
                assert!(!headers.contains(&bootstrap)&&!headers.contains(&stored.key));
                let reply = if verb=="GET" {
                    r#"{"required":true}"#
                }else {
                    let len=headers.lines().filter_map(|s|s.split_once(':')).find(|(k,_)|k.eq_ignore_ascii_case("content-length")).context("Missing length")?.1.trim().parse::<usize>()?;
                    ensure!(len<4096,"Body too large");
                    let mut body=vec![0;len];
                    client.read_exact(&mut body).await?;
                    let record:Value=serde_json::from_slice(&body)?;
                    assert!(record==json!({"key":bootstrap,"owner_hash":digest(&stored.key)}));
                    r#"{"created":true}"#
                };
                client.write_all(format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{reply}",reply.len()).as_bytes()).await?;
            }
            state.handle(&ui,rx.recv().await.context("Owner event")?)?;
            Ok::<_,anyhow::Error>(())
        }).await??;
        assert!(d.get_owner_ready() && !d.get_owner_busy());
        let reopened = Store::open(&file)?
            .vault_owner(Some(&digest(&origin)))?
            .unwrap();
        assert!(reopened.ready && reopened.key == stored.key);
        let raw = std::fs::read(&file)?;
        for value in [bootstrap, stored.key] {
            assert!(!raw.windows(value.len()).any(|s| s == value.as_bytes()));
        }
        d.set_owner_url("https://other.example.org".into());
        state.act(&ui, "owner-changed", "")?;
        assert!(!d.get_owner_ready() && !d.get_owner_pending());
        assert!(state.act(&ui, "owner-copy", "").is_err());
        Ok(())
    }
}
