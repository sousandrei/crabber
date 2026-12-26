//! Check a running Web UI without submitting or modifying torrents.
use std::env;

use prometheus_client::registry::Registry;
use qbittorrent::{Client, Credentials};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = env::var("QBT_URL")?;
    let credentials = match env::var("QBT_API_KEY") {
        Ok(key) => Credentials::ApiKey(key),
        Err(env::VarError::NotPresent) => Credentials::Password {
            username: env::var("QBT_USERNAME")?,
            password: env::var("QBT_PASSWORD")?,
        },
        Err(_) => return Err("invalid API key encoding".into()),
    };

    let metrics = crabber_http::Metrics::register(&mut Registry::default());
    let client = Client::new(&url, credentials, &metrics)?;
    let info = match env::var("QBT_MEDIA_ROOT") {
        Ok(root) => client.validate(&root).await?,
        Err(env::VarError::NotPresent) => client.capabilities().await?,
        Err(_) => return Err("invalid media root encoding".into()),
    };
    println!(
        "Connected to qBittorrent {} (Web API {})",
        info.application, info.web_api
    );
    if info.removes_files_at_limit {
        eprintln!("Warning: qBittorrent deletes downloaded files when a share limit is reached.");
    }
    Ok(())
}
