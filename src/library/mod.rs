//! Jellyfin is authoritative for availability, never for file ownership.
mod events;
mod matching;
mod sessions;
#[cfg(test)]
mod tests;
pub(crate) use sessions::{Identity, authorize};

use crate::{
    Database,
    media::{MediaId, TitleId},
    scheduler::Scheduler,
    secret,
};
use anyhow::{Context, Result, ensure};
use jellyfin::{Client, Server};
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};
use tokio::sync::Mutex;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    url: String,
    public_url: Option<String>,
    // CRABBER_JELLYFIN_PUBLIC_URL is split into nested keys by config.
    public: Option<Public>,
    key: Option<String>,
    keyfile: Option<PathBuf>,
    paths: Option<Mapping>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Public {
    url: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mapping {
    local: PathBuf,
    remote: String,
}

pub(crate) struct Library {
    server: Server,
    key: Option<String>,
    keyfile: PathBuf,
    paths: Option<Mapping>,
    pub(crate) nzb: Option<PathBuf>,
    client: OnceLock<Client>,
    connecting: Mutex<()>,
    sessions: sessions::Sessions,
    changed: Arc<tokio::sync::Notify>,
    listener: Mutex<()>,
}

impl Library {
    pub(crate) async fn register(
        db: &Arc<Database>,
        settings: Option<Settings>,
        nzb: Option<PathBuf>,
        metrics: &crabber_http::Metrics,
        scheduler: &mut Scheduler,
    ) -> Result<()> {
        let database = db.clone();
        scheduler.register("jellyfin", move |scope| {
            let db = database.clone();
            async move {
                let Some(library) = db.library.get() else {
                    return Ok(());
                };
                let (title, path, change): (MediaId, String, jellyfin::Update) =
                    serde_json::from_str(&scope)?;
                let client = library.background(&db).await?;
                client.updated(&path, change).await?;
                // This notification only requests a scan. Check what Jellyfin actually sees.
                let verified = matches!(change, jellyfin::Update::Created).then_some(path.as_str());
                library.lookup(&db, TitleId::Media(title), verified).await?;
                Ok(())
            }
        });

        let Some(settings) = settings else {
            ensure!(
                db.jellyfin_connection().await?.is_none(),
                "Jellyfin was configured previously. Restore jellyfin.url to keep sign-in enabled"
            );
            return Ok(());
        };
        ensure!(
            settings
                .key
                .as_ref()
                .is_none_or(|key| !key.trim().is_empty()),
            "empty Jellyfin key"
        );
        if let Some(paths) = &settings.paths {
            ensure!(
                paths.local.is_absolute() && absolute(&paths.remote),
                "expected absolute Jellyfin paths"
            );
        }
        let public = settings.public.map(|p| p.url).or(settings.public_url);
        let server = Server::new(&settings.url, public.as_deref(), metrics)?;
        let library = Self {
            server,
            key: settings.key,
            keyfile: settings.keyfile.unwrap_or_else(|| db.credential_file()),
            paths: settings.paths,
            nzb,
            client: OnceLock::new(),
            connecting: Mutex::new(()),
            sessions: sessions::Sessions::default(),
            changed: scheduler.notifier(),
            listener: Mutex::new(()),
        };
        if library.background(db).await.is_err() {
            tracing::warn!("Jellyfin unavailable or awaiting administrator sign-in");
        }
        db.library
            .set(library)
            .map_err(|_| anyhow::anyhow!("duplicate Jellyfin registration"))
    }

    async fn background(&self, db: &Database) -> Result<&Client> {
        if let Some(client) = self.client.get() {
            return Ok(client);
        }
        let _guard = self.connecting.lock().await;
        if let Some(client) = self.client.get() {
            return Ok(client);
        }

        let saved = db.jellyfin_connection().await?;
        if self.key.is_none() && saved.as_ref().is_none_or(|s| s.encrypted_key.is_none()) {
            anyhow::bail!("Jellyfin needs setup");
        }
        let id = if let Some(row) = &saved {
            row.server_id.clone()
        } else {
            self.server.identity().await?
        };
        let key = if let Some(key) = &self.key {
            key.clone()
        } else {
            let bytes = saved
                .and_then(|row| row.encrypted_key)
                .context("Jellyfin needs setup")?;
            secret::open::<String>(&self.keyfile, &format!("jellyfin:{id}"), bytes)?
        };

        let (client, _) = self.server.connect(&id, &key).await?;
        db.pin_jellyfin(&id, None).await?;
        Ok(self.client.get_or_init(|| client))
    }

    pub(crate) fn map(&self, path: &Path) -> Option<String> {
        let Some(mapping) = &self.paths else {
            return path.to_str().map(str::to_owned);
        };
        let suffix = path
            .strip_prefix(&mapping.local)
            .ok()?
            .to_str()?
            .replace('\\', "/");
        if suffix.split('/').any(|p| matches!(p, "" | "." | "..")) {
            return None;
        }
        let sep = if mapping.remote.contains('\\') {
            "\\"
        } else {
            "/"
        };
        Some(format!(
            "{}{sep}{}",
            mapping.remote.trim_end_matches(['/', '\\']),
            suffix.replace('/', sep)
        ))
    }
}

fn absolute(path: &str) -> bool {
    path.starts_with('/')
        || matches!(path.as_bytes(),[drive,b':',b'/'|b'\\',..] if drive.is_ascii_alphabetic())
}
