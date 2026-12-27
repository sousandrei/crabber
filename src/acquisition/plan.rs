use super::{Availability, Error, Quality, Request};
use crate::{
    Database,
    media::{Audience, Item, MediaId, MediaKind, Title, TitleId},
};
use std::collections::{BTreeMap, BTreeSet};

fn query(title: &Title, season: Option<u32>) -> znab::Query {
    let external = |system: &str| {
        title
            .external_ids
            .iter()
            .find(|id| id.system() == system)
            .map(crate::media::ExternalId::value)
    };
    znab::Query {
        title: title.metadata.title.clone(),
        year: title.metadata.year.and_then(|y| y.try_into().ok()),
        imdb: external("imdb").map(str::to_owned),
        tmdb: external("tmdb").and_then(|v| v.parse().ok()),
        tvdb: external("tvdb").and_then(|v| v.parse().ok()),
        category: match (title.audience, season) {
            (Audience::Adult, _) => 6000,
            (_, Some(_)) => 5000,
            _ => 2000,
        },
        season,
        episode: None,
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Preferences {
    pub quality: Quality,
    pub availability: Availability,
    pub language: Option<String>,
}

impl Preferences {
    pub(crate) async fn requests(
        &self,
        db: &Database,
        units: BTreeSet<MediaId>,
    ) -> Result<Vec<Request>, Error> {
        let mut groups = BTreeMap::new();
        for id in units {
            if db.request_for(id).await?.is_some() {
                continue;
            }
            let title = db.title(TitleId::Media(id)).await?.ok_or(Error::Invalid)?;
            let (source, season, episode) = if matches!(
                title.item,
                Item::Media(_, MediaKind::Episode | MediaKind::Special)
            ) {
                let (series, s, e) = db.episode_parent(id).await?.ok_or(Error::Invalid)?;
                let parent = db
                    .title(TitleId::Collection(series))
                    .await?
                    .filter(|t| t.audience == title.audience)
                    .ok_or(Error::Invalid)?;
                (parent, Some(s), Some(e))
            } else {
                (title, None, None)
            };

            let group = groups
                .entry((source.item.id(), season))
                .or_insert_with(|| Request {
                    query: query(&source, season),
                    titles: vec![],
                    quality: self.quality,
                    availability: self.availability,
                    language: self.language.clone().or(source.metadata.original_language),
                    preferred: None,
                    allow_pack: false,
                });
            group.titles.push((id, episode));
        }
        for request in groups.values_mut() {
            request.titles.sort_by_key(|t| t.1);
            if let [(_, number)] = request.titles.as_slice() {
                request.query.episode = *number;
            }
        }
        Ok(groups.into_values().collect())
    }
}
