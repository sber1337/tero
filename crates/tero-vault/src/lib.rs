use anyhow::{Context, Result, ensure};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305,
    aead::{Aead, AeadCore, OsRng, Payload},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use tero_protocol::{API, Record, decode, digest, encode};
mod namespace;
pub fn random() -> String {
    encode(XChaCha20Poly1305::generate_key(&mut OsRng))
}
pub fn seal(key: &str, aad: &str, data: &[u8]) -> Result<String> {
    let cipher = XChaCha20Poly1305::new_from_slice(&decode(key)?)
        .ok()
        .context("Key length")?;
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let body = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: data,
                aad: aad.as_bytes(),
            },
        )
        .ok()
        .context("Encryption")?;
    Ok(encode([&nonce[..], &body].concat()))
}
pub fn open(key: &str, aad: &str, data: &str) -> Result<Vec<u8>> {
    let cipher = XChaCha20Poly1305::new_from_slice(&decode(key)?)
        .ok()
        .context("Key length")?;
    let raw = decode(data)?;
    ensure!(raw.len() >= 40, "Invalid record");
    cipher
        .decrypt(
            raw[..24].into(),
            Payload {
                msg: &raw[24..],
                aad: aad.as_bytes(),
            },
        )
        .ok()
        .context("Record authentication failed")
}
#[derive(Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Connection {
    pub url: String,
    pub token: String,
    pub device: String,
    #[serde(default)]
    pub files: Objects,
    #[serde(default)]
    pub cursor: BTreeMap<String, (i64, String)>,
    /// Remote object key to local catalog key. The cursor retains revisions
    /// after deletion, but a newly created local record needs fresh consent.
    #[serde(default)]
    pub bindings: BTreeMap<String, String>,
    #[serde(default)]
    pub background: bool,
    #[serde(default)]
    pub paused: bool,
}
impl Connection {
    pub fn auth(&self) -> String {
        if let Some(seed) = self.token.strip_prefix("my.") {
            digest(format!("auth/{seed}"))
        } else {
            self.token.clone()
        }
    }
    pub fn key(&self) -> Result<String> {
        let s = self.token.strip_prefix("my.").context("My Key")?;
        ensure!(decode(s)?.len() == 32, "My Key");
        Ok(digest(format!("vault/{s}")))
    }
    pub fn endpoint(&self, path: &str) -> Result<String> {
        let u = reqwest::Url::parse(&self.url)?;
        ensure!(
            (u.scheme() == "https"
                || u.scheme() == "http"
                    && matches!(u.host_str(), Some("127.0.0.1" | "[::1]" | "localhost")))
                && u.username().is_empty()
                && u.password().is_none()
                && u.query().is_none()
                && u.fragment().is_none(),
            "HTTPS required"
        );
        Ok(format!("{}{API}/{path}", u.as_str().trim_end_matches('/')))
    }
    pub async fn request(
        &self,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> Result<serde_json::Value> {
        let url = self.endpoint(path)?;
        let c = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(30))
            .build()?;
        let req = match body {
            Some(v) => c.post(url).json(&v),
            None => c.get(url),
        };
        let mut res = req
            .bearer_auth(self.auth())
            .header("X-Tero-Device", &self.device)
            .send()
            .await
            .map_err(|_| anyhow::anyhow!("Vault offline"))?;
        ensure!(
            res.status().is_success(),
            "Vault HTTP {}",
            res.status().as_u16()
        );
        const LIMIT: usize = 16 * 1024 * 1024;
        ensure!(
            res.content_length().unwrap_or(0) <= LIMIT as u64,
            "Vault limit"
        );
        let mut b = vec![];
        while let Some(chunk) = res
            .chunk()
            .await
            .map_err(|_| anyhow::anyhow!("Vault offline"))?
        {
            ensure!(b.len() + chunk.len() <= LIMIT, "Vault limit");
            b.extend_from_slice(&chunk)
        }
        Ok(serde_json::from_slice(&b)?)
    }
}
pub type Objects = BTreeMap<String, serde_json::Value>;
fn strip_local_settings(h: &mut tero_core::Host) {
    if !h.key.is_empty() {
        h.secret.clear()
    }
    h.key.clear();
    h.recent = 0;
    h.watch = false;
    h.bash = None;
    h.setup.clear();
    h.step = 0;
}
pub fn objects(c: &tero_core::Catalog) -> Result<Objects> {
    let mut o = Objects::new();
    for h in &c.hosts {
        let mut h = h.clone();
        strip_local_settings(&mut h);
        o.insert(format!("host/{}", h.id), serde_json::to_value(h)?);
    }
    for g in &c.groups {
        o.insert(format!("group/{g}"), true.into());
    }
    for (kind, m) in [("proxy", &c.proxies), ("snippet", &c.snippets)] {
        for (k, v) in m {
            o.insert(format!("{kind}/{k}"), v.clone().into());
        }
    }
    Ok(o)
}
pub fn apply(c: &mut tero_core::Catalog, o: Objects) -> Result<()> {
    let mut copy = c.clone();
    let mut changed = BTreeSet::new();
    let mut proxies = BTreeSet::new();
    for (k, v) in o {
        let (kind, id) = k.split_once('/').context("Object")?;
        ensure!(!id.is_empty(), "Object ID");
        match kind {
            "host" => {
                let old = copy.hosts.iter().position(|h| h.id == id);
                if v.is_null() {
                    changed.insert(id.to_owned());
                    if let Some(i) = old {
                        copy.hosts.remove(i);
                    }
                    continue;
                }
                let mut host: tero_core::Host =
                    serde_json::from_value(v).ok().context("Invalid host")?;
                host.validate()?;
                ensure!(host.id == id, "ID");
                strip_local_settings(&mut host);
                if let Some(i) = old {
                    let h = &copy.hosts[i];
                    let same_account =
                        h.addr == host.addr && h.port == host.port && h.user == host.user;
                    if same_account {
                        // Keeping a local key would turn an incoming password into a
                        // passphrase and silently erase it on the next export.
                        if host.secret.is_empty() && !h.key.is_empty() {
                            host.key.clone_from(&h.key);
                            host.secret.clone_from(&h.secret);
                        }
                        host.watch = h.watch;
                        host.bash = h.bash;
                        host.setup = h.setup.clone();
                        host.step = h.step;
                        host.recent = h.recent
                    }
                    if !same_account || h.via != host.via || h.proxy != host.proxy {
                        changed.insert(id.to_owned());
                    }
                    copy.hosts[i] = host
                } else {
                    changed.insert(id.to_owned());
                    copy.hosts.push(host)
                }
            }
            "group" => {
                if v.is_null() {
                    copy.groups.retain(|s| s != id)
                } else if !copy.groups.iter().any(|g| g == id) {
                    copy.groups.push(id.into())
                }
            }
            "proxy" | "snippet" => {
                let m = if kind == "proxy" {
                    if copy.proxies.get(id).map(String::as_str) != v.as_str() {
                        proxies.insert(id.to_owned());
                    }
                    &mut copy.proxies
                } else {
                    &mut copy.snippets
                };
                if v.is_null() {
                    m.remove(id);
                } else {
                    m.insert(id.into(), v.as_str().context("Value")?.into());
                }
            }
            _ => anyhow::bail!("Unknown object"),
        }
    }
    for h in &copy.hosts {
        if proxies.contains(&h.proxy) {
            changed.insert(h.id.clone());
        }
    }
    if !changed.is_empty() {
        invalidate_routes(&mut copy, changed);
    }
    *c = copy;
    Ok(())
}

// Permissions and background tasks belong to the approved route, not just
// the host ID. A change to a jump server also affects downstream profiles.
fn invalidate_routes(c: &mut tero_core::Catalog, mut changed: BTreeSet<String>) {
    let mut via = BTreeMap::<&str, Vec<&str>>::new();
    for h in &c.hosts {
        for hop in &h.via {
            via.entry(hop).or_default().push(&h.id);
        }
    }
    let mut queue: Vec<_> = changed.iter().cloned().collect();
    while let Some(id) = queue.pop() {
        if let Some(destinations) = via.get(id.as_str()) {
            for &dest in destinations {
                if changed.insert(dest.into()) {
                    queue.push(dest.into());
                }
            }
        }
    }
    for grant in c.agents.values_mut() {
        grant.hosts.retain(|id| !changed.contains(id));
    }
    for h in &mut c.hosts {
        if changed.contains(&h.id) {
            h.watch = false;
        }
    }
}
#[derive(Default)]
pub struct Delta {
    pub upload: Vec<Record>,
    pub pull: Objects,
    pub conflicts: Vec<String>,
}
impl Connection {
    pub fn merge(
        &mut self,
        local: &Objects,
        remote: Vec<Record>,
        resolution: Option<(&str, bool)>,
    ) -> Result<Delta> {
        let key = self.key()?;
        let mut d = Delta::default();
        let mut all = local.clone();
        for id in self.cursor.keys() {
            all.entry(id.clone()).or_default();
        }
        let mut received = BTreeMap::new();
        for r in remote {
            let (id, v): (String, serde_json::Value) =
                serde_json::from_slice(&open(&key, &format!("{}/{}", r.id, r.revision), &r.data)?)
                    .ok()
                    .context("Invalid record")?;
            ensure!(
                digest(format!("{key}/{id}")) == r.id && r.revision > 0,
                "Record ID"
            );
            all.entry(id.clone()).or_default();
            ensure!(
                received.insert(id, (r.revision, v)).is_none(),
                "Duplicate record"
            );
        }
        let mut updates = BTreeMap::new();
        for (id, value) in all {
            let (base, old) = self.cursor.get(&id).cloned().unwrap_or((0, digest("null")));
            let (rev, other) = received.remove(&id).unwrap_or_default();
            ensure!(rev >= base && rev < i64::MAX, "Revision rollback");
            let hash = digest(value.to_string());
            let theirs = digest(other.to_string());
            ensure!(rev != base || theirs == old, "Revision mismatch");
            if hash == theirs {
                updates.insert(id, (rev, hash));
                continue;
            }
            let conflict = rev > base && hash != old;
            if conflict && resolution.is_none_or(|(s, _)| s != id) {
                d.conflicts.push(id);
                continue;
            }
            if rev > base && (!conflict || resolution.is_some_and(|(_, local)| !local)) {
                d.pull.insert(id.clone(), other);
                updates.insert(id, (rev, theirs));
            } else {
                let rid = digest(format!("{key}/{id}"));
                let next = rev + 1;
                let data = seal(
                    &key,
                    &format!("{rid}/{next}"),
                    &serde_json::to_vec(&(&id, value))?,
                )?;
                d.upload.push(Record {
                    id: rid,
                    revision: next,
                    data,
                });
                updates.insert(id, (next, hash));
            }
        }
        // Release a locally deleted name at the snapshot boundary. A record
        // created while the upload was in flight has never been approved.
        // Incoming deletions still need their alias until catalog commit.
        let deleted = digest("null");
        self.bindings.retain(|id, _| {
            d.pull.contains_key(id) || updates.get(id).is_none_or(|(_, hash)| *hash != deleted)
        });
        self.cursor.append(&mut updates);
        Ok(d)
    }
}
#[test]
fn two_devices() -> Result<()> {
    let mut a = Connection {
        token: format!("my.{}", random()),
        ..Default::default()
    };
    let mut b = a.clone();
    let mut o = Objects::from([("group/x".into(), true.into())]);
    let r = a.merge(&o, vec![], None)?.upload;
    assert_eq!(b.merge(&Objects::new(), r.clone(), None)?.pull, o);
    o.clear();
    let next = a.merge(&o, r, None)?.upload;
    let changed = Objects::from([("group/x".into(), false.into())]);
    assert_eq!(b.merge(&changed, next.clone(), None)?.conflicts.len(), 1);
    assert!(b.merge(&changed, next, Some(("group/x", false)))?.pull["group/x"].is_null());
    assert!(b.merge(&changed, vec![], None).is_err());
    Ok(())
}
