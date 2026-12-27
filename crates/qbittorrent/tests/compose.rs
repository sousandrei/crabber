use crabber_http::Metrics;
use prometheus_client::registry::Registry;
use qbittorrent::{Client, Credentials};
use serde::Deserialize;

#[derive(Deserialize)]
struct Accounts {
    qbittorrent: Account,
}

#[derive(Deserialize)]
struct Account {
    username: String,
    password: String,
    key: String,
}

#[tokio::test]
#[ignore = "requires task dev:up"]
async fn validate_compose_destination() -> Result<(), Box<dyn std::error::Error>> {
    let file = std::fs::File::open("../../.local/accounts.json")?;
    let Accounts {
        qbittorrent: account,
    } = serde_json::from_reader(file)?;
    let metrics = Metrics::register(&mut Registry::default());

    for credentials in [
        Credentials::Password {
            username: account.username,
            password: account.password,
        },
        Credentials::ApiKey(account.key),
    ] {
        let client = Client::new("http://127.0.0.1:18080", credentials, &metrics)?;
        client.validate("/media").await?;
    }

    Ok(())
}
