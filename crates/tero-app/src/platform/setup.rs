use super::*;
use std::net::Ipv4Addr;
use tero_protocol::digest;
use tero_storage::VaultOwner;
use zeroize::Zeroizing;
mod install;
#[cfg(test)]
mod tests;

type Message = (&'static str, &'static str);
pub(crate) struct Keys {
    access: Zeroizing<String>,
    recovery: Zeroizing<String>,
}
pub(crate) enum EventResult {
    Progress(Message),
    Installed(String, std::result::Result<(), Message>),
    Issued(std::result::Result<Keys, Message>),
}
#[derive(Default)]
pub(super) struct Wizard {
    pub(super) task: Option<JoinHandle<()>>,
    pub(super) step: &'static str,
    host: String,
    approved: Option<install::Plan>,
    keys: Option<Keys>,
}
impl Wizard {
    fn show(&mut self, p: &Platform, step: &'static str) {
        self.step = step;
        if p.get_page() == "Vault" {
            p.set_sub(step.into());
        }
    }
    pub(super) fn close(&mut self, p: &Platform) {
        p.set_setup_admin("".into());
        p.set_setup_otp("".into());
        if self.task.is_none() {
            *self = Self::default();
            p.set_setup_error("".into());
        }
    }
}

fn address(raw: &str, domain: bool) -> Option<String> {
    let s = raw.trim().trim_end_matches('/');
    let s = s.strip_prefix("https://").unwrap_or(s).to_ascii_lowercase();
    if domain {
        let valid = s.len() <= 253
            && s.contains('.')
            && s.rsplit('.')
                .next()?
                .bytes()
                .any(|b| b.is_ascii_alphabetic())
            && s.split('.').all(|part| {
                (1..=63).contains(&part.len())
                    && !part.starts_with('-')
                    && !part.ends_with('-')
                    && part.bytes().all(|b| b == b'-' || b.is_ascii_alphanumeric())
            });
        return valid.then_some(s);
    }
    let ip = s.parse::<Ipv4Addr>().ok()?;
    let [a, b, _, _] = ip.octets();
    (!ip.is_private()
        && !ip.is_loopback()
        && !ip.is_link_local()
        && !ip.is_documentation()
        && a > 0
        && a < 224
        && !(a == 100 && (64..=127).contains(&b))
        && !(a == 198 && (18..=19).contains(&b)))
    .then_some(s)
}

async fn issue(
    url: String,
    device: String,
    admin: Zeroizing<String>,
    otp: Zeroizing<String>,
    name: String,
) -> Result<Keys> {
    let mut c = Connection {
        url,
        device,
        ..Default::default()
    };
    let login = c
        .request(
            "login",
            Some(json!({"key":admin.as_str(),"code":otp.as_str()})),
        )
        .await?;
    c.token = login["token"]
        .as_str()
        .filter(|v| !v.is_empty())
        .context("Login")?
        .into();
    let recovery = Zeroizing::new(tero_vault::random());
    let access = Zeroizing::new(format!(
        "my.{}",
        digest(format!("my/{}", recovery.as_str()))
    ));
    let auth = Connection {
        token: access.to_string(),
        ..Default::default()
    }
    .auth();
    let result = c
        .request(
            "key",
            Some(json!({"name":name,"auth":auth,"grant":{"role":"Personal"}})),
        )
        .await;
    let _ = c.request("logout", Some(json!({}))).await;
    ensure!(
        result?["id"].as_str().is_some_and(|id| !id.is_empty()),
        "Key"
    );
    Ok(Keys {
        access,
        recovery: Zeroizing::new(format!("recovery.{}", recovery.as_str())),
    })
}

impl State {
    fn setup_message(&self, p: &Platform, (ru, en): Message) {
        p.set_setup_error(self.tr(ru, en).into());
    }
    pub(super) fn restore_setup(&self, p: &Platform) {
        p.set_sub(self.hub.setup.step.into());
        if self.hub.setup.step == "vps" {
            p.set_setup_empty(self.c.hosts.is_empty());
            p.set_choices(model(
                self.c
                    .hosts
                    .iter()
                    .map(|h| {
                        let mut row = self.host_item(h);
                        row.meta = "hub-on-select".into();
                        row.chosen = h.id == self.hub.setup.host;
                        row
                    })
                    .collect(),
            ));
        }
    }
    fn begin_key(&mut self, p: &Platform, raw: &str) -> Result<()> {
        let mut url = raw.trim().to_owned();
        if !url.is_empty() && !url.contains("://") {
            url = format!("https://{url}");
        }
        let stored = match &self.db {
            Some(db) if url.is_empty() => db.vault_owner(None)?,
            Some(db) => match owner::endpoint(&url) {
                Ok(origin) => db
                    .vault_owner(Some(&digest(&origin)))?
                    .filter(|o| o.url == origin),
                Err(_) => None,
            },
            _ => None,
        }
        .filter(|o| o.ready);
        p.set_setup_saved(stored.is_some());
        p.set_setup_url(stored.map(|o| o.url).unwrap_or(url).into());
        p.set_setup_name("My Key".into());
        p.set_setup_admin("".into());
        p.set_setup_otp("".into());
        self.hub.setup.show(p, "issue");
        Ok(())
    }
    pub(super) fn setup_action(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        let p = ui.global::<Platform>();
        let step = self.hub.setup.step;
        if self.hub.setup.task.is_some() || p.get_syncing() {
            return Ok(());
        }
        p.set_setup_error("".into());
        match op {
            "hub-on-back" => {
                let prev = match step {
                    "address" => "vps",
                    "review-vps" => "address",
                    _ => "",
                };
                if prev.is_empty() {
                    self.hub.setup.close(&p);
                    p.set_sub("connect".into());
                } else {
                    self.hub.setup.show(&p, prev);
                    self.restore_setup(&p);
                }
            }
            "hub-on-key" if step.is_empty() => self.begin_key(&p, &p.get_endpoint())?,
            "hub-on-hosts" if matches!(step, "" | "issue") => {
                p.set_setup_admin("".into());
                p.set_setup_otp("".into());
                self.hub.setup.show(&p, "vps");
                self.restore_setup(&p);
            }
            "hub-on-select" if step == "vps" => {
                let h = self.c.host(id)?;
                self.hub.setup.host = id.into();
                p.set_setup_host(self.host_item(h).title);
                p.set_setup_domain(address(&h.addr, true).is_some());
                p.set_setup_address(if self.c.prefs.mask {
                    "".into()
                } else {
                    h.addr.as_str().into()
                });
                self.hub.setup.show(&p, "address");
            }
            "hub-on-mode" if step == "address" => {
                let domain = id == "domain";
                if domain != p.get_setup_domain() {
                    let h = self.c.host(&self.hub.setup.host)?;
                    p.set_setup_domain(domain);
                    p.set_setup_address(if self.c.prefs.mask {
                        "".into()
                    } else {
                        address(&h.addr, domain).unwrap_or_default().into()
                    });
                }
            }
            "hub-on-review" if step == "address" => {
                let domain = p.get_setup_domain();
                let Some(host) = address(&p.get_setup_address(), domain) else {
                    self.setup_message(
                        &p,
                        if domain {
                            (
                                "Укажите домен без пути и порта.",
                                "Enter a domain without a path or port.",
                            )
                        } else {
                            (
                                "Укажите публичный IPv4 сервера.",
                                "Enter the public IPv4 of the server.",
                            )
                        },
                    );
                    return Ok(());
                };
                let route = self.c.route(&self.hub.setup.host)?;
                if route
                    .iter()
                    .any(|h| !self.c.pins.contains_key(&h.endpoint()))
                {
                    self.setup_message(
                        &p,
                        (
                            "Сначала подключитесь к VPS по SSH и подтвердите отпечаток.",
                            "Connect to the VPS over SSH and verify its fingerprint first.",
                        ),
                    );
                    return Ok(());
                }
                let url = format!("https://{host}");
                p.set_setup_url(url.as_str().into());
                self.hub.setup.approved =
                    Some(install::Plan::new(host, domain, &route, &self.c.pins));
                self.hub.setup.show(&p, "review-vps");
            }
            "hub-on-install" if step == "review-vps" && self.hub.owner_task.is_none() => {
                let plan = self.hub.setup.approved.as_ref().context("VPS")?;
                let url = format!("https://{}", plan.host);
                let route = self.c.route(&self.hub.setup.host)?;
                let pins = self.c.pins.clone();
                ensure!(
                    url == p.get_setup_url().as_str() && plan.matches(&route, &pins),
                    self.tr(
                        "Параметры VPS изменились. Выберите его заново.",
                        "VPS settings changed. Select it again."
                    )
                );
                let db = self.db.as_ref().context("Storage")?;
                let item = db
                    .vault_owner(Some(&digest(&url)))?
                    .unwrap_or_else(|| VaultOwner {
                        url: url.clone(),
                        key: tero_vault::random(),
                        ready: false,
                    });
                if item.ready || item.url != url {
                    self.setup_message(
                        &p,
                        (
                            "Для этого адреса уже есть владелец. Создайте My Key.",
                            "An owner already exists for this address. Create My Key.",
                        ),
                    );
                    return Ok(());
                }
                db.save_vault_owner(&digest(&url), &item)?;
                let hash = digest(&item.key);
                let tx = self.tx.clone();
                let plan = plan.clone();
                self.hub.setup.show(&p, "installing");
                p.set_setup_busy(
                    self.tr("Подключаемся по SSH…", "Connecting over SSH…")
                        .into(),
                );
                self.hub.setup.task = Some(tokio::spawn(async move {
                    let result = plan.run(&tx, &hash, &route, &pins).await;
                    emit(&tx, Update::Setup(EventResult::Installed(url, result))).await;
                }));
            }
            "hub-on-issue" if step == "issue" => {
                let Ok(url) = owner::endpoint(&p.get_setup_url()) else {
                    self.setup_message(
                        &p,
                        (
                            "Укажите адрес HTTPS. Для локального сервера подойдёт HTTP.",
                            "Enter an HTTPS URL. Local servers can use HTTP.",
                        ),
                    );
                    return Ok(());
                };
                let name = p.get_setup_name().trim().to_owned();
                let admin = Zeroizing::new(if p.get_setup_saved() {
                    self.db
                        .as_ref()
                        .context("Storage")?
                        .vault_owner(Some(&digest(&url)))?
                        .filter(|item| item.ready && item.url == url)
                        .context("Owner")?
                        .key
                } else {
                    p.get_setup_admin().trim().to_owned()
                });
                if admin.starts_with("my.") || admin.starts_with("recovery.") {
                    self.setup_message(&p, ("Этот ключ для синхронизации. Вернитесь назад и вставьте его в поле «My Key или ключ команды».","This key is for sync. Go back and paste it into My Key or team key."));
                    return Ok(());
                }
                if name.is_empty() || name.len() > 128 || admin.is_empty() {
                    self.setup_message(
                        &p,
                        (
                            "Укажите название и ключ администратора.",
                            "Enter a name and an admin key.",
                        ),
                    );
                    return Ok(());
                }
                let otp = Zeroizing::new(p.get_setup_otp().trim().to_owned());
                let tx = self.tx.clone();
                p.set_setup_url(url.as_str().into());
                p.set_setup_admin("".into());
                p.set_setup_otp("".into());
                p.set_setup_busy(self.tr("Создаём ключ…", "Creating key…").into());
                if self.hub.saved.admin_device.is_empty() {
                    self.hub.saved.admin_device = uid();
                    if let Err(e) = self.persist_hub() {
                        self.hub.saved.admin_device.clear();
                        p.set_setup_busy("".into());
                        return Err(e);
                    }
                }
                let device = format!(
                    "desktop-{}",
                    &digest(format!("{url}/{}", self.hub.saved.admin_device))[..32]
                );
                self.hub.setup.task = Some(tokio::spawn(async move {
                    let result = issue(url, device, admin, otp, name).await.map_err(|e| {
                        match e.to_string().as_str() {
                            "Vault HTTP 428" => ("Введите код 2FA.", "Enter your 2FA code."),
                            "Vault HTTP 401" => (
                                "Проверьте ключ администратора и код 2FA.",
                                "Check your admin key and 2FA code.",
                            ),
                            _ => (
                                "Не удалось подтвердить создание ключа. Проверьте веб-панель.",
                                "Could not confirm key creation. Check the web admin panel.",
                            ),
                        }
                    });
                    emit(&tx, Update::Setup(EventResult::Issued(result))).await;
                }));
            }
            "hub-on-copy" if step == "issued" => {
                let keys = self.hub.setup.keys.as_ref().context("My Key")?;
                let value = if id == "key" {
                    &keys.access
                } else {
                    &keys.recovery
                };
                arboard::Clipboard::new()?.set_text(value.to_string())?;
                self.notify(ui, self.tr("Ключ скопирован", "Key copied"));
            }
            "hub-on-use" if step == "issued" => {
                let keys = self.hub.setup.keys.as_ref().context("My Key")?;
                p.set_endpoint(p.get_setup_url());
                p.set_access(keys.access.as_str().into());
                self.vault_action(ui, "hub-connect", "")?;
                self.hub.setup.close(&p);
            }
            _ => (),
        }
        Ok(())
    }
    pub(super) fn setup_event(&mut self, ui: &App, result: EventResult) -> Result<()> {
        let p = ui.global::<Platform>();
        if let EventResult::Progress((ru, en)) = result {
            p.set_setup_busy(self.tr(ru, en).into());
            return Ok(());
        }
        self.hub.setup.task = None;
        p.set_setup_busy("".into());
        match result {
            EventResult::Installed(url, Ok(())) => {
                self.hub.setup.approved = None;
                self.owner_done(ui, &url, Ok(()))?;
                let d = ui.global::<Draft>();
                if d.get_owner_url().is_empty() {
                    d.set_owner_url(url.as_str().into());
                    d.set_owner_ready(true);
                }
                p.set_endpoint(url.as_str().into());
                p.set_access("".into());
                self.begin_key(&p, &url)?;
                self.notify(ui, self.tr("Vault установлен", "Vault installed"));
            }
            EventResult::Installed(_, Err(msg)) => {
                self.hub.setup.show(&p, "review-vps");
                self.setup_message(&p, msg);
            }
            EventResult::Issued(Ok(keys)) => {
                self.hub.setup.keys = Some(keys);
                self.hub.setup.show(&p, "issued");
            }
            EventResult::Issued(Err(msg)) => self.setup_message(&p, msg),
            EventResult::Progress(_) => unreachable!(),
        }
        Ok(())
    }
}
