use anyhow::{Context, Result, ensure};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub version: u32,
    pub servers: BTreeMap<String, Rule>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub diagnostics: bool,
    pub auto_recovery: bool,
    #[serde(default)]
    pub services: BTreeMap<String, Service>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub containers: BTreeMap<String, Container>,
    pub limits: Limits,
    pub on_failure: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub max_attempts: u32,
    pub cooldown_seconds: u32,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    pub allowed_actions: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Container {
    pub allowed_actions: Vec<String>,
    #[serde(default)]
    pub stop_if_unhealthy: bool,
}
pub fn valid(s: &str) -> bool {
    !s.is_empty()
        && s.len() < 128
        && !s.starts_with('-')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.@-".contains(c))
}
impl Policy {
    pub fn parse(text: &str) -> Result<Self> {
        ensure!(text.len() < 262144, "Policy size");
        let p: Self = serde_yaml::from_str(text)?;
        ensure!(p.version == 1, "Version");
        for (name, r) in &p.servers {
            ensure!(
                valid(name)
                    && (1..=5).contains(&r.limits.max_attempts)
                    && (30..=86400).contains(&r.limits.cooldown_seconds)
                    && matches!(r.on_failure.as_str(), "telegram" | "audit"),
                "Rule"
            );
            for (name, c) in &r.containers {
                ensure!(
                    valid(name)
                        && c.allowed_actions.iter().all(|a| a == "start")
                        && (!c.stop_if_unhealthy || !c.allowed_actions.is_empty()),
                    "Container action"
                );
            }
            for (svc, c) in &r.services {
                ensure!(
                    valid(svc)
                        && c.allowed_actions
                            .iter()
                            .all(|a| matches!(a.as_str(), "restart" | "reload")),
                    "Action"
                )
            }
        }
        Ok(p)
    }
    pub fn decision(
        &self,
        host: &str,
        service: &str,
        action: &str,
        approved: bool,
    ) -> tero_policy::Decision {
        let Some(rule) = self.servers.get(host) else {
            return tero_policy::Decision::Deny;
        };
        let actions = match service.strip_prefix("docker/") {
            Some(name) => rule.containers.get(name).map(|c| &c.allowed_actions),
            None => rule.services.get(service).map(|s| &s.allowed_actions),
        };
        let scope =
            rule.diagnostics && actions.is_some_and(|list| list.iter().any(|a| a == action));
        tero_policy::decide(
            tero_policy::Mode::Ask,
            scope,
            true,
            rule.auto_recovery || approved,
        )
    }
}
#[derive(Deserialize, Serialize)]
pub struct Event {
    pub event: String,
    pub at: i64,
    pub host: String,
    pub kind: String,
}
pub fn verify(key: &str, signature: &str, body: &[u8], now: i64) -> Result<Event> {
    ensure!(
        key.len() >= 16 && signature.len() == 64 && signature.is_ascii() && body.len() <= 16384,
        "Signature"
    );
    let sig = (0..64)
        .step_by(2)
        .map(|i| u8::from_str_radix(&signature[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()?;
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(key.as_bytes())?;
    mac.update(body);
    mac.verify_slice(&sig).ok().context("Signature")?;
    let e: Event = serde_json::from_slice(body)?;
    ensure!(
        now.abs_diff(e.at) <= 300 && valid(&e.event) && valid(&e.host) && e.kind.len() <= 256,
        "Expired or invalid event"
    );
    Ok(e)
}
#[test]
fn restricted() {
    use tero_policy::Decision::*;
    let p=Policy::parse("version: 1\nservers:\n  web:\n    diagnostics: true\n    auto_recovery: false\n    services: {nginx: {allowed_actions: [restart]}}\n    limits: {max_attempts: 2, cooldown_seconds: 300}\n    on_failure: telegram").unwrap();
    assert_eq!(p.decision("web", "nginx", "restart", false), Review);
    assert_eq!(p.decision("web", "nginx", "restart", true), Allow);
    assert_eq!(p.decision("web", "nginx", "reload", true), Deny);
}

#[test]
fn separate_container_permissions() {
    use tero_policy::Decision::*;
    let text = r#"version: 1
servers:
  web:
    diagnostics: true
    auto_recovery: false
    containers: {app: {allowed_actions: [start], stop_if_unhealthy: true}}
    limits: {max_attempts: 1, cooldown_seconds: 30}
    on_failure: telegram"#;
    let p = Policy::parse(text).unwrap();
    assert_eq!(p.decision("web", "docker/app", "start", false), Review);
    assert_eq!(p.decision("web", "docker/app", "start", true), Allow);
    assert_eq!(p.decision("web", "app", "start", true), Deny);
    assert_eq!(p.decision("web", "docker/app", "stop", true), Deny);
    assert!(Policy::parse(&text.replace("[start]", "[stop]")).is_err());
    assert!(Policy::parse(&text.replace("app:", "-bad:")).is_err());
}
