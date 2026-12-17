use anyhow::{Result, ensure};
use serde_json::{Value, json};
pub struct Bot(pub String);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reply {
    Pair,
    InvalidCode,
    Menu,
    Admin,
}

impl Reply {
    fn payload(self, user: i64, ru: bool, origin: &str) -> Value {
        let t = |a: &'static str, b: &'static str| if ru { a } else { b };
        let text = match self {
            Self::Pair => t(
                "Откройте Telegram в веб-панели Tero Vault. Скопируйте команду /start вместе с кодом и отправьте её в этот чат.",
                "Open Telegram in the Tero Vault web panel. Copy the full /start command including the code and send it here.",
            ),
            Self::InvalidCode => t(
                "Код неверный или истёк. Получите новую команду в разделе Telegram веб-панели Tero Vault.",
                "The code is invalid or expired. Get a new command in the Telegram section of the Tero Vault web panel.",
            ),
            Self::Menu => t(
                "Tero Vault подключён. Здесь вы будете получать уведомления и запросы на восстановление.\n\n/admin — открыть веб-панель\n/help — показать эту справку",
                "Tero Vault is connected. Alerts and recovery requests will appear here.\n\n/admin — open the web panel\n/help — show this help",
            ),
            Self::Admin => t(
                "Для входа нужен ключ владельца или администратора. Ключ владельца можно скопировать в Tero → Настройки → Vault. Не отправляйте его в чат.",
                "Sign in with an owner or admin key. Copy the owner key in Tero → Settings → Vault. Never send it in chat.",
            ),
        };
        let mut data = json!({"chat_id":user, "text":text});
        if self == Self::Admin {
            if let Some(url) = panel_url(origin) {
                data["reply_markup"] = json!({"inline_keyboard":[[{
                    "text": t("Открыть Tero Vault", "Open Tero Vault"), "url":url
                }]]});
            } else {
                data["text"] = t(
                    "В Tero откройте Настройки → Vault. Нажмите «Скопировать ключ владельца», затем «Открыть веб-панель». Не отправляйте ключ в чат.",
                    "In Tero, go to Settings → Vault. Select Copy owner key, then Open web panel. Never send the key in chat.",
                ).into();
            }
        }
        data
    }
}

// Only an operator-configured origin can become a button. Never use a chat
// argument, incoming Host header or a URL containing a key.
fn panel_url(origin: &str) -> Option<String> {
    let url = reqwest::Url::parse(origin).ok()?;
    (url.scheme() == "https"
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none())
    .then(|| url.to_string())
}

impl Bot {
    pub async fn reply(&self, user: i64, ru: bool, reply: Reply) -> Result<()> {
        let origin = std::env::var("TERO_PUBLIC_URL").unwrap_or_default();
        self.call("sendMessage", reply.payload(user, ru, &origin))
            .await?;
        Ok(())
    }
    pub async fn call(&self, method: &str, data: Value) -> Result<Value> {
        ensure!(
            !self.0.is_empty()
                && self
                    .0
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_-:".contains(c)),
            "Bot token"
        );
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(20))
            .build()?;
        let base = std::env::var("TERO_TELEGRAM_API")
            .unwrap_or_else(|_| "https://api.telegram.org".into());
        let url = reqwest::Url::parse(&base)?;
        ensure!(
            url.scheme() == "https"
                || (url.scheme() == "http"
                    && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))),
            "HTTPS required"
        );
        let mut result = async {
            client
                .post(format!(
                    "{}/bot{}/{method}",
                    base.trim_end_matches('/'),
                    self.0
                ))
                .json(&data)
                .send()
                .await?
                .json::<Value>()
                .await
        }
        .await
        .map_err(|_| anyhow::anyhow!("Telegram unavailable"))?;
        ensure!(result["ok"] == true, "Telegram rejected request");
        Ok(result["result"].take())
    }
    pub async fn notify(&self, user: i64, text: &str, approval: Option<&str>) -> Result<()> {
        let mut v = json!({"chat_id":user,"text":text.chars().take(3500).collect::<String>()});
        if let Some(id) = approval {
            v["reply_markup"] = json!({"inline_keyboard":[[{"text":"Разрешить один раз / Allow once","callback_data":format!("yes:{id}")},{"text":"Отказать / Deny","callback_data":format!("no:{id}")}],[{"text":"Подробнее / Details","callback_data":format!("info:{id}")}]]})
        }
        self.call("sendMessage", v).await?;
        Ok(())
    }
}

#[test]
fn admin_button_uses_a_clean_https_origin_only() {
    let panel = Reply::Admin.payload(12, true, "https://vault.example.org:8443");
    assert_eq!(
        panel["reply_markup"]["inline_keyboard"][0][0]["url"],
        "https://vault.example.org:8443/"
    );
    for bad in [
        "",
        "http://example.org",
        "https://name@example.org",
        "https://example.org/?key=x",
        "https://example.org/#x",
        "https://example.org/path",
    ] {
        let fallback = Reply::Admin.payload(12, false, bad);
        assert!(fallback.get("reply_markup").is_none());
        assert!(fallback["text"].as_str().unwrap().contains("Settings"));
    }
    for reply in [Reply::Menu, Reply::Pair, Reply::InvalidCode] {
        assert!(
            reply
                .payload(12, false, "https://vault.example.org")
                .get("reply_markup")
                .is_none()
        );
    }
}
