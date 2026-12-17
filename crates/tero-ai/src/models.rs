use super::*;
use std::{collections::BTreeSet, time::Duration};

#[derive(Deserialize)]
pub struct Provider<'a> {
    pub name: &'a str,
    pub url: &'a str,
    #[serde(borrow)]
    pub models: Vec<&'a str>,
}

// Compiled into both clients. No provider receives a request to populate these defaults.
pub static PROVIDERS: LazyLock<Vec<Provider<'static>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../providers.json")).expect("invalid built-in provider list")
});

pub fn presets(url: &str) -> &'static [&'static str] {
    let url = match url.trim().trim_end_matches('/') {
        "https://api.deepseek.com/v1" => "https://api.deepseek.com",
        base => base,
    };
    PROVIDERS
        .iter()
        .find(|p| p.url == url)
        .map_or(&[], |p| p.models.as_slice())
}

impl Config {
    pub async fn list_models(&self) -> Result<Vec<String>> {
        self.validate_url()?;
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(8))
            .build()?;
        let req = client.get(format!("{}/models", self.url.trim_end_matches('/')));
        let req = match self.provider.as_str() {
            "Anthropic" => req
                .header("x-api-key", &self.key)
                .header("anthropic-version", "2023-06-01")
                .query(&[("limit", 100)]),
            "Gemini" => req
                .header("x-goog-api-key", &self.key)
                .query(&[("pageSize", 1000)]),
            _ if self.key.is_empty() => req,
            _ => req.bearer_auth(&self.key),
        };
        let mut res = req.send().await?;
        ensure!(res.status().is_success(), "Model listing failed");
        let mut bytes = Vec::new();
        while let Some(chunk) = res.chunk().await? {
            ensure!(
                bytes.len() + chunk.len() <= 4 * 1024 * 1024,
                "Model listing too large"
            );
            bytes.extend_from_slice(&chunk);
        }
        parse(&serde_json::from_slice(&bytes)?)
    }
}

fn parse(payload: &Value) -> Result<Vec<String>> {
    let rows = payload["data"]
        .as_array()
        .or_else(|| payload["models"].as_array())
        .context("Missing model list")?;
    let mut ids = BTreeSet::new();
    for row in rows.iter().take(4096) {
        if row["supportedGenerationMethods"]
            .as_array()
            .is_some_and(|methods| {
                !methods
                    .iter()
                    .any(|m| m == "generateContent" || m == "streamGenerateContent")
            })
            || row["active"] == false
            || row["capabilities"]["completion_chat"] == false
        {
            continue;
        }
        let Some(id) = row["id"].as_str().or_else(|| row["name"].as_str()) else {
            continue;
        };
        let id = id.strip_prefix("models/").unwrap_or(id);
        if id.is_empty()
            || id.len() >= 200
            || id.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            continue;
        }
        let lower = id.to_ascii_lowercase();
        if [
            "embedding",
            "whisper",
            "moderation",
            "dall-e",
            "tts-",
            "gpt-image",
            "-realtime",
            "-transcribe",
        ]
        .iter()
        .any(|s| lower.contains(s))
        {
            continue;
        }
        ids.insert(id.to_owned());
    }
    ensure!(!ids.is_empty(), "No chat models");
    Ok(ids.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn model_lists_match_endpoint_and_exclude_non_chat_entries() -> Result<()> {
        assert!(presets("https://api.openai.com/v1/").len() > 1);
        assert!(presets("https://api.openai.com.invalid/v1").is_empty());
        assert_eq!(
            parse(&json!({"models":[
                {"name":"models/test","supportedGenerationMethods":["generateContent"]},
                {"name":"models/voice","supportedGenerationMethods":["bidiGenerateContent"]}
            ]}))?,
            ["test"]
        );
        assert_eq!(
            parse(&json!({"data":[
                {"id":"a/model"},{"id":"a/model"},{"id":"text-embedding-3-small"},{"id":"bad\nname"},{"id":"a","active":false}
            ]}))?,
            ["a/model"]
        );
        assert!(parse(&json!({"error":"forbidden"})).is_err());
        Ok(())
    }
}
