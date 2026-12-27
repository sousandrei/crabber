mod files;
mod image;
#[cfg(test)]
mod tests;

use std::{num::NonZeroU16, sync::Arc, time::Duration};

use crabber_http::{Client, Limits, Metrics};
use serde::{Deserialize, Serialize};

use super::{Error, cache::Cache, request::audience};
use crate::{
    media::TitleId,
    providers::Mode,
    scheduler::{Jobs, Scheduler},
};
use files::Files;
pub use image::Image;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Kind {
    Poster,
    Background,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Key {
    id: TitleId,
    mode: Mode,
    kind: Kind,
}

#[derive(Clone)]
pub struct Artwork {
    inner: Arc<Store>,
    jobs: Jobs,
}

struct Store {
    cache: Arc<Cache>,
    files: Files,
    hosts: Vec<(&'static str, Client)>,
}

impl Artwork {
    pub(super) fn register(
        cache: Arc<Cache>,
        scheduler: &mut Scheduler,
        metrics: &Metrics,
    ) -> Result<Self, Error> {
        let limits = Limits::metadata(NonZeroU16::new(4).unwrap(), Duration::from_millis(100));
        let mut hosts = Vec::new();
        for host in [
            "https://image.tmdb.org/",
            "https://artworks.thetvdb.com/",
            "https://s4.anilist.co/",
            "https://s.anilist.co/",
            "https://stashdb.org/",
            "https://cdn.theporndb.net/",
        ] {
            hosts.push((host, Client::new("artwork", host, limits, metrics)?));
        }

        let files = Files::new(cache.db.artwork_directory(), 256 * 1024 * 1024);
        let inner = Arc::new(Store {
            cache,
            files,
            hosts,
        });
        let worker = inner.clone();
        let jobs = scheduler.register("artwork_refresh", move |scope| {
            let worker = worker.clone();
            async move {
                let key = serde_json::from_str(&scope)?;
                match worker.download(key, &scope).await {
                    Ok(_) | Err(Error::AdultDisabled | Error::Unavailable) => Ok(()),
                    Err(error) => Err(error.into()),
                }
            }
        });
        Ok(Self { inner, jobs })
    }

    /// Fetch by catalog identity. Only the server chooses the remote URL.
    ///
    /// # Errors
    /// Returns mode, catalog, scheduling, filesystem and download errors.
    pub async fn get(&self, id: TitleId, kind: Kind, mode: Mode) -> Result<Option<Image>, Error> {
        self.inner.cache.authorize(mode)?;
        let key = Key { id, mode, kind };
        let scope = serde_json::to_string(&key)?;
        if let Some((image, fresh)) = self.inner.files.read(key).await? {
            if !fresh {
                self.jobs.enqueue(&scope).await?;
            }
            self.inner.cache.authorize(mode)?;
            return Ok(Some(image));
        }

        self.inner.download(key, &scope).await
    }
}

impl Store {
    async fn download(&self, key: Key, scope: &str) -> Result<Option<Image>, Error> {
        let lock = self.cache.lock(scope);
        let _guard = lock.lock().await;
        self.cache.authorize(key.mode)?;
        if let Some((image, true)) = self.files.read(key).await? {
            return Ok(Some(image));
        }

        let Some(title) = self
            .cache
            .db
            .title(key.id)
            .await?
            .filter(|t| t.audience == audience(key.mode))
        else {
            return Ok(None);
        };
        let url = match key.kind {
            Kind::Poster => title.metadata.poster,
            Kind::Background => title.metadata.background,
        };
        let Some(url) = url else { return Ok(None) };
        let (_, client) = self
            .hosts
            .iter()
            .find(|(host, _)| url.starts_with(host))
            .ok_or(Error::Unavailable)?;

        let bytes = client.get_bytes(&url, files::FILE_LIMIT).await?;
        let image = Image::parse(bytes).ok_or(Error::Unavailable)?;
        self.cache.authorize(key.mode)?;
        Ok(Some(self.files.save(key, image).await?))
    }
}

pub(crate) async fn sign_in_background(
    axum::Extension(discovery): axum::Extension<super::Discovery>,
) -> axum::response::Response {
    use axum::{
        http::{StatusCode, header},
        response::IntoResponse,
    };
    let Some(image) = discovery.artwork.inner.files.backdrop().await else {
        return StatusCode::NO_CONTENT.into_response();
    };
    (
        [
            (header::CONTENT_TYPE, image.content_type),
            (header::CACHE_CONTROL, "private, max-age=3600"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        image.bytes,
    )
        .into_response()
}
