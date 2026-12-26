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
    println!("Connected to qBittorrent {}", client.check().await?);
    Ok(())
}
