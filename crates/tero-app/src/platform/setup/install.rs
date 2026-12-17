use super::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use tokio::io::AsyncWriteExt;

type Pins = BTreeMap<String, String>;
const ARCHIVE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vault.tar.gz"));
const INSTALL: &str = include_str!("../../../../../deploy/install-vps.sh");
#[derive(Clone)]
pub(super) struct Plan {
    pub host: String,
    domain: bool,
    hops: Vec<(String, String, String)>,
}
impl Plan {
    pub fn new(host: String, domain: bool, route: &[Host], pins: &Pins) -> Self {
        Self {
            host,
            domain,
            hops: route
                .iter()
                .map(|h| {
                    (
                        h.endpoint(),
                        h.user.clone(),
                        pins.get(&h.endpoint()).cloned().unwrap_or_default(),
                    )
                })
                .collect(),
        }
    }
    pub fn matches(&self, route: &[Host], pins: &Pins) -> bool {
        !route.is_empty()
            && self.hops.len() == route.len()
            && self.hops.iter().zip(route).all(|((addr, user, pin), h)| {
                *addr == h.endpoint()
                    && *user == h.user
                    && !pin.is_empty()
                    && pins.get(addr) == Some(pin)
            })
    }
    fn command(&self, path: &str, hash: &str, proof: &str) -> String {
        let mode = if self.domain { "domain" } else { "ip" };
        let checksum = format!("{:x}", Sha256::digest(ARCHIVE));
        let args = [path, &checksum, &self.host, mode, hash, proof]
            .map(tero_deploy::quote)
            .join(" ");
        format!(
            "if [ \"$(id -u)\" = 0 ]; then set -- sh; else sudo -n true 2>/dev/null || exit 19; set -- sudo -n sh; fi\n\"$@\" -s -- {args} >/dev/null 2>&1 <<'TERO_INSTALL'\n{}\nTERO_INSTALL",
            INSTALL.replace('\r', "")
        )
    }
    pub async fn run(
        self,
        tx: &Sender<Event>,
        hash: &str,
        route: &[Host],
        pins: &Pins,
    ) -> std::result::Result<(), Message> {
        let session = Session::connect(route, pins, false).await.map_err(|_| {
            (
                "Не удалось подключиться. Проверьте SSH и отпечаток VPS.",
                "Check SSH access and the VPS fingerprint.",
            )
        })?;
        let progress = |m| emit(tx, Update::Setup(EventResult::Progress(m)));
        progress(("Загружаем файлы Vault…", "Uploading Vault files…")).await;
        let uploaded = tokio::time::timeout(Duration::from_secs(90), async {
            let (code, tmp, _) = session
                .exec_status("mktemp -d /tmp/tero.XXXXXXXXXX", 10)
                .await?;
            let dir = tmp.trim();
            ensure!(
                code == 0
                    && dir.strip_prefix("/tmp/tero.").is_some_and(
                        |s| s.len() == 10 && s.bytes().all(|c| c.is_ascii_alphanumeric())
                    ),
                "Staging"
            );
            let sftp = session.sftp().await?;
            let path = format!("{dir}/vault.tar.gz");
            let mut f = sftp.create(path.clone()).await?;
            f.write_all(ARCHIVE).await?;
            f.shutdown().await?;
            Ok::<_, anyhow::Error>((dir.to_owned(), path))
        })
        .await;
        let Ok(Ok((dir, path))) = uploaded else {
            return Err((
                "Не удалось загрузить файлы. Проверьте SFTP и место на диске.",
                "Upload failed. Check SFTP and disk space.",
            ));
        };
        progress((
            "Выпускаем сертификат, собираем и запускаем Vault…",
            "Issuing the certificate, building and starting Vault…",
        ))
        .await;
        let proof = uid();
        let result = session
            .exec_status(&self.command(&path, hash, &proof), 3600)
            .await;
        let _ = session
            .exec_status(&format!("rm -f -- {path} && rmdir -- {dir}"), 10)
            .await;
        match result {
            Ok((0, _, _)) => (),
            Ok((code, _, _)) => return Err(failure(code)),
            Err(_) => {
                return Err((
                    "Связь прервалась. Проверьте состояние Vault на VPS перед повтором.",
                    "Connection lost. Check Vault on the VPS before retrying.",
                ));
            }
        }
        progress(("Проверяем HTTPS…", "Verifying HTTPS…")).await;
        let url = format!("https://{}", self.host);
        if check_origin(&url, &proof).await.is_ok() {
            Ok(())
        } else {
            Err((
                "Vault запущен. Проверьте адрес, сертификат и порт 443 и повторите проверку.",
                "Vault started. Check the URL, certificate and port 443, then retry.",
            ))
        }
    }
}

async fn check_origin(url: &str, proof: &str) -> Result<()> {
    let c = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(5))
        .build()?;
    for _ in 0..8 {
        if let Ok(r) = c.get(format!("{url}/tero-instance")).send().await
            && r.status().is_success()
            && r.content_length() == Some(proof.len() as u64)
            && r.text().await.is_ok_and(|s| s == proof)
            && let Ok(r) = c.get(format!("{url}/api/v1/health")).send().await
            && r.status().is_success()
            && r.content_length() == Some(2)
            && r.text().await.is_ok_and(|s| s == "ok")
        {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    bail!("HTTPS")
}
fn failure(code: u32) -> Message {
    match code {
        19 => (
            "Нужен root или sudo без пароля.",
            "Use root or passwordless sudo.",
        ),
        20 => (
            "Нужен Ubuntu или Debian с утилитой flock.",
            "Use Ubuntu or Debian with flock installed.",
        ),
        21 => (
            "Установка уже идёт или на VPS есть другой Vault.",
            "An installation is running or another vault exists on this VPS.",
        ),
        22 => (
            "Порт 80, 443 или 8940 уже занят. Проверьте службы на VPS.",
            "Port 80, 443 or 8940 is busy. Check the services on the VPS.",
        ),
        23 => (
            "Не удалось проверить или распаковать архив.",
            "Could not verify or extract the archive.",
        ),
        24 => (
            "Проверьте apt и наличие Docker Compose v2 на VPS.",
            "Check apt and Docker Compose v2 on the VPS.",
        ),
        26 => (
            "Не удалось получить сертификат. Проверьте адрес и порт 80.",
            "Certificate request failed. Check the address and port 80.",
        ),
        27 => (
            "Сборка не завершилась. Проверьте память, диск и доступ к Docker Hub.",
            "Build failed. Check memory, storage and Docker Hub connectivity.",
        ),
        28 => (
            "Сервер Vault не ответил на проверку.",
            "Vault did not respond to the health check.",
        ),
        29 => (
            "Не удалось подтвердить создание владельца.",
            "Could not confirm owner setup.",
        ),
        30 => (
            "Не удалось запустить HTTPS. Проверьте порты 80 и 443.",
            "HTTPS failed to start. Check ports 80 and 443.",
        ),
        _ => (
            "Не удалось установить Vault. Проверьте доступ и место на VPS.",
            "Could not install Vault. Check access and storage on the VPS.",
        ),
    }
}
