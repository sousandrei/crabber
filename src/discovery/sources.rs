use std::{
    num::NonZeroU16,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use crabber_http::{Limits, Metrics};

use super::{
    Error, Source,
    request::{Action, Request},
};
use crate::{
    Database,
    media::Title,
    providers::{ProviderResult, anilist, radarr, skyhook, whisparr},
};

pub(super) struct Sources {
    db: Arc<Database>,
    tmdb: Option<tmdb::Client>,
    radarr: radarr::Radarr,
    skyhook: skyhook::Skyhook,
    anilist: anilist::AniList,
    whisparr: whisparr::Whisparr,
}

impl Sources {
    pub fn new(
        db: Arc<Database>,
        metrics: &Metrics,
        enabled: &Arc<AtomicBool>,
        key: Option<tmdb::ApiKey>,
    ) -> anyhow::Result<Self> {
        let limits = Limits::metadata(NonZeroU16::new(4).unwrap(), Duration::from_millis(100));
        // The discovery service checks the global switch on every request,
        // including cache hits and replays of previously scheduled work.
        let mut anime = anilist::AniList::new(db.clone(), limits, metrics)?;
        let mut adult = whisparr::Whisparr::new(db.clone(), limits, metrics)?;
        anime.adult_enabled = enabled.clone();
        adult.adult_enabled = enabled.clone();

        Ok(Self {
            db: db.clone(),
            tmdb: key
                .map(|key| tmdb::Client::new(key, limits, metrics))
                .transpose()?,
            radarr: radarr::Radarr::new(db.clone(), limits, metrics)?,
            skyhook: skyhook::Skyhook::new(db, limits, metrics)?,
            anilist: anime,
            whisparr: adult,
        })
    }

    pub async fn fetch(&self, req: Request) -> Result<Vec<ProviderResult<Title>>, Error> {
        let source = req.source;
        let mode = req.mode;
        let results = match req.action {
            Action::Search(term) => match source {
                Source::Tmdb => return Err(Error::Unavailable),
                Source::Radarr => self.radarr.search(&term, None).await?,
                Source::Skyhook => self.skyhook.search(&term).await?,
                Source::AniList => self.anilist.search(&term, mode).await?,
                Source::WhisparrMovies => {
                    self.whisparr
                        .search(whisparr::Catalog::Movies, &term, mode)
                        .await?
                }
                Source::WhisparrScenes => {
                    self.whisparr
                        .search(whisparr::Catalog::Scenes, &term, mode)
                        .await?
                }
            },
            Action::Homepage(feed) => {
                let client = self.tmdb.as_ref().ok_or(Error::Unavailable)?;
                crate::providers::tmdb::list(&self.db, client, feed).await?
            }
            Action::Trending if source == Source::Radarr => self.radarr.trending().await?,
            Action::Trending => return Err(Error::Unavailable),
            Action::Details(expected, value) => {
                let detail = match source {
                    Source::Tmdb => return Err(Error::Unavailable),
                    Source::Radarr => self.radarr.details(value.parse()?).await?,
                    Source::Skyhook => {
                        let result = if let Some(id) = value.strip_prefix("tmdb:") {
                            self.skyhook.details_by_tmdb(id.parse()?).await?
                        } else {
                            self.skyhook.details(value.parse()?).await?
                        };
                        result.map(|entry| match entry {
                            ProviderResult::Stored(series) => ProviderResult::Stored(series.title),
                            ProviderResult::Ambiguous(title) => ProviderResult::Ambiguous(title),
                        })
                    }
                    Source::AniList => self.anilist.details(value.parse()?, mode).await?,
                    Source::WhisparrMovies => {
                        self.whisparr
                            .details(whisparr::Id::Movie(value.parse()?), mode)
                            .await?
                    }
                    Source::WhisparrScenes => {
                        self.whisparr
                            .details(whisparr::Id::Scene(value.parse()?), mode)
                            .await?
                    }
                };
                match detail {
                    Some(ProviderResult::Stored(title)) if title.item.id() == expected => {
                        vec![ProviderResult::Stored(title)]
                    }
                    _ => return Err(Error::Unavailable),
                }
            }
        };
        Ok(results)
    }
}
