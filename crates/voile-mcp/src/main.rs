mod books;
mod libraries;
mod listing;
mod organizing;
mod reading;
mod retagging;
mod searching;
mod server;
mod tagging;

#[cfg(test)]
mod fixture;

use std::error::Error;

use rmcp::ServiceExt;
use rmcp::transport::stdio;

use server::Server;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let config = voile_core::draft::config_dir().ok_or("找不到應用程式設定目錄")?;
    let service = Server::new(config).serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
