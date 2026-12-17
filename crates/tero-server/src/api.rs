use crate::{rooms, worker};
use anyhow::{Context, Result, bail, ensure};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::{env, sync::Arc};
use tero_policy::Grant;
use tero_protocol::{API, Record, digest, id, now};
use tero_vault::{open, random, seal};
use tokio_postgres::{Client, NoTls};
use totp_rs::{Algorithm, Secret, TOTP};
pub type App = Arc<Server>;
pub struct Server {
    pub changes: tokio::sync::broadcast::Sender<rooms::Change>,
    pub access_updates: tokio::sync::watch::Sender<()>,
    pub db: Client,
    pub master: String,
    pub rooms: rooms::Rooms,
}
pub struct Member {
    pub id: String,
    pub grant: Grant,
}
pub async fn database() -> Result<Client> {
    use native_tls::{Certificate, TlsConnector};
    use postgres_native_tls::MakeTlsConnector;
    use tokio_postgres::config::SslMode;
    let mut config = env::var("DATABASE_URL")?.parse::<tokio_postgres::Config>()?;
    let ca = env::var_os("TERO_DB_CA");
    if ca.is_some() || config.get_ssl_mode() == SslMode::Require {
        let mut builder = TlsConnector::builder();
        if let Some(path) = ca {
            let pem = tokio::fs::read(path).await.context("Read TERO_DB_CA")?;
            builder
                .disable_built_in_roots(true)
                .add_root_certificate(Certificate::from_pem(&pem)?);
        }
        config.ssl_mode(SslMode::Require);
        let (db, conn) = config
            .connect(MakeTlsConnector::new(builder.build()?))
            .await?;
        watch_connection(conn);
        Ok(db)
    } else {
        let (db, conn) = config.connect(NoTls).await?;
        watch_connection(conn);
        Ok(db)
    }
}
fn watch_connection(
    conn: impl Future<Output = Result<(), tokio_postgres::Error>> + Send + 'static,
) {
    tokio::spawn(async move {
        if conn.await.is_err() {
            eprintln!("Database connection closed");
            std::process::exit(1)
        }
    });
}
fn otp(key: &str, code: &str) -> Result<i64> {
    let t = TOTP::new(
        Algorithm::SHA1,
        6,
        0,
        30,
        Secret::Encoded(key.into()).to_bytes()?,
    )?;
    let at = now();
    ensure!(t.check(code, at as u64), "Invalid OTP");
    Ok(at / 30)
}
pub fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .filter(|s| !s.is_empty())
        .context("Missing field")
}
impl Server {
    pub async fn telegram_admin_active(&self, config: &Value) -> Result<bool> {
        let Some(id) = config["admin"].as_str() else {
            return Ok(false);
        };
        let Some(row) = self
            .db
            .query_opt(
                "SELECT rights FROM access_keys WHERE id=$1 AND NOT revoked",
                &[&id],
            )
            .await?
        else {
            return Ok(false);
        };
        let grant: Grant = serde_json::from_value(row.get(0))?;
        Ok(grant.active_admin(now()))
    }

    pub async fn audit(&self, actor: &str, op: &str, resource: &str) -> Result<()> {
        self.db
            .execute(
                "INSERT INTO activity(at,actor,action,resource) VALUES($1,$2,$3,$4)",
                &[&now(), &actor, &op, &resource],
            )
            .await?;
        Ok(())
    }
    pub async fn get(&self, key: &str) -> Result<Value> {
        let Some(row) = self
            .db
            .query_opt("SELECT body FROM settings WHERE id=$1", &[&key])
            .await?
        else {
            return Ok(Value::Null);
        };
        Ok(serde_json::from_slice(&open(
            &self.master,
            key,
            row.get(0),
        )?)?)
    }
    pub async fn put(&self, key: &str, value: &Value) -> Result<()> {
        let enc = seal(&self.master, key, &serde_json::to_vec(value)?)?;
        self.db.execute("INSERT INTO settings VALUES($1,$2) ON CONFLICT(id) DO UPDATE SET body=excluded.body",&[&key,&enc]).await?;
        Ok(())
    }
    pub async fn host(&self, key: &str) -> Result<tero_gateway::Server> {
        let row = self
            .db
            .query_one("SELECT secret FROM hosts WHERE id=$1", &[&key])
            .await?;
        Ok(serde_json::from_slice(&open(
            &self.master,
            &format!("host/{key}"),
            row.get(0),
        )?)?)
    }
    pub async fn auth(&self, headers: &HeaderMap) -> Result<Member> {
        let token = headers
            .get("authorization")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .context("Bearer")?;
        let dev = headers
            .get("x-tero-device")
            .and_then(|h| h.to_str().ok())
            .context("device")?;
        ensure!(tero_recovery::valid(dev), "Device");
        // A permanent admin key must be exchanged for a session, even without TOTP.
        let row = self
            .db
            .query_one(
                "SELECT id,rights FROM access_keys WHERE NOT revoked AND
            ((token=$1 AND otp='' AND rights->>'role' NOT IN ('Owner','Admin')) OR
            id IN(SELECT member FROM sessions WHERE token=$1 AND expires>$2))",
                &[&digest(token), &now()],
            )
            .await?;
        let id: String = row.get(0);
        let grant: Grant = serde_json::from_value(row.get(1))?;
        ensure!(grant.active_at(now()), "Expired");
        let cap = i64::from(grant.devices);
        let updated = self
            .db
            .execute(
                "UPDATE devices SET seen=$3 WHERE member=$1 AND device=$2 AND NOT blocked",
                &[&id, &dev, &now()],
            )
            .await?;
        if updated == 0 {
            let mut db = database().await?;
            let tx = db.transaction().await?;
            tx.query_one(
                "SELECT id FROM access_keys WHERE id=$1 AND NOT revoked FOR UPDATE",
                &[&id],
            )
            .await?;
            // Catalog and overview are fetched concurrently on first sign-in.
            if let Some(row) = tx
                .query_opt(
                    "SELECT blocked FROM devices WHERE member=$1 AND device=$2",
                    &[&id, &dev],
                )
                .await?
            {
                ensure!(!row.get::<_, bool>(0), "Blocked");
                tx.commit().await?;
                return Ok(Member { id, grant });
            }
            let count: i64 = tx
                .query_one(
                    "SELECT count(*) FROM devices WHERE member=$1 AND NOT blocked",
                    &[&id],
                )
                .await?
                .get(0);
            ensure!(cap == 0 || count < cap, "Device limit");
            tx.execute(
                "INSERT INTO devices(member,device,seen) VALUES($1,$2,$3)",
                &[&id, &dev, &now()],
            )
            .await?;
            tx.commit().await?;
        }
        Ok(Member { id, grant })
    }
    pub async fn permits(&self, m: &Member, host: &str, right: &str) -> bool {
        if host == "personal" {
            return m.grant.permits("personal", "", right);
        }
        match self
            .db
            .query_opt("SELECT folder FROM hosts WHERE id=$1", &[&host])
            .await
        {
            Ok(Some(r)) => m.grant.permits(host, r.get(0), right),
            _ => false,
        }
    }
    async fn login(&self, v: Value) -> Result<Value> {
        let hash = digest(field(&v, "key")?);
        let mut db = database().await?;
        let tx = db.transaction().await?;
        // Serialize enrollment with session creation. An old password-only login
        // cannot create a fresh session after the second factor has been enabled.
        let row=tx.query_one("SELECT id,otp,rights,key_only FROM access_keys WHERE token=$1 AND NOT revoked FOR UPDATE",&[&hash]).await?;
        let member: String = row.get(0);
        let grant: Grant = serde_json::from_value(row.get(2))?;
        ensure!(grant.active_admin(now()), "Admin key");
        let encrypted: &str = row.get(1);
        if encrypted.is_empty() {
            ensure!(row.get::<_, bool>(3), "Missing OTP");
        } else {
            let code = field(&v, "code").context("Code required")?;
            let secret = String::from_utf8(open(&self.master, &member, encrypted)?)?;
            let step = otp(&secret, code)?;
            ensure!(
                tx.execute(
                    "UPDATE access_keys SET last_step=$2 WHERE id=$1 AND last_step<$2",
                    &[&member, &step]
                )
                .await?
                    == 1,
                "Replay"
            );
        }
        let token = random();
        tx.execute("DELETE FROM sessions WHERE expires<=$1", &[&now()])
            .await?;
        tx.execute(
            "INSERT INTO sessions VALUES($1,$2,$3)",
            &[&digest(&token), &member, &(now() + 3600)],
        )
        .await?;
        tx.commit().await?;
        self.audit(&member, "login", "admin").await?;
        Ok(json!({"token":token}))
    }
    async fn enable_totp(&self, id: &str, v: &Value, headers: &HeaderMap) -> Result<Value> {
        let secret = field(v, "secret")?;
        ensure!(secret.len() == 32, "Invalid OTP secret");
        let step = otp(secret, field(v, "code")?)?;
        let enc = seal(&self.master, id, secret.as_bytes())?;
        let mut db = database().await?;
        let tx = db.transaction().await?;
        let enabled = tx.execute(
            "UPDATE access_keys SET otp=$2,last_step=$3,key_only=false WHERE id=$1 AND key_only AND otp='' AND NOT revoked AND token=$4",
            &[&id, &enc, &step, &digest(field(v,"key")?)],
        ).await?;
        ensure!(enabled == 1, "Cannot enable OTP");
        let current = headers["authorization"]
            .to_str()?
            .strip_prefix("Bearer ")
            .context("Bearer")?;
        tx.execute(
            "DELETE FROM sessions WHERE member=$1 AND token<>$2",
            &[&id, &digest(current)],
        )
        .await?;
        tx.commit().await?;
        self.access_updates.send_replace(());
        self.audit(id, "enable-totp", "admin").await?;
        Ok(json!({"ok":true}))
    }
    async fn sync(&self, m: &Member, v: Value) -> Result<Value> {
        ensure!(m.grant.role == "Personal", "Personal key");
        let items: Vec<Record> = serde_json::from_value(v)?;
        ensure!(items.len() <= 2048, "Batch");
        if !items.is_empty() {
            let mut db = database().await?;
            let tx = db.transaction().await?;
            for r in items {
                ensure!(
                    r.id.len() == 43 && r.data.len() <= 1048576 && r.revision > 0,
                    "Record"
                );
                let n = if r.revision == 1 {
                    tx.execute(
                        "INSERT INTO records VALUES($1,$2,1,$3) ON CONFLICT DO NOTHING",
                        &[&m.id, &r.id, &r.data],
                    )
                    .await?
                } else {
                    tx.execute("UPDATE records SET revision=$3,body=$4 WHERE member=$1 AND id=$2 AND revision=$3::bigint-1",&[&m.id,&r.id,&r.revision,&r.data]).await?
                };
                ensure!(n == 1, "Conflict")
            }
            tx.commit().await?;
            let _ = self.changes.send(rooms::Change::Member(m.id.clone()));
        }
        let rows = self
            .db
            .query(
                "SELECT id,revision,body FROM records WHERE member=$1",
                &[&m.id],
            )
            .await?;
        Ok(serde_json::to_value(
            rows.iter()
                .map(|r| Record {
                    id: r.get(0),
                    revision: r.get(1),
                    data: r.get(2),
                })
                .collect::<Vec<_>>(),
        )?)
    }
    async fn api(&self, m: Member, op: &str, v: Value, headers: &HeaderMap) -> Result<Value> {
        let admin = m.grant.admin();
        match op {
            "records" => return self.sync(&m, v).await,
            "catalog" => {
                let mut hosts = vec![];
                for r in self
                    .db
                    .query(
                        "SELECT h.id,h.label,h.folder,h.monitor,c.previous FROM hosts h LEFT JOIN checks c ON h.id=c.host ORDER BY h.label",
                        &[],
                    )
                    .await?
                {
                    let id: &str = r.get(0);
                    let folder: &str = r.get(2);
                    let rights: Vec<_> = ["ssh", "view", "share", "control", "logs", "ai", "run","monitor"]
                        .into_iter()
                        .filter(|s| m.grant.permits(id, folder, s))
                        .collect();
                    if !rights.is_empty() {
                        let health=if rights.contains(&"monitor") {
                            let previous=r.get::<_,Option<Value>>(4).unwrap_or_default();
                            let sample=&previous["sample"];
                            json!({"at":previous["at"],"alarms":previous["alarms"],"cpu":sample["cpu"],"ram":sample["ram"],"disk":sample["disk"],"uptime":sample["uptime"]})
                        } else {Value::Null};
                        hosts.push(json!({"id":id,"name":r.get::<_,&str>(1),"group":folder,"rights":rights,"health":health,"monitor":if admin{r.get(3)}else{Value::Null}}))
                    }
                }
                let mut members = vec![];
                if m.grant.role != "Personal" {
                    for r in self.db.query("SELECT id,label,rights,revoked,EXISTS(SELECT 1 FROM devices WHERE member=k.id AND seen>$1 AND NOT blocked) FROM access_keys k WHERE rights->>'role'<>'Personal' OR $2",&[&(now()-60),&admin]).await?{
                        let grant: Grant = serde_json::from_value(r.get(2))?;
                        let revoked: bool = r.get(3);
                        let active = !revoked && grant.active_at(now());
                        if admin || active {
                            members.push(json!({"id":r.get::<_,&str>(0),"name":r.get::<_,&str>(1),"rights":if admin{r.get(2)}else{Value::Null},"revoked":revoked,"online":active && r.get::<_,bool>(4)}))
                        }
                    }
                }
                let can_run = admin
                    || hosts.iter().any(|h| {
                        h["rights"]
                            .as_array()
                            .is_some_and(|r| r.iter().any(|k| k == "run"))
                    });
                return Ok(
                    json!({"member":m.id,"role":m.grant.role,"hosts":hosts,"members":members,"rooms":rooms::list(self,&m,&hosts).await,
                    "commands":if can_run{self.get("commands").await?}else{Value::Null}}),
                );
            }
            "logs" => return worker::search(self, &m, &v).await,
            "agent" => {
                let host = field(&v, "host")?;
                let action: tero_ai::Action = serde_json::from_value(v["action"].clone())?;
                // Resolve the folder and the credentials from one host revision.
                let row = self
                    .db
                    .query_one("SELECT folder,secret FROM hosts WHERE id=$1", &[&host])
                    .await?;
                let folder: &str = row.get(0);
                let secret: &str = row.get(1);
                ensure!(
                    m.grant.permits_agent(host, folder, &action.operation),
                    "Denied"
                );
                let cmd = match action.operation.as_str() {
                    "metrics" => tero_monitor::PROBE.into(),
                    "logs" if !action.value.starts_with("file:") => {
                        tero_logs::command(&action.value, 0, 0)?
                    }
                    "exec" if action.value.len() <= 16384 => action.value,
                    _ => bail!("Denied"),
                };
                let target: tero_gateway::Server =
                    serde_json::from_slice(&open(&self.master, &format!("host/{host}"), secret)?)?;
                let link = target.connect().await?;
                // Access or the host can change during the SSH handshake.
                let current = self.auth(headers).await?;
                ensure!(
                    current.id == m.id
                        && current.grant.permits_agent(host, folder, &action.operation)
                        && self
                            .db
                            .query_opt(
                                "SELECT 1 FROM hosts WHERE id=$1 AND folder=$2 AND secret=$3",
                                &[&host, &folder, &secret]
                            )
                            .await?
                            .is_some(),
                    "Denied"
                );
                self.audit(&m.id, &format!("ai/{}", action.operation), host)
                    .await?;
                let out = link.exec(&cmd, 25).await?;
                return Ok(
                    json!({"output":tero_ai::redact(&out).chars().take(12000).collect::<String>()}),
                );
            }
            _ if !admin => bail!("Admin required"),
            "backup" | "preview" | "restore" => {
                ensure!(m.grant.role == "Owner", "Owner required");
                return self.catalog_backup(&m.id, op, &v).await;
            }
            "enable-totp" => return self.enable_totp(&m.id, &v, headers).await,
            "overview" => {
                let mut result = json!({});
                result["key_only"] = self
                    .db
                    .query_one(
                        "SELECT key_only AND otp='' FROM access_keys WHERE id=$1",
                        &[&m.id],
                    )
                    .await?
                    .get::<_, bool>(0)
                    .into();
                for (name, query) in [
                    (
                        "audit",
                        "SELECT to_jsonb(a) FROM activity a ORDER BY id DESC LIMIT 300",
                    ),
                    (
                        "devices",
                        "SELECT to_jsonb(d) FROM devices d ORDER BY seen DESC LIMIT 500",
                    ),
                    (
                        "incidents",
                        "SELECT to_jsonb(i) - 'telegram_ref' FROM incidents i ORDER BY at DESC LIMIT 300",
                    ),
                ] {
                    result[name] = Value::Array(
                        self.db
                            .query(query, &[])
                            .await?
                            .iter()
                            .map(|r| r.get(0))
                            .collect(),
                    )
                }
                result["policy"] = self.get("policy").await?;
                result["ai"] = self.get("ai").await?;
                if result["ai"].is_object() {
                    result["ai"]["key"] = Value::Null
                }
                let bot = self.get("telegram").await?;
                result["telegram"] = if self.telegram_admin_active(&bot).await? {
                    bot["user"].clone()
                } else {
                    Value::Null
                };
                return Ok(result);
            }
            "key" => {
                let grant: Grant = serde_json::from_value(v["grant"].clone())?;
                ensure!(
                    matches!(
                        grant.role.as_str(),
                        "Admin" | "Operator" | "Viewer" | "Custom" | "Personal"
                    ) && (!grant.admin() || m.grant.role == "Owner")
                        && grant.active_at(now()),
                    "Role"
                );
                let id = id();
                let mut token = random();
                let mut secret = String::new();
                let mut otp_box = String::new();
                if grant.role == "Personal" {
                    token = field(&v, "auth")?.into();
                    ensure!(token.len() == 43, "Auth")
                }
                let key_only = grant.admin() && v["key_only"] == true;
                if grant.admin() && !key_only {
                    secret = Secret::generate_secret().to_encoded().to_string();
                    otp_box = seal(&self.master, &id, secret.as_bytes())?
                }
                self.db
                    .execute(
                        "INSERT INTO access_keys(id,label,token,rights,otp,key_only) VALUES($1,$2,$3,$4,$5,$6)",
                        &[
                            &id,
                            &field(&v, "name")?,
                            &digest(&token),
                            &v["grant"],
                            &otp_box,
                            &key_only,
                        ],
                    )
                    .await?;
                self.audit(&m.id, op, &id).await?;
                return Ok(
                    json!({"id":id,"key":if grant.role=="Personal"{""}else{&token},"secret":secret}),
                );
            }
            "revoke" | "block" => {
                let id = field(&v, "id")?;
                ensure!(
                    id != "owner" || op == "block" && m.grant.role == "Owner",
                    "Owner"
                );
                if op == "block" {
                    self.db.execute("UPDATE devices SET blocked=true WHERE member=$1 AND device=$2 AND (member<>'owner' OR $3)",&[&id,&field(&v,"device")?,&(m.grant.role=="Owner")]).await?;
                } else {
                    self.db
                        .execute("UPDATE access_keys SET revoked=true WHERE id=$1", &[&id])
                        .await?;
                    rooms::revoke(&self.rooms, id).await;
                }
                self.access_updates.send_replace(());
            }
            "host" => {
                let id = field(&v, "id")?;
                ensure!(tero_recovery::valid(id) && id != "personal", "ID");
                let credentials: tero_gateway::Server = serde_json::from_value(v["ssh"].clone())?;
                credentials.validate()?;
                let body = seal(
                    &self.master,
                    &format!("host/{id}"),
                    &serde_json::to_vec(&credentials)?,
                )?;
                let monitor = &v["monitor"];
                ensure!(
                    monitor.is_object() && monitor.to_string().len() < 8192,
                    "Monitor"
                );
                self.db.execute("INSERT INTO hosts VALUES($1,$2,$3,$4,$5) ON CONFLICT(id) DO UPDATE SET label=$2,folder=$3,secret=$4,monitor=$5",&[&id,&field(&v,"name")?,&v["group"].as_str().unwrap_or(""),&body,monitor]).await?;
                self.access_updates.send_replace(());
            }
            "settings" => {
                let k = field(&v, "name")?;
                let mut data = v["value"].clone();
                match k {
                    "policy" => {
                        tero_recovery::Policy::parse(field(&v, "value")?)?;
                    }
                    "ai" => serde_json::from_value::<tero_ai::Config>(data.clone())?.validate()?,
                    "commands" => ensure!(data.is_object(), "Commands"),
                    "webhook" => ensure!(field(&v, "value")?.len() >= 16, "Webhook"),
                    "telegram" => {
                        let code = id();
                        data = json!({"token":field(&data,"token")?,"pair":digest(&code),"expires":now()+300,"admin":m.id,"binding":id()});
                        self.put(k, &data).await?;
                        self.audit(&m.id, op, k).await?;
                        return Ok(json!({"pair":code}));
                    }
                    _ => bail!("Setting"),
                };
                self.put(k, &data).await?
            }
            _ => bail!("Unknown operation"),
        }
        let _ = self.changes.send(rooms::Change::Team);
        self.audit(
            &m.id,
            op,
            v["id"]
                .as_str()
                .or_else(|| v["name"].as_str())
                .unwrap_or(""),
        )
        .await?;
        Ok(json!({"ok":true}))
    }
}
type Response = std::result::Result<Json<Value>, StatusCode>;
#[derive(serde::Deserialize)]
struct SetupOwner {
    key: String,
    owner_hash: String,
}

async fn setup_owner(State(s): State<App>, Json(input): Json<SetupOwner>) -> Response {
    let boot = env::var("TERO_BOOTSTRAP").map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if boot.len() < 32 || digest(&boot) != digest(&input.key) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let hash = input.owner_hash;
    if hash == digest(&boot) || !tero_protocol::decode(&hash).is_ok_and(|bytes| bytes.len() == 32) {
        return Err(StatusCode::BAD_REQUEST);
    }
    // Only the desktop generates the permanent key. This endpoint receives its digest.
    let created=s.db.execute(
        "INSERT INTO access_keys(id,label,token,rights,key_only) VALUES('owner','Owner',$1,$2,true) ON CONFLICT DO NOTHING",
        &[&hash,&json!({"role":"Owner"})],
    ).await.map_err(|_|StatusCode::SERVICE_UNAVAILABLE)?;
    if created != 1 {
        return Err(StatusCode::CONFLICT);
    }
    s.audit("owner", "setup", "admin")
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(Json(json!({"created":true})))
}
async fn setup_status(
    State(s): State<App>,
) -> std::result::Result<impl axum::response::IntoResponse, StatusCode> {
    let required: bool =
        s.db.query_one(
            "SELECT NOT EXISTS(SELECT 1 FROM access_keys WHERE id='owner')",
            &[],
        )
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
        .get(0);
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"required": required})),
    ))
}

async fn route(
    State(s): State<App>,
    Path(op): Path<String>,
    headers: HeaderMap,
    Json(v): Json<Value>,
) -> Response {
    if op == "login" {
        return s.login(v).await.map(Json).map_err(|err| {
            if err.to_string() == "Code required" {
                StatusCode::PRECONDITION_REQUIRED
            } else {
                StatusCode::UNAUTHORIZED
            }
        });
    }
    let m = s
        .auth(&headers)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    if op == "logout" {
        let token = headers["authorization"]
            .to_str()
            .map_err(|_| StatusCode::UNAUTHORIZED)?;
        s.db.execute(
            "DELETE FROM sessions WHERE token=$1 AND member=$2",
            &[&digest(&token[7..]), &m.id],
        )
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        s.access_updates.send_replace(());
        return Ok(Json(json!({"ok":true})));
    }
    s.api(m, &op, v, &headers).await.map(Json).map_err(|e| {
        if e.to_string() == "Conflict" {
            StatusCode::CONFLICT
        } else {
            StatusCode::BAD_REQUEST
        }
    })
}
async fn hook(State(s): State<App>, headers: HeaderMap, body: axum::body::Bytes) -> Response {
    let key = s
        .get("webhook")
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let sig = headers
        .get("x-tero-signature")
        .and_then(|s| s.to_str().ok())
        .unwrap_or("");
    let event = tero_recovery::verify(key.as_str().unwrap_or(""), sig, &body, now())
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    worker::enqueue(&s, &event)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(Json(json!({"ok":true})))
}
pub async fn run() -> Result<()> {
    let db = database().await?;
    let master = env::var("TERO_MASTER")?;
    ensure!(tero_protocol::decode(&master)?.len() == 32, "Master key");
    db.batch_execute(include_str!("schema.sql")).await?;
    let s = Arc::new(Server {
        changes: tokio::sync::broadcast::channel(256).0,
        access_updates: tokio::sync::watch::channel(()).0,
        db,
        master,
        rooms: Default::default(),
    });
    if let Some(path) = env::var_os("TERO_POLICY_FILE")
        && s.get("policy").await?.is_null()
    {
        let yaml = tokio::fs::read_to_string(path).await?;
        tero_recovery::Policy::parse(&yaml)?;
        s.put("policy", &Value::String(yaml)).await?;
    }
    worker::start(s.clone()).await?;
    let api = Router::new()
        .route("/{op}", post(route))
        .route("/hook", post(hook))
        .route("/ws/{host}/{room}", get(rooms::upgrade))
        .route("/changes", get(rooms::subscribe))
        .route("/health", get(|| async { "ok" }))
        .route("/setup", get(setup_status).post(setup_owner))
        .layer(axum::extract::DefaultBodyLimit::max(16 * 1024 * 1024));
    let app = Router::new()
        .nest(API, api)
        .fallback_service(tower_http::services::ServeDir::new(
            env::var("TERO_ADMIN").unwrap_or("admin/dist".into()),
        ))
        .with_state(s);
    let listen =
        tokio::net::TcpListener::bind(env::var("TERO_LISTEN").unwrap_or("127.0.0.1:8940".into()))
            .await?;
    let server = axum::serve(listen, app);
    // Linux ignores the default SIGTERM disposition for the container's PID 1.
    // Stop accepting requests and let Axum drain pending HTTP responses.
    #[cfg(unix)]
    let server = {
        use tokio::signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate())?;
        server.with_graceful_shutdown(async move {
            term.recv().await;
        })
    };
    server.await?;
    Ok(())
}
