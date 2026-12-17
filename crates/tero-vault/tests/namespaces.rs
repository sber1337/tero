use anyhow::Result;
use serde_json::json;
use std::collections::BTreeSet;
use tero_core::{Catalog, Host};
use tero_vault::{Connection, Objects, apply, objects, random};

fn client() -> Connection {
    Connection {
        token: format!("my.{}", random()),
        ..Default::default()
    }
}

fn catalog(tag: &str) -> Catalog {
    let node = |id: &str| Host {
        id: id.into(),
        name: id.into(),
        addr: format!("{tag}-{id}.invalid"),
        port: 22,
        user: "test".into(),
        ..Default::default()
    };
    let mut jump = node("jump");
    jump.proxy = "edge".into();
    let mut target = node("db");
    target.group = "prod".into();
    target.extra_groups = vec!["eu".into()];
    target.via.push("jump".into());
    Catalog {
        hosts: vec![target, jump],
        groups: vec!["eu".into(), "prod".into()],
        proxies: [("edge".into(), format!("http://{tag}.invalid"))].into(),
        snippets: [("check".into(), tag.into())].into(),
        ..Default::default()
    }
}

#[test]
fn parallel_pulls_preserve_both_routes_and_roundtrip_original_names() -> Result<()> {
    let mut a = client();
    let mut b = client();
    let mut origin_a = a.clone();
    let mut origin_b = b.clone();
    let first = objects(&catalog("one"))?;
    let second = objects(&catalog("two"))?;
    let records_a = origin_a.merge(&first, vec![], None)?.upload;
    let records_b = origin_b.merge(&second, vec![], None)?.upload;
    let mut local = Catalog::default();
    let free = BTreeSet::new();
    // Both requests start with an empty catalog. The second commit must see
    // the names allocated during the first commit.
    let exports_a = a.prepare_catalog(&objects(&local)?, &free, false)?;
    let exports_b = b.prepare_catalog(&objects(&local)?, &free, false)?;
    let pull_a = a.merge(&exports_a, records_a.clone(), None)?.pull;
    let pull_b = b.merge(&exports_b, records_b.clone(), None)?.pull;
    let changes_a = a.localize_catalog(pull_a, &objects(&local)?, &free)?;
    apply(&mut local, changes_a)?;
    let reserved_a = a.local_keys().cloned().collect();
    let changes_b = b.localize_catalog(pull_b, &objects(&local)?, &reserved_a)?;
    apply(&mut local, changes_b)?;
    assert_eq!(local.hosts.len(), 4);
    assert_eq!(local.snippets["check"], "one");
    assert_eq!(local.snippets["check (2)"], "two");
    assert_eq!(local.host("db-2")?.group, "prod (2)");
    assert_eq!(local.host("db-2")?.extra_groups, ["eu (2)"]);
    assert_eq!(local.route("db")?[0].proxy, "http://one.invalid");
    assert_eq!(local.route("db-2")?[0].proxy, "http://two.invalid");
    assert_eq!(local.route("db-2")?[0].addr, "two-jump.invalid");

    let mut b: Connection = serde_json::from_value(serde_json::to_value(b)?)?;
    let reserved_b = b.local_keys().cloned().collect();
    let exports_a = a.prepare_catalog(&objects(&local)?, &reserved_b, false)?;
    let exports_b = b.prepare_catalog(&objects(&local)?, &reserved_a, false)?;
    assert_eq!(exports_a, first);
    assert_eq!(exports_b, second);
    assert!(a.merge(&exports_a, records_a, None)?.upload.is_empty());
    assert!(
        b.merge(&exports_b, records_b.clone(), None)?
            .upload
            .is_empty()
    );

    local.snippets.insert("check (2)".into(), "edited".into());
    let edits = b.prepare_catalog(&objects(&local)?, &reserved_a, false)?;
    assert_eq!(edits["snippet/check"], "edited");
    let update = b.merge(&edits, records_b.clone(), None)?.upload;
    assert_eq!(update.len(), 1);
    let mut snapshot = records_b;
    snapshot.retain(|record| record.id != update[0].id);
    snapshot.extend(update);
    let incoming = origin_b.merge(&second, snapshot.clone(), None)?.pull;
    assert_eq!(incoming["snippet/check"], "edited");
    let deleted = origin_b.merge(&Objects::new(), snapshot, None)?.upload;
    let changes = b.merge(&edits, deleted, None)?.pull;
    let changes = b.localize_catalog(changes, &objects(&local)?, &reserved_a)?;
    apply(&mut local, changes)?;
    assert_eq!(objects(&local)?, first);
    assert_eq!(a.prepare_catalog(&first, &reserved_b, false)?, first);
    Ok(())
}

#[test]
fn unassigned_and_foreign_records_never_enter_a_background_batch() -> Result<()> {
    let mut a = client();
    let mut b = client();
    let local = objects(&catalog("one"))?;
    let free = BTreeSet::new();
    assert!(a.prepare_catalog(&local, &free, false)?.is_empty());
    assert_eq!(a.prepare_catalog(&local, &free, true)?, local);
    a.paused = true;
    let reserved = a.local_keys().cloned().collect();
    let mut expanded = local.clone();
    expanded.insert("snippet/new".into(), json!("local"));
    assert_eq!(a.prepare_catalog(&expanded, &free, false)?, local);
    assert!(b.prepare_catalog(&expanded, &reserved, false)?.is_empty());
    assert_eq!(
        b.prepare_catalog(&expanded, &reserved, true)?,
        Objects::from([("snippet/new".into(), json!("local"))])
    );
    // Files use independent connection storage even when the file IDs match.
    a.files.insert("key/k".into(), json!({"name":"one"}));
    b.files.insert("key/k".into(), json!({"name":"two"}));
    let records = b.prepare_catalog(&expanded, &reserved, false)?;
    assert_eq!(records["key/k"]["name"], "two");
    assert_eq!(records.len(), 2);
    Ok(())
}

#[test]
fn cross_vault_references_do_not_silently_bind_to_a_local_proxy() -> Result<()> {
    let mut local = objects(&catalog("one"))?;
    let mut a = client();
    let reserved = BTreeSet::from(["proxy/edge".to_owned()]);
    assert!(a.prepare_catalog(&local, &reserved, true).is_err());
    let mut b = client();
    let mut origin = b.clone();
    local.remove("proxy/edge");
    let records = origin.merge(&local, vec![], None)?.upload;
    let incoming = b.merge(&Objects::new(), records, None)?.pull;
    assert!(
        b.localize_catalog(incoming, &objects(&catalog("two"))?, &reserved)
            .is_err()
    );
    Ok(())
}

#[test]
fn legacy_cursor_reserves_existing_records_and_background_sync_is_opt_in() -> Result<()> {
    let mut legacy: Connection = serde_json::from_value(json!({
        "device": "legacy", "token": format!("my.{}", random()), "url": "https://vault.invalid",
        "cursor": {"snippet/old": [1, ""], "key/file": [1, ""]}
    }))?;
    assert!(!legacy.background);
    assert!(!legacy.paused);
    assert_eq!(legacy.local_keys().collect::<Vec<_>>(), ["snippet/old"]);
    let all = Objects::from([
        ("snippet/old".into(), json!("one")),
        ("snippet/unassigned".into(), json!("two")),
    ]);
    assert_eq!(
        legacy.prepare_catalog(&all, &BTreeSet::new(), false)?.len(),
        1
    );
    let mut b = client();
    let mut origin = b.clone();
    let records = origin.merge(&all, vec![], None)?.upload;
    let incoming = b.merge(&Objects::new(), records, None)?.pull;
    let reserved = legacy.local_keys().cloned().collect();
    let pulled = b.localize_catalog(incoming, &Objects::new(), &reserved)?;
    assert_eq!(pulled["snippet/old (2)"], "one");
    Ok(())
}

#[test]
fn recreating_a_deleted_name_does_not_consent_to_another_upload() -> Result<()> {
    let mut device = client();
    let free = BTreeSet::new();
    let first = Objects::from([("snippet/check".into(), json!("old"))]);
    let records = device.prepare_catalog(&first, &free, true)?;
    let uploaded = device.merge(&records, vec![], None)?.upload;
    let deleted = device.merge(&Objects::new(), uploaded, None)?;
    // The local name was reused while the deletion was still in flight.
    let local = Objects::from([("snippet/check".into(), json!("new"))]);
    device.localize_catalog(deleted.pull, &local, &free)?;
    assert_eq!(device.local_keys().count(), 0);
    let records = device.prepare_catalog(&local, &free, false)?;
    assert!(records.is_empty());
    let no_change = device.merge(&records, deleted.upload.clone(), None)?;
    assert!(no_change.upload.is_empty());
    assert!(
        device
            .localize_catalog(no_change.pull, &local, &free)?
            .is_empty()
    );
    let records = device.prepare_catalog(&local, &free, true)?;
    assert_eq!(records, local);
    let update = device.merge(&records, deleted.upload, None)?;
    assert_eq!(update.upload[0].revision, 3);
    Ok(())
}
