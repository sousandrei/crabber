use super::{
    Discovery, Error, Page, Source,
    request::{Action, Request, audience},
};
use crate::{
    media::{CollectionKind, Item, MediaKind, Title, TitleId},
    providers::Mode,
};

impl Discovery {
    // Background episode discovery uses the same cache and request lock as the
    // details page. Anime series can also have a Skyhook episode hierarchy.
    pub(super) async fn refresh_series(&self, scope: &str) -> Result<(), Error> {
        let id = TitleId::Collection(scope.parse().map_err(|_| Error::InvalidId)?);
        let Some(title) = self.cache.db.title(id).await? else {
            return Ok(());
        };
        if title.audience != crate::media::Audience::General {
            return Ok(());
        }
        let Some(value) = external(&title, "tvdb")
            .or_else(|| external(&title, "tmdb").map(|v| format!("tmdb:{v}")))
        else {
            return Ok(());
        };
        let req = Request {
            mode: Mode::General,
            source: Source::Skyhook,
            action: Action::Details(id, value),
        };
        let key = serde_json::to_string(&req)?;
        self.cache.refresh(req, &key).await?;
        Ok(())
    }

    /// Resolve details from a Crabber ID. Use the existing membership APIs for seasons and episodes.
    ///
    /// # Errors
    /// Fails for disabled modes, inaccessible titles, unsupported identities or storage errors.
    pub async fn details(&self, id: TitleId, mode: Mode) -> Result<Page, Error> {
        self.cache.authorize(mode)?;
        let db = &self.cache.db;
        let title = db
            .title(id)
            .await?
            .filter(|t| t.audience == audience(mode))
            .ok_or(Error::Unavailable)?;
        let mut requests = Vec::new();
        let mut add = |source, value| {
            requests.push(Request {
                mode,
                source,
                action: Action::Details(id, value),
            });
        };

        if let Some(primary) = db.primary_anime_id(id).await? {
            add(Source::AniList, primary);
            if let Item::Collection(series, CollectionKind::Series) = title.item
                && mode == Mode::General
                && db.members(series).await?.is_empty()
                && let Some(tvdb) = external(&title, "tvdb")
            {
                add(Source::Skyhook, tvdb);
            }
        } else {
            let (source, system) = match (mode, title.item) {
                (Mode::General, Item::Media(_, MediaKind::Movie)) => (Source::Radarr, "tmdb"),
                (Mode::General, Item::Collection(_, CollectionKind::Series)) => {
                    (Source::Skyhook, "tvdb")
                }
                (Mode::Adult, Item::Media(_, MediaKind::Movie)) => (Source::WhisparrMovies, "tpdb"),
                (Mode::Adult, Item::Media(_, MediaKind::Scene)) => {
                    (Source::WhisparrScenes, "stash")
                }
                // Episodes and season groups are supplied by the series import.
                _ => return Ok(local(title)),
            };
            let value = external(&title, system).or_else(|| {
                if source == Source::Skyhook
                    && !title.external_ids.iter().any(|id| id.system() == "tvdb")
                {
                    return external(&title, "tmdb").map(|id| format!("tmdb:{id}"));
                }
                None
            });
            let Some(value) = value else {
                return Ok(local(title));
            };
            add(source, value);
        }

        let mut page = self.load(mode, requests).await?;
        if page.items.is_empty() {
            page.items
                .push(crate::providers::ProviderResult::Stored(title));
        }
        Ok(page)
    }
}

fn local(title: Title) -> Page {
    Page {
        items: vec![crate::providers::ProviderResult::Stored(title)],
        ..Page::default()
    }
}

pub(super) fn external(title: &Title, system: &str) -> Option<String> {
    let mut values = title.external_ids.iter().filter(|id| id.system() == system);
    let value = values.next()?;
    values.next().is_none().then(|| value.value().to_owned())
}
