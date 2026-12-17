mod api;
mod backup;
mod rooms;
mod worker;
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    api::run().await
}
