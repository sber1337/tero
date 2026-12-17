//! A portable catalog snapshot. Never restore logins, role bindings or running jobs.
use crate::{
    api::{Server, database, field},
    rooms,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tero_protocol::{digest, now};
use tero_vault::{open, seal};
use tokio_postgres::Transaction;

const DOMAIN: &str = "tero/catalog-backup/v1";
const MAX: usize = 15 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
struct Catalog {
    at: i64,
    hosts: Vec<Host>,
    commands: Option<String>,
    records: Vec<Personal>,
}
#[derive(Serialize, Deserialize)]
struct Host {
    id: String,
    label: String,
    folder: String,
    secret: String,
    monitor: Value,
}
#[derive(Serialize, Deserialize)]
struct Personal {
    member: String,
    id: String,
    revision: i64,
    body: String,
}
async fn snapshot(tx: &Transaction<'_>) -> Result<Catalog> {
    let bytes: i64 = tx
        .query_one(
            "SELECT (
        coalesce((SELECT sum(pg_column_size(h)) FROM hosts h),0) +
        coalesce((SELECT sum(pg_column_size(r)) FROM records r),0) +
        coalesce((SELECT length(body) FROM settings WHERE id='commands'),0)
    )::bigint",
            &[],
        )
        .await?
        .get(0);
    ensure!(bytes <= MAX as i64, "Use PostgreSQL backup");
    let hosts = tx
        .query(
            "SELECT id,label,folder,secret,monitor FROM hosts ORDER BY id",
            &[],
        )
        .await?
        .iter()
        .map(|r| Host {
            id: r.get(0),
            label: r.get(1),
            folder: r.get(2),
            secret: r.get(3),
            monitor: r.get(4),
        })
        .collect();
    let commands = tx
        .query_opt("SELECT body FROM settings WHERE id='commands'", &[])
        .await?
        .map(|r| r.get(0));
    let records=tx.query("SELECT r.member,r.id,r.revision,r.body FROM records r JOIN access_keys k ON k.id=r.member WHERE NOT k.revoked AND k.rights->>'role'='Personal' ORDER BY r.member,r.id",&[]).await?
        .iter().map(|r|Personal{member:r.get(0),id:r.get(1),revision:r.get(2),body:r.get(3)}).collect();
    Ok(Catalog {
        at: 0,
        hosts,
        commands,
        records,
    })
}
impl Server {
    pub(crate) async fn catalog_backup(
        &self,
        actor: &str,
        op: &str,
        input: &Value,
    ) -> Result<Value> {
        let mut db = database().await?;
        let tx = db
            .build_transaction()
            .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
            .start()
            .await?;
        if op == "restore" {
            tx.batch_execute("SET LOCAL lock_timeout='3s'; LOCK TABLE hosts,settings,records,access_keys IN SHARE ROW EXCLUSIVE MODE").await?;
        }
        let mut current = snapshot(&tx).await?;
        if op == "backup" {
            current.at = now();
            let file = seal(&self.master, DOMAIN, &serde_json::to_vec(&current)?)?;
            ensure!(file.len() <= MAX, "Use PostgreSQL backup");
            tx.commit().await?;
            self.audit(actor, op, "catalog").await?;
            return Ok(json!({"file":file}));
        }
        let file = field(input, "file")?;
        ensure!(file.len() <= MAX, "Size");
        let archive: Catalog = serde_json::from_slice(&open(&self.master, DOMAIN, file)?)?;
        // A preview applies to exactly this file and the observed catalog revision.
        let proof = digest(serde_json::to_vec(&(actor, digest(file), &current))?);
        if op == "preview" {
            return Ok(json!({"at":archive.at,"hosts":archive.hosts.len(),
                "records":archive.records.len(),"commands":archive.commands.is_some(),"proof":proof}));
        }
        ensure!(op == "restore" && input["confirm"] == proof, "Conflict");
        ensure!(
            tx.query_opt(
                "SELECT 1 FROM incidents WHERE state IN ('running','diagnosing') LIMIT 1",
                &[]
            )
            .await?
            .is_none(),
            "Recovery in progress"
        );
        for h in &archive.hosts {
            let mut monitor = h.monitor.clone();
            monitor["enabled"] = Value::Bool(false);
            tx.execute(
                "INSERT INTO hosts(id,label,folder,secret,monitor) VALUES($1,$2,$3,$4,$5)
                ON CONFLICT(id) DO UPDATE SET label=$2,folder=$3,secret=$4,monitor=$5",
                &[&h.id, &h.label, &h.folder, &h.secret, &monitor],
            )
            .await?;
            tx.execute("DELETE FROM checks WHERE host=$1", &[&h.id])
                .await?;
            tx.execute("DELETE FROM sources WHERE host=$1", &[&h.id])
                .await?;
            tx.execute("UPDATE incidents SET state='manual' WHERE host=$1 AND state IN ('new','pending','approved')",&[&h.id]).await?;
        }
        if let Some(body) = archive.commands {
            tx.execute("INSERT INTO settings(id,body) VALUES('commands',$1) ON CONFLICT(id) DO UPDATE SET body=$1",&[&body]).await?;
        }
        // The personal AEAD includes the revision. Replacing a newer record would
        // invalidate device cursors, so only recover rows missing from this account.
        let mut restored = 0;
        for r in archive.records {
            restored+=tx.execute("INSERT INTO records(member,id,revision,body) SELECT $1,$2,$3,$4
                WHERE EXISTS(SELECT 1 FROM access_keys WHERE id=$1 AND NOT revoked AND rights->>'role'='Personal')
                ON CONFLICT DO NOTHING",&[&r.member,&r.id,&r.revision,&r.body]).await?;
        }
        tx.execute(
            "INSERT INTO activity(at,actor,action,resource) VALUES($1,$2,'restore','catalog')",
            &[&now(), &actor],
        )
        .await?;
        let mut rooms = self.rooms.lock().await;
        tx.commit().await?;
        rooms.clear();
        drop(rooms);
        self.access_updates.send_replace(());
        let _ = self.changes.send(rooms::Change::Team);
        Ok(json!({"restored":restored}))
    }
}
