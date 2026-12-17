use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Host {
    pub id: String,
    pub name: String,
    pub addr: String,
    pub port: u16,
    pub user: String,
    pub key: String,
    pub secret: String,
    pub group: String,
    pub extra_groups: Vec<String>,
    pub country: String,
    pub os: String,
    pub favorite: bool,
    pub bash: Option<Prompt>,
    pub watch: bool,
    pub recent: u64,
    pub proxy: String,
    pub via: Vec<String>,
    pub setup: String,
    pub step: usize,
    pub tunnels: String,
}
impl Host {
    pub fn in_group(&self, name: &str) -> bool {
        self.group == name || self.extra_groups.iter().any(|g| g == name)
    }
    pub fn set_group(&mut self, group: &str, member: bool) {
        if group.is_empty() {
            return;
        }
        self.extra_groups.retain(|g| g != group);
        if member {
            if self.group.is_empty() {
                self.group = group.into()
            } else if self.group != group {
                self.extra_groups.push(group.into())
            }
        } else if self.group == group {
            self.group = if self.extra_groups.is_empty() {
                String::new()
            } else {
                self.extra_groups.remove(0)
            };
        }
    }
    pub fn endpoint(&self) -> String {
        format!("[{}]:{}", self.addr, self.port)
    }
    pub fn matches(&self, q: &str) -> bool {
        [
            &self.name,
            &self.addr,
            &self.group,
            &self.os,
            &self.country,
            &self.user,
        ]
        .iter()
        .any(|s| s.to_lowercase().contains(&q.trim().to_lowercase()))
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.name.trim().is_empty() && !self.user.trim().is_empty() && self.port > 0,
            "Name, user and port required"
        );
        ensure!(
            !self.addr.is_empty()
                && self
                    .addr
                    .chars()
                    .all(|c| c.is_alphanumeric() || ".-_:".contains(c)),
            "Invalid host"
        );
        Ok(())
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Arrangement {
    #[default]
    Manual,
    Grid,
    Master,
    Columns,
    Rows,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PromptStyle {
    Clean,
    #[default]
    Blocks,
    Frame,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Symbol {
    #[default]
    #[serde(rename = "❯")]
    Chevron,
    #[serde(rename = "→")]
    Arrow,
    #[serde(rename = "$")]
    Shell,
    #[serde(rename = ">")]
    Plain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Prompt {
    pub style: PromptStyle,
    pub symbol: Symbol,
    pub logo: bool,
    pub user: bool,
    pub host: bool,
    pub path: bool,
    pub short: bool,
    pub git: bool,
    pub clock: bool,
    pub status: bool,
    pub multiline: bool,
    pub tab: bool,
    pub accents: [u8; 4],
}
impl Default for Prompt {
    fn default() -> Self {
        Self {
            style: PromptStyle::Blocks,
            symbol: Symbol::Chevron,
            logo: true,
            user: true,
            host: false,
            path: true,
            short: false,
            git: true,
            clock: true,
            status: true,
            multiline: true,
            tab: true,
            accents: [2, 4, 5, 6],
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub ru: bool,
    pub mask: bool,
    pub motion: bool,
    pub windows_keyboard: bool,
    pub quick_actions: bool,
    pub profile: String,
    pub dense: bool,
    pub prompt_asked: bool,
    pub prompt: Prompt,
    pub layout: Arrangement,
    pub gap: u32,
    pub font: String,
    pub size: u32,
    pub spacing: u32,
    pub history: usize,
    pub theme: usize,
    pub cursor: usize,
    pub live: u64,
    pub poll: u64,
    pub threshold: u32,
    pub webhook: String,
    pub signing_key: String,
    pub geo: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            ru: true,
            mask: false,
            motion: true,
            windows_keyboard: false,
            quick_actions: false,
            profile: String::new(),
            dense: false,
            prompt_asked: false,
            prompt: Prompt::default(),
            layout: Arrangement::Manual,
            gap: 6,
            font: "Cascadia Mono".into(),
            size: 15,
            spacing: 4,
            history: 5000,
            theme: 0,
            cursor: 0,
            live: 5,
            poll: 30,
            threshold: 90,
            webhook: String::new(),
            signing_key: String::new(),
            geo: String::new(),
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Grant {
    pub name: String,
    pub hosts: Vec<String>,
    pub presets: Vec<String>,
    #[serde(default)]
    pub read_only: bool,
    #[serde(default)]
    pub lua: bool,
    #[serde(default)]
    pub plugins: bool,
    #[serde(default)]
    pub selection: bool,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct McpSettings {
    pub port: u16,
    pub parallel: usize,
    pub timeout: u64,
    pub autostart: bool,
    pub stdio: bool,
}
impl Default for McpSettings {
    fn default() -> Self {
        Self {
            port: 8731,
            parallel: 4,
            timeout: 90,
            autostart: false,
            stdio: true,
        }
    }
}
pub const MAX_PANES: usize = 8;
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub pane: usize,
    pub split: Direction,
    #[serde(default = "half")]
    pub ratio: f32,
}
fn half() -> f32 {
    0.5
}
pub fn validate_steps(steps: &[Step]) -> Result<()> {
    ensure!(steps.len() < MAX_PANES, "workspace.tiles · 1–7");
    for (i, s) in steps.iter().enumerate() {
        ensure!(
            s.pane >= 1 && s.pane <= i + 1,
            "workspace.tiles[{}].pane · 1–{}",
            i + 1,
            i + 1
        );
        ensure!(
            (0.1..=0.9).contains(&s.ratio),
            "workspace.tiles[{}].ratio · 0.1–0.9",
            i + 1
        );
    }
    Ok(())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaneGroup {
    pub hosts: Vec<String>,
    pub steps: Vec<Step>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
    pub groups: Vec<PaneGroup>,
    pub focus: usize,
}
impl Workspace {
    pub fn count(&self) -> usize {
        self.groups.iter().map(|g| g.hosts.len()).sum()
    }
    pub fn verify(&self, catalog: &Catalog) -> Result<()> {
        ensure!(
            (1..=16).contains(&self.count()) && self.focus < self.count(),
            "1–16"
        );
        for group in &self.groups {
            validate_steps(&group.steps)?;
            ensure!(
                group.hosts.len() == group.steps.len() + 1,
                "Invalid workspace"
            );
            for id in &group.hosts {
                catalog.host(id)?.validate()?;
                catalog.route(id)?;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct FolderStyle {
    pub color: String,
    pub icon: String,
}
impl Default for FolderStyle {
    fn default() -> Self {
        Self {
            color: "#A1A1A1".into(),
            icon: "folder".into(),
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Catalog {
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub local_platform: serde_json::Value,
    pub folder_styles: BTreeMap<String, FolderStyle>,
    pub flat_catalog: bool,
    pub plugins: BTreeMap<String, String>,
    pub plugin_layers: Vec<String>,
    pub plugin_shortcuts: BTreeMap<String, Vec<usize>>,
    pub workspaces: BTreeMap<String, Workspace>,
    pub mcp: McpSettings,
    pub hosts: Vec<Host>,
    pub groups: Vec<String>,
    pub pins: BTreeMap<String, String>,
    pub prefs: Settings,
    pub snippets: BTreeMap<String, String>,
    pub proxies: BTreeMap<String, String>,
    pub agents: BTreeMap<String, Grant>,
    pub events: Vec<String>,
    pub audit: Vec<String>,
}
impl Catalog {
    pub fn remove_folder(&mut self, name: &str) -> bool {
        if name.is_empty() || !self.groups.iter().any(|g| g == name) {
            return false;
        }
        self.groups.retain(|g| g != name);
        self.folder_styles.remove(name);
        for host in &mut self.hosts {
            host.set_group(name, false);
        }
        true
    }

    pub fn host(&self, id: &str) -> Result<&Host> {
        self.hosts
            .iter()
            .find(|h| h.id == id)
            .context("Unknown server")
    }
    pub fn route(&self, id: &str) -> Result<Vec<Host>> {
        let mut seen = HashSet::new();
        let mut out = vec![];
        fn add(c: &Catalog, id: &str, s: &mut HashSet<String>, v: &mut Vec<Host>) -> Result<()> {
            let h = c.host(id)?;
            ensure!(
                s.len() < 10 && s.insert(h.endpoint()),
                "Repeated hop or route too long"
            );
            for via in &h.via {
                add(c, via, s, v)?
            }
            let mut node = h.clone();
            if !h.proxy.is_empty() {
                ensure!(v.is_empty(), "Only the first hop can use a proxy");
                node.proxy = c.proxies.get(&h.proxy).context("Missing proxy")?.clone();
            }
            v.push(node);
            Ok(())
        }
        add(self, id, &mut seen, &mut out)?;
        Ok(out)
    }
    pub fn portable(&self) -> Self {
        let mut c = self.clone();
        c.local_platform = serde_json::Value::Null;
        c.agents.clear();
        c.plugins.clear();
        c.plugin_layers.clear();
        c.plugin_shortcuts.clear();
        c.workspaces.clear();
        c.mcp = Default::default();
        c.events.clear();
        c.audit.clear();
        c.proxies.clear();
        c.prefs.profile.clear();
        c.prefs.signing_key.clear();
        c.prefs.webhook.clear();
        for h in &mut c.hosts {
            h.secret.clear();
            h.key.clear();
            h.watch = false;
            h.bash = None;
        }
        c
    }
}
pub fn parse_config(raw: &str, user: &str, home: &str) -> Vec<Host> {
    let mut out = Vec::new();
    let mut active: Vec<Host> = vec![];
    for line in raw.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once([' ', '\t', '=']) else {
            continue;
        };
        let v = v.trim().trim_start_matches('=').trim().trim_matches('"');
        if k.eq_ignore_ascii_case("host") {
            out.append(&mut active);
            active = v
                .split_whitespace()
                .filter(|n| !n.contains(['*', '?', '!']))
                .map(|n| Host {
                    name: n.into(),
                    addr: n.into(),
                    port: 22,
                    user: user.into(),
                    ..Default::default()
                })
                .collect();
            continue;
        }
        if k.eq_ignore_ascii_case("match") {
            out.append(&mut active);
            continue;
        }
        for h in &mut active {
            match k.to_lowercase().as_str() {
                "hostname" => h.addr = v.into(),
                "user" => h.user = v.into(),
                "port" => h.port = v.parse().unwrap_or(0),
                "identityfile" => h.key = v.replacen("~/", &format!("{home}/"), 1),
                "proxyjump" | "proxycommand" if v != "none" => h.proxy = format!("Import: {v}"),
                _ => (),
            }
        }
    }
    out.append(&mut active);
    out.retain(|h| h.validate().is_ok());
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cycle() {
        let mut c = Catalog::default();
        for (i, j) in [("a", "b"), ("b", "a")] {
            c.hosts.push(Host {
                id: i.into(),
                addr: i.into(),
                via: vec![j.into()],
                ..Default::default()
            });
        }
        assert!(c.route("a").is_err());
    }
    #[test]
    fn config() {
        let hosts = parse_config(
            "Host *\nHost app\n HostName lab.test\n Port 2222\n ProxyCommand nope",
            "me",
            "/",
        );
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].port, 2222);
        assert!(!hosts[0].proxy.is_empty());
    }
}
