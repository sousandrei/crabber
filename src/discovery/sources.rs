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
            Action::AnimeFeed { upcoming } => self.anilist.adult_feed(upcoming).await?,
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

pub(crate) enum Extras {
    Whisparr(Box<::whisparr::Extras>),
    Anime(Box<::anilist::Credits>),
    Movie(Box<::radarr::extras::Extras>),
    Series(Box<::skyhook::Show>, Option<::tmdb::series::Series>),
}

impl super::Discovery {
    pub(crate) async fn extras(
        &self,
        id: &str,
        mode: crate::providers::Mode,
    ) -> Result<Extras, Error> {
        use super::details::external;
        use crate::media::{CollectionKind, Item, MediaKind};
        use crate::providers::Mode;

        let item = self.lookup(id, mode).await?;
        let sources = self.sources.as_ref().ok_or(Error::Unavailable)?;
        let title = sources
            .db
            .title(item.id())
            .await?
            .ok_or(Error::Unavailable)?;
        if mode == Mode::Adult {
            if let Some(key) = sources.db.primary_anime_id(item.id()).await? {
                let credits = sources
                    .anilist
                    .client
                    .adult_credits(key.parse()?)
                    .await
                    .map_err(|_| Error::Unavailable)?;
                return Ok(Extras::Anime(Box::new(credits)));
            }
            let key = |system| external(&title, system).ok_or(Error::Unavailable);
            let id = match item {
                Item::Media(_, MediaKind::Movie) => whisparr::Id::Movie(key("tpdb")?.parse()?),
                Item::Media(_, MediaKind::Scene) => whisparr::Id::Scene(key("stash")?.parse()?),
                _ => return Err(Error::Unavailable),
            };
            let entry = sources
                .whisparr
                .client
                .details(id)
                .await
                .map_err(|_| Error::Unavailable)?
                .ok_or(Error::Unavailable)?;
            return Ok(Extras::Whisparr(Box::new(entry.extras)));
        }
        let number = |key| {
            external(&title, key)
                .and_then(|v| v.parse().ok())
                .ok_or(Error::Unavailable)
        };

        match item {
            Item::Media(_, MediaKind::Movie) => {
                let data = sources
                    .radarr
                    .client
                    .extras(number("tmdb")?)
                    .await
                    .map_err(|_| Error::Unavailable)?;
                Ok(Extras::Movie(Box::new(data)))
            }
            Item::Collection(_, CollectionKind::Series) => {
                let show = sources
                    .skyhook
                    .client
                    .details(number("tvdb")?)
                    .await
                    .map_err(|_| Error::Unavailable)?;
                let supplement = if let (Some(client), Some(key)) = (
                    &sources.tmdb,
                    show.tmdb_id.and_then(std::num::NonZeroU32::new),
                ) {
                    client.series(key).await.ok().flatten()
                } else {
                    None
                };
                Ok(Extras::Series(Box::new(show), supplement))
            }
            _ => Err(Error::Unavailable),
        }
    }
}
