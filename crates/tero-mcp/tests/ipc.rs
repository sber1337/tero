use serde_json::json;
use tero_mcp::{invoke, listen};
use tokio::time::{Duration, sleep, timeout};
use uuid::Uuid;
#[tokio::test]
async fn local_grants_are_isolated() {
    let secret = Uuid::new_v4().simple().to_string();
    let (tx, mut rx) = tokio::sync::mpsc::channel(2);
    let task = tokio::spawn(listen(secret.clone(), tx));
    sleep(Duration::from_millis(100)).await;
    assert!(invoke("wrong", "servers.list", json!({})).await.is_err());
    let token = secret.clone();
    let request =
        tokio::spawn(async move { invoke(&token, "ssh.execute", json!({"host":"unknown"})).await });
    let req = timeout(Duration::from_secs(3), rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(req.tool, "ssh.execute");
    assert_eq!(req.args["host"], "unknown");
    req.reject();
    assert_eq!(request.await.unwrap().unwrap()["error"], "Denied");
    task.abort();
    let _ = task.await;
    assert!(invoke(&secret, "servers.list", json!({})).await.is_err());
}
