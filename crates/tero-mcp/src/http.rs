use super::{Request, bridge::Bridge};
use anyhow::Result;
use http_body_util::{BodyExt, Full, Limited, combinators::BoxBody};
use hyper::{
    Request as HttpRequest, Response, StatusCode,
    body::{Bytes, Incoming},
    header,
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    convert::Infallible,
    net::Ipv4Addr,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{mpsc, watch},
    task::JoinSet,
    time::timeout,
};
use tokio_util::sync::CancellationToken;

pub fn new_key() -> String {
    format!(
        "tero_{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}
pub fn key_id(key: &str) -> String {
    format!("{:x}", Sha256::digest(key))
}

type Keys = HashSet<String>;
type Reply = Response<BoxBody<Bytes, Infallible>>;
pub struct LocalServer {
    pub port: u16,
    pub unauthorized: Arc<AtomicU64>,
    keys: watch::Sender<Keys>,
    task: tokio::task::JoinHandle<()>,
    stop: CancellationToken,
}
impl Drop for LocalServer {
    fn drop(&mut self) {
        self.stop.cancel();
        self.task.abort();
    }
}
impl LocalServer {
    pub fn running(&self) -> bool {
        !self.task.is_finished()
    }
    pub fn set_keys<'a>(&self, keys: impl Iterator<Item = &'a String>) {
        self.keys.send_replace(keys.map(|s| key_id(s)).collect());
    }
    pub fn bind(port: u16, tx: mpsc::Sender<Request>) -> Result<Self> {
        let socket = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        socket.set_nonblocking(true)?;
        let port = socket.local_addr()?.port();
        let listener = tokio::net::TcpListener::from_std(socket)?;
        let (keys, rx) = watch::channel(Keys::new());
        let unauthorized = Arc::new(AtomicU64::default());
        let stop = CancellationToken::new();
        let endpoint = Endpoint {
            port,
            keys: rx,
            denied: unauthorized.clone(),
            tx,
        };
        let cancel = stop.clone();
        let task = tokio::spawn(async move {
            let _guard = cancel.clone().drop_guard();
            let mut active = JoinSet::new();
            loop {
                tokio::select! {
                    _=active.join_next(),if !active.is_empty()=>continue,
                    result=listener.accept(),if active.len()<32=>{
                        let Ok((socket,_))=result else{break};
                        let ep=endpoint.clone();
                        let connection=cancel.child_token();
                        active.spawn(async move{
                            let _guard=connection.clone().drop_guard();
                            let svc=service_fn(move|req| {
                                let stop=connection.clone();
                                let ep=ep.clone();
                                async move{Ok::<_,Infallible>(ep.handle(req,stop).await)}
                            });
                            let future=http1::Builder::new().keep_alive(false).max_buf_size(16384)
                               .serve_connection(TokioIo::new(socket),svc);
                            let _=timeout(Duration::from_secs(130),future).await;
                        });
                    }
                }
            }
        });
        Ok(Self {
            port,
            task,
            keys,
            unauthorized,
            stop,
        })
    }
}
#[derive(Clone)]
struct Endpoint {
    port: u16,
    keys: watch::Receiver<Keys>,
    denied: Arc<AtomicU64>,
    tx: mpsc::Sender<Request>,
}
fn empty(code: StatusCode) -> Reply {
    let mut r = Response::new(Full::new(Bytes::new()).boxed());
    *r.status_mut() = code;
    if code == StatusCode::UNAUTHORIZED {
        r.headers_mut().insert(
            header::WWW_AUTHENTICATE,
            header::HeaderValue::from_static("Bearer"),
        );
    }
    r
}
impl Endpoint {
    async fn handle(self, mut req: HttpRequest<Incoming>, stop: CancellationToken) -> Reply {
        if req.uri().path() != "/mcp" || req.uri().query().is_some() {
            return empty(StatusCode::NOT_FOUND);
        }
        let headers = req.headers();
        let host = headers
            .get(header::HOST)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        if headers.contains_key(header::ORIGIN)
            || headers.get_all(header::HOST).iter().count() != 1
            || !(host == format!("127.0.0.1:{}", self.port)
                || host == format!("localhost:{}", self.port))
        {
            return empty(StatusCode::FORBIDDEN);
        }
        let key = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .unwrap_or_default();
        if headers.get_all(header::AUTHORIZATION).iter().count() != 1
            || !self.keys.borrow().contains(&key_id(key))
        {
            self.denied.fetch_add(1, Ordering::Relaxed);
            return empty(StatusCode::UNAUTHORIZED);
        }
        let key = key.to_owned();
        req.headers_mut().remove(header::AUTHORIZATION);
        let (parts, body) = req.into_parts();
        let body = match timeout(Duration::from_secs(5), Limited::new(body, 65536).collect()).await
        {
            Ok(Ok(bytes)) => Full::new(bytes.to_bytes()),
            Ok(Err(_)) => return empty(StatusCode::PAYLOAD_TOO_LARGE),
            Err(_) => return empty(StatusCode::REQUEST_TIMEOUT),
        };
        let config = StreamableHttpServerConfig::default()
            .with_legacy_session_mode(false)
            .with_cancellation_token(stop.clone());
        let svc = StreamableHttpService::new(
            move || {
                Ok(Bridge {
                    key: key.clone(),
                    local: Some((self.tx.clone(), stop.clone())),
                    subscription: Default::default(),
                })
            },
            Arc::new(LocalSessionManager::default()),
            config,
        );
        svc.handle(HttpRequest::from_parts(parts, body)).await
    }
}
