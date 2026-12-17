use anyhow::Result;
use serde_json::{Value, json};
use tero_core::{Catalog, Grant, Host};
use tero_vault::{Connection, Objects, apply, objects, random};

fn client() -> Connection {
    Connection {
        token: format!("my.{}", random()),
        ..Default::default()
    }
}

fn host(id: &str) -> Host {
    Host {
        id: id.into(),
        name: id.into(),
        addr: format!("{id}.invalid"),
        user: "test".into(),
        port: 22,
        watch: true,
        setup: "local".into(),
        recent: 1,
        ..Default::default()
    }
}

#[test]
fn malformed_snapshot_cannot_advance_part_of_the_cursor() -> Result<()> {
    let mut origin = client();
    let mut peer = origin.clone();
    let base = Objects::from([
        ("snippet/a".into(), json!("first")),
        ("snippet/b".into(), json!("second")),
    ]);
    let records = origin.merge(&base, vec![], None)?.upload;
    peer.merge(&Objects::new(), records.clone(), None)?;
    let checkpoint = peer.cursor.clone();
    let mut local = base;
    local.insert("snippet/a".into(), json!("edited"));
    // The second row is missing after an earlier row has staged an upload.
    assert!(peer.merge(&local, vec![records[0].clone()], None).is_err());
    assert_eq!(peer.cursor, checkpoint);
    let mut duplicate = records.clone();
    duplicate.push(records[0].clone());
    assert!(peer.merge(&local, duplicate, None).is_err());
    assert_eq!(peer.cursor, checkpoint);
    let retry = peer.merge(&local, records, None)?;
    assert_eq!(retry.upload.len(), 1);
    assert_eq!(retry.upload[0].revision, 2);
    Ok(())
}

#[test]
fn same_revision_cannot_be_substituted_even_with_valid_encryption() -> Result<()> {
    let mut a = client();
    let mut b = a.clone();
    let version = |s: &str| Objects::from([("snippet/test".into(), json!(s))]);
    let original = a.merge(&version("one"), vec![], None)?.upload;
    let competing = b.merge(&version("two"), vec![], None)?.upload;
    assert!(a.merge(&version("one"), competing, None).is_err());
    assert!(
        client()
            .merge(&Objects::new(), original.clone(), None)
            .is_err()
    );
    let mut tampered = original.clone();
    tampered[0].revision += 1;
    assert!(a.merge(&version("one"), tampered, None).is_err());
    assert!(a.merge(&version("one"), original, None)?.upload.is_empty());
    Ok(())
}

#[test]
fn key_passphrases_stay_local_and_synced_passwords_survive_reexport() -> Result<()> {
    let mut h = host("node");
    h.key = "local-file".into();
    h.secret = random();
    let mut c = Catalog {
        hosts: vec![h.clone()],
        local_platform: json!({"chat": random()}),
        ..Default::default()
    };
    let mut incoming = objects(&c)?;
    assert_eq!(incoming.len(), 1);
    let item = incoming.get_mut("host/node").unwrap();
    assert_eq!(item["key"], "");
    assert!(item["secret"] == "");
    assert_eq!(item["setup"], "");
    assert_eq!(item["recent"], 0);
    assert_eq!(item["watch"], false);
    item["name"] = json!("renamed");
    apply(&mut c, incoming.clone())?;
    assert!(c.hosts[0].secret == h.secret && c.hosts[0].key == h.key);
    assert!(c.hosts[0].watch);
    incoming.get_mut("host/node").unwrap()["secret"] = json!(random());
    apply(&mut c, incoming.clone())?;
    assert!(c.hosts[0].key.is_empty());
    assert!(objects(&c)? == incoming);
    Ok(())
}

#[test]
fn routes_invalidate_only_affected_grants_and_background_tasks() -> Result<()> {
    let mut jump = host("jump");
    jump.proxy = "edge".into();
    let mut target = host("target");
    target.via.push("jump".into());
    let mut c = Catalog {
        hosts: vec![jump, target, host("safe")],
        proxies: [("edge".into(), "http://one.invalid".into())].into(),
        agents: [(
            "local".into(),
            Grant {
                hosts: vec!["jump".into(), "target".into(), "safe".into()],
                ..Default::default()
            },
        )]
        .into(),
        ..Default::default()
    };
    let mut changed = host("jump");
    changed.addr = "changed.invalid".into();
    changed.proxy = "edge".into();
    for (key, value) in [
        ("proxy/edge", json!("http://two.invalid")),
        ("host/jump", json!(changed)),
        ("host/jump", Value::Null),
    ] {
        let mut copy = c.clone();
        apply(&mut copy, [(key.into(), value)].into())?;
        assert_eq!(copy.agents["local"].hosts, ["safe"]);
        assert!(!copy.host("target")?.watch);
        assert_eq!(copy.host("target")?.setup, "local");
        assert!(copy.host("safe")?.watch);
    }
    let mut renamed = c.host("jump")?.clone();
    renamed.name = "same endpoint".into();
    apply(&mut c, [("host/jump".into(), json!(renamed))].into())?;
    assert_eq!(c.agents["local"].hosts.len(), 3);
    assert!(c.host("target")?.watch);
    Ok(())
}

#[test]
fn failed_import_keeps_the_catalog_and_does_not_quote_decrypted_data() {
    let mut c = Catalog {
        hosts: vec![host("a"), host("b")],
        ..Default::default()
    };
    let secret = random();
    let changes = Objects::from([
        ("host/a".into(), Value::Null),
        ("host/b".into(), json!({"port": secret})),
    ]);
    let error = apply(&mut c, changes).unwrap_err();
    assert!(!format!("{error:#}").contains(&secret));
    assert_eq!(c.hosts.len(), 2);
}
