use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt, model::*, service::RequestContext};
use serde_json::{Value, json};
use std::sync::Mutex;
type Ctx = RequestContext<RoleServer>;
const URI: &str = "tero://events";
pub(super) struct Bridge {
    pub(super) key: String,
    pub(super) local: Option<(
        tokio::sync::mpsc::Sender<crate::Request>,
        tokio_util::sync::CancellationToken,
    )>,
    pub(super) subscription: Mutex<Option<tokio::task::JoinHandle<()>>>,
}
impl Bridge {
    async fn run(&self, name: &str, v: Value) -> Result<Value, ErrorData> {
        tokio::time::timeout(
            std::time::Duration::from_secs(125),
            async {
                if let Some((tx,stop))=&self.local {
                    let (answer,rx)=tokio::sync::oneshot::channel();
                    tx.try_send(crate::Request{key:self.key.clone(),tool:name.into(),args:v,answer,stop:Some(stop.clone())})
                      .map_err(|_|anyhow::anyhow!("Busy"))?;
                    tokio::select!{ result=rx=>Ok(result?), _=stop.cancelled()=>anyhow::bail!("Stopped") }
                } else {crate::invoke(&self.key,name,v).await}
            },
        )
        .await
        .ok()
        .and_then(Result::ok)
        .ok_or_else(|| ErrorData::internal_error("Open Tero and check the agent grant", None))
    }
}
impl ServerHandler for Bridge {
    fn get_info(&self) -> ServerConfig {
        let capabilities = ServerCapabilities::builder()
            .enable_tools()
            .enable_resources();
        ServerConfig::new(if self.local.is_some() {
            capabilities.build()
        } else {
            capabilities.enable_resources_subscribe().build()
        })
    }
    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: Ctx,
    ) -> Result<ListToolsResult, ErrorData> {
        let tools = crate::tools::tools();
        Ok(ListToolsResult {
            tools,
            ..Default::default()
        })
    }
    async fn call_tool(
        &self,
        r: CallToolRequestParams,
        _: Ctx,
    ) -> Result<CallToolResponse, ErrorData> {
        let value = self
            .run(&r.name, Value::Object(r.arguments.unwrap_or_default()))
            .await?;
        let c = vec![ContentBlock::text(value.to_string())];
        Ok(if value.get("error").is_some() {
            CallToolResult::error(c).into()
        } else {
            CallToolResult::success(c).into()
        })
    }
    async fn list_resources(
        &self,
        _: Option<PaginatedRequestParams>,
        _: Ctx,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(ListResourcesResult {
            resources: std::iter::once(Resource::new(URI, "Tero events"))
                .chain(
                    crate::DOCS
                        .iter()
                        .map(|(id, name, _)| Resource::new(format!("tero://docs/{id}"), *name)),
                )
                .collect(),
            ..Default::default()
        })
    }
    async fn read_resource(
        &self,
        r: ReadResourceRequestParams,
        _: Ctx,
    ) -> Result<ReadResourceResponse, ErrorData> {
        if let Some(id) = r.uri.strip_prefix("tero://docs/")
            && let Some((_, body)) = crate::document(id)
        {
            return Ok(ReadResourceResult::new(vec![ResourceContents::text(body, r.uri)]).into());
        }
        if r.uri != URI {
            return Err(ErrorData::invalid_params("Unknown URI", None));
        }
        let events = self.run("events.list", json!({})).await?;
        Ok(ReadResourceResult::new(vec![ResourceContents::text(events.to_string(), URI)]).into())
    }
    async fn subscribe(&self, r: SubscribeRequestParams, c: Ctx) -> Result<(), ErrorData> {
        if r.uri != URI {
            return Err(ErrorData::invalid_params("Unknown URI", None));
        }
        if self.local.is_some() {
            return Err(ErrorData::invalid_params(
                "Use stdio for subscriptions",
                None,
            ));
        }
        let key = self.key.clone();
        let mut last = self.run("events.list", json!({})).await?;
        let task = tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                let Ok(v) = crate::invoke(&key, "events.list", json!({})).await else {
                    break;
                };
                if v != last {
                    last = v;
                    if c.peer
                        .notify_resource_updated(ResourceUpdatedNotificationParam::new(URI))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
            }
        });
        if let Some(old) = self.subscription.lock().unwrap().replace(task) {
            old.abort()
        }
        Ok(())
    }
    async fn unsubscribe(&self, _: UnsubscribeRequestParams, _: Ctx) -> Result<(), ErrorData> {
        if let Some(t) = self.subscription.lock().unwrap().take() {
            t.abort()
        }
        Ok(())
    }
}
pub async fn stdio() -> anyhow::Result<()> {
    let bridge = Bridge {
        key: std::env::var("TERO_AGENT_TOKEN")?,
        local: None,
        subscription: Mutex::new(None),
    };
    bridge
        .serve(rmcp::transport::stdio())
        .await?
        .waiting()
        .await?;
    Ok(())
}
