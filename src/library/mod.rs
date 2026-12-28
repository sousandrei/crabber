//! Jellyfin is authoritative for availability, never for file ownership.
mod account;
mod events;
pub(crate) use events::{listen, recover};
mod indexing;
pub(crate) const INDEXING_DEADLINE: i64 = 300;
mod matching;
mod playback;
pub(crate) mod publish;
pub(crate) use playback::Target;
pub(crate) mod cookie;
mod sessions;
#[cfg(test)]
pub(crate) mod tests;
pub(crate) use sessions::{Identity, authorize};

use crate::{
    Database,
    media::{MediaId, TitleId},
    scheduler::Scheduler,
};
use anyhow::{Result, ensure};
use jellyfin::Server;
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    url: String,
    public_url: Option<String>,
    // CRABBER_JELLYFIN_PUBLIC_URL is split into nested keys by config.
    public: Option<Public>,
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
    keyfile: PathBuf,
    paths: Option<Mapping>,
    pub(crate) nzb: Option<PathBuf>,
    service: account::Service,
    changed: Arc<tokio::sync::Notify>,
    reconnect: tokio::sync::Notify,
    refreshes: indexing::Refreshes,
}

impl Settings {
    pub(crate) fn covers(&self, local: &Path, libraries: &[jellyfin::Library]) -> bool {
        let remote = if let Some(paths) = &self.paths {
            if !paths.local.is_absolute() || !absolute(&paths.remote) {
                return false;
            }
            let Ok(suffix) = local.strip_prefix(&paths.local) else {
                return false;
            };
            format!(
                "{}/{}",
                paths.remote.trim_end_matches(['/', '\\']),
                suffix.display()
            )
        } else {
            local.display().to_string()
        };
        let remote = remote.replace('\\', "/");
        let root = Path::new(&remote);
        if root
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return false;
        }
        libraries.iter().flat_map(|l| &l.locations).any(|p| {
            let p = p.replace('\\', "/");
            !p.is_empty() && root == Path::new(&p)
        })
    }
}

impl Library {
    pub(crate) async fn verify_account(&self, db: &Database) -> Result<()> {
        self.background(db).await?;
        Ok(())
    }

    pub(crate) async fn register(
        db: &Arc<Database>,
        settings: Option<Settings>,
        nzb: Option<PathBuf>,
        metrics: &crabber_http::Metrics,
        scheduler: &mut Scheduler,
    ) -> Result<()> {
        let database = db.clone();
        scheduler.register("jellyfin_check", move |scope| {
            let db = database.clone();
            async move { indexing::check(&db, &scope).await }
        });
        let database = db.clone();
        scheduler.register("jellyfin", move |scope| {
            let db = database.clone();
            async move {
                let Some(library) = db.library.get() else {
                    return Ok(());
                };
                let (title, path, change): (MediaId, String, jellyfin::Update) =
                    serde_json::from_str(&scope)?;
                let published =
                    matches!(change, jellyfin::Update::Created) && db.media_root.is_some();
                if published
                    && db.published_path(TitleId::Media(title)).await?.as_ref() != Some(&path)
                {
                    return Ok(());
                }
                library
                    .request(&db, |client| {
                        let path = &path;
                        async move { client.updated(path, change).await }
                    })
                    .await?;
                if published {
                    db.start_library_check(&title.to_string()).await?;
                } else {
                    let verified =
                        matches!(change, jellyfin::Update::Created).then_some(path.as_str());
                    library.lookup(&db, TitleId::Media(title), verified).await?;
                }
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

        let library = Self::build(db, settings, nzb, metrics, scheduler.notifier())?;
        db.library
            .set(library)
            .map_err(|_| anyhow::anyhow!("duplicate Jellyfin registration"))
    }

    fn build(
        db: &Database,
        settings: Settings,
        nzb: Option<PathBuf>,
        metrics: &crabber_http::Metrics,
        changed: Arc<tokio::sync::Notify>,
    ) -> Result<Self> {
        if let Some(paths) = &settings.paths {
            ensure!(
                paths.local.is_absolute() && absolute(&paths.remote),
                "expected absolute Jellyfin paths"
            );
        }
        let public = settings.public.map(|p| p.url).or(settings.public_url);
        let server = Server::new(&settings.url, public.as_deref(), metrics)?;
        Ok(Self {
            server,
            keyfile: settings.keyfile.unwrap_or_else(|| db.credential_file()),
            paths: settings.paths,
            nzb,
            service: account::Service::default(),
            changed,
            reconnect: tokio::sync::Notify::new(),
            refreshes: indexing::Refreshes::default(),
        })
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
