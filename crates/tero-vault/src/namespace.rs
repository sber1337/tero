use crate::{Connection, Objects, digest};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Names = BTreeMap<String, String>;

fn reserve(id: &str, occupied: &mut BTreeSet<String>) -> String {
    let mut name = id.to_owned();
    let mut n = 2;
    while !occupied.insert(name.clone()) {
        name = if id.starts_with("host/") {
            format!("{id}-{n}")
        } else {
            format!("{id} ({n})")
        };
        n += 1;
    }
    name
}

impl Connection {
    /// Old catalogs only stored the revision cursor. Their local keys were
    /// identical to wire keys, except key files, which live on the connection.
    pub fn local_keys(&self) -> impl Iterator<Item = &String> {
        let deleted = digest("null");
        self.bindings.values().chain(
            self.cursor
                .iter()
                .filter(move |(id, (_, hash))| {
                    !id.starts_with("key/") && !self.bindings.contains_key(*id) && *hash != deleted
                })
                .map(|(id, _)| id),
        )
    }

    /// Call on the isolated copy used for one sync attempt. Only an explicit
    /// import may bind new local records, even when this is the selected vault.
    pub fn prepare_catalog(
        &mut self,
        local: &Objects,
        reserved: &BTreeSet<String>,
        import: bool,
    ) -> Result<Objects> {
        let deleted = digest("null");
        for (id, (_, hash)) in &self.cursor {
            if id.starts_with("key/") || *hash == deleted {
                continue;
            }
            self.bindings
                .entry(id.clone())
                .or_insert_with(|| id.clone());
        }
        let mut outgoing = Names::new();
        for (remote, id) in &self.bindings {
            ensure!(
                !reserved.contains(id) && outgoing.insert(id.clone(), remote.clone()).is_none(),
                "Vault record already in use"
            );
        }
        if import {
            let mut occupied = self.bindings.keys().cloned().collect();
            for id in local.keys() {
                if reserved.contains(id) || outgoing.contains_key(id) {
                    continue;
                }
                let remote = reserve(id, &mut occupied);
                self.bindings.insert(remote.clone(), id.clone());
                outgoing.insert(id.clone(), remote);
            }
        }
        let mut records = self.files.clone();
        for (id, remote) in &outgoing {
            if let Some(value) = local.get(id) {
                records.insert(remote.clone(), translate(id, value.clone(), &outgoing)?);
            }
        }
        Ok(records)
    }

    /// Allocate aliases at commit time, after other concurrent vaults have
    /// applied their changes. Translate references only once the map is complete.
    pub fn localize_catalog(
        &mut self,
        pull: Objects,
        local: &Objects,
        reserved: &BTreeSet<String>,
    ) -> Result<Objects> {
        let mut occupied = reserved.clone();
        for id in self.bindings.values() {
            ensure!(occupied.insert(id.clone()), "Vault record already in use");
        }
        occupied.extend(local.keys().cloned());
        let deleted = digest("null");
        for (remote, (_, hash)) in &self.cursor {
            if remote.starts_with("key/") || self.bindings.contains_key(remote) || *hash == deleted
            {
                continue;
            }
            self.bindings
                .insert(remote.clone(), reserve(remote, &mut occupied));
        }
        let mut localized = Objects::new();
        for (remote, value) in pull {
            if remote.starts_with("key/") {
                if value.is_null() {
                    self.files.remove(&remote);
                } else {
                    self.files.insert(remote, value);
                }
                continue;
            }
            if value.is_null() && !self.bindings.contains_key(&remote) {
                continue;
            }
            let id = self.bindings.get(&remote).context("Unknown Vault record")?;
            localized.insert(id.clone(), translate(&remote, value, &self.bindings)?);
        }
        // A tombstone authenticates a past deletion. It cannot grant access
        // to an unrelated local record created later under the same name.
        self.bindings.retain(|remote, id| {
            self.cursor
                .get(remote)
                .is_none_or(|(_, hash)| *hash != deleted)
                || (local.contains_key(id) && !localized.get(id).is_some_and(Value::is_null))
        });
        Ok(localized)
    }
}

fn translate(id: &str, value: Value, names: &Names) -> Result<Value> {
    let Some(host_id) = id.strip_prefix("host/") else {
        return Ok(value);
    };
    if value.is_null() {
        return Ok(value);
    }
    let mut host: tero_core::Host = serde_json::from_value(value).ok().context("Invalid host")?;
    ensure!(host.id == host_id, "Invalid host ID");
    let replace = |kind: &str, name: &mut String| -> Result<()> {
        if !name.is_empty() {
            *name = names
                .get(&format!("{kind}/{name}"))
                .and_then(|mapped| mapped.strip_prefix(&format!("{kind}/")))
                .context("Папка, прокси или сервер перехода вне этого Vault / Folder, proxy or jump host outside this vault")?
                .to_owned();
        }
        Ok(())
    };
    replace("host", &mut host.id)?;
    replace("proxy", &mut host.proxy)?;
    replace("group", &mut host.group)?;
    for group in &mut host.extra_groups {
        replace("group", group)?;
    }
    for hop in &mut host.via {
        replace("host", hop)?;
    }
    Ok(serde_json::to_value(host)?)
}
