//! Integration fixture for admin/integration.cjs. Only uses its ephemeral loopback API.
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use tero_protocol::Record;
use tero_vault::{Connection, Objects};

async fn read(c: &Connection) -> Result<Vec<Record>> {
    Ok(serde_json::from_value(
        c.request("records", Some(json!([]))).await?,
    )?)
}
async fn publish(c: &mut Connection, value: &Objects) -> Result<()> {
    let records = read(c).await?;
    let changes = c.merge(value, records, None)?;
    ensure!(
        changes.upload.len() == 1 && changes.conflicts.is_empty(),
        "Unexpected change set"
    );
    c.request("records", Some(serde_json::to_value(changes.upload)?))
        .await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut a = Connection {
        url: format!(
            "http://127.0.0.1:{}",
            std::env::var("TERO_TEST_API_PORT")?.parse::<u16>()?
        ),
        token: std::env::var("TERO_TEST_MY_KEY")?,
        device: "one".into(),
        ..Default::default()
    };
    let mut b = a.clone();
    b.device = "two".into();
    let id = "snippet/test";
    let doc = |s: &str| Objects::from([(id.into(), Value::String(s.into()))]);
    publish(&mut a, &doc("original")).await?;
    let records = read(&b).await?;
    ensure!(
        !records[0].data.contains("original") && records[0].id != id,
        "Plaintext record"
    );
    ensure!(
        b.merge(&Objects::new(), records, None)?.pull == doc("original"),
        "Initial sync"
    );
    publish(&mut a, &doc("updated")).await?;
    let remote = read(&b).await?;
    let mut corrupt = remote.clone();
    corrupt[0].revision += 1;
    ensure!(
        b.merge(&doc("offline"), corrupt, None).is_err(),
        "Invalid revision"
    );
    let conflict = b.merge(&doc("offline"), remote.clone(), None)?;
    ensure!(
        conflict.conflicts == [id] && conflict.upload.is_empty(),
        "Offline conflict"
    );
    let chosen = b.merge(&doc("offline"), remote, Some((id, true)))?;
    b.request("records", Some(serde_json::to_value(chosen.upload)?))
        .await?;
    let after = read(&a).await?;
    ensure!(
        a.merge(&doc("updated"), after, None)?.pull == doc("offline"),
        "Local resolution"
    );
    // Both clients read revision 3. Commit one upload and try to submit the
    // stale edit as the second row in a batch that also creates a new object.
    let mut pending = b.clone();
    let mut edits = doc("competing");
    edits.insert("group/staged".into(), true.into());
    let batch = pending.merge(&edits, read(&b).await?, None)?.upload;
    ensure!(batch.len() == 2 && batch[0].revision == 1, "Staged batch");
    publish(&mut a, &doc("committed")).await?;
    let collision = pending
        .request("records", Some(serde_json::to_value(batch)?))
        .await;
    ensure!(
        collision.is_err_and(|e| e.to_string() == "Vault HTTP 409"),
        "Expected conflicting revision"
    );
    let latest = read(&b).await?;
    ensure!(latest.len() == 1, "Partial commit");
    let local = doc("competing");
    ensure!(
        b.merge(&local, latest.clone(), None)?.conflicts == [id],
        "Concurrent update"
    );
    ensure!(
        b.merge(&local, latest, Some((id, false)))?.pull == doc("committed"),
        "Remote resolution"
    );
    publish(&mut a, &Objects::new()).await?;
    let deleted = read(&b).await?;
    let delta = b.merge(&doc("committed"), deleted.clone(), None)?;
    ensure!(
        delta.pull.get(id) == Some(&Value::Null) && delta.upload.is_empty(),
        "Delete propagation"
    );
    let settled = b.merge(&Objects::new(), deleted, None)?;
    ensure!(
        settled.pull.is_empty() && settled.upload.is_empty() && settled.conflicts.is_empty(),
        "Deleted object resurrected"
    );
    println!("Two concurrent writes, batch rollback, remote resolution and deletion OK");
    Ok(())
}
