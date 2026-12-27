use super::Library;
use crate::{
    Database,
    media::{CollectionKind, Item, MediaKind, Title, TitleId},
};
use anyhow::Result;
use jellyfin::Item as Entry;

pub(super) fn kind(item: Item) -> Option<&'static str> {
    match item {
        Item::Media(_, MediaKind::Movie | MediaKind::Scene) => Some("Movie"),
        Item::Media(_, MediaKind::Episode | MediaKind::Special) => Some("Episode"),
        Item::Collection(_, CollectionKind::Series) => Some("Series"),
        Item::Collection(_, CollectionKind::Season) => Some("Season"),
        _ => None,
    }
}

pub(super) fn shared(title: &Title, item: &Entry) -> Option<bool> {
    let mut matched = false;
    for id in &title.external_ids {
        if let Some((_, value)) = item
            .provider_ids
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(id.system()))
        {
            if value != id.value() {
                return Some(false);
            }
            matched = true;
        }
    }
    matched.then_some(true)
}

pub(super) fn playable(entry: &Entry, kind: &str) -> bool {
    entry.kind == kind
        && entry.location_type.as_deref() != Some("Virtual")
        && if matches!(kind, "Season" | "Series") {
            entry.child_count.is_some_and(|n| n > 0)
        } else {
            entry.path.as_ref().is_some_and(|p| !p.is_empty())
        }
}

async fn has_content(client: &jellyfin::Client, item: &str, kind: &str) -> Result<bool> {
    if matches!(kind, "Season" | "Series") {
        return Ok(client.has_episode(item).await?);
    }
    Ok(true)
}

// A mixed library may classify a standalone episode as a movie named after
// its SABnzbd job directory. Only accept that fallback at the verified file.
fn mixed_episode(entry: &Entry, kind: &str, managed: Option<&str>) -> bool {
    kind == "Episode"
        && managed.is_some()
        && entry.path.as_deref() == managed
        && playable(entry, "Movie")
}

impl Library {
    pub(crate) async fn lookup(
        &self,
        db: &Database,
        id: TitleId,
        managed: Option<&str>,
    ) -> Result<Option<String>> {
        let Some(title) = db.title(id).await? else {
            return Ok(None);
        };
        let Some(kind) = kind(title.item) else {
            return Ok(None);
        };
        let title = &title;
        self.request(db, |client| async move {
            Self::find_item(db, &client, title, kind, managed).await
        })
        .await
    }

    // Jellyfin can replace a filename with an episode title after fetching metadata.
    // Search only the expected series and season, then require the exact verified path.
    async fn organized_episode(
        db: &Database,
        client: &jellyfin::Client,
        title: &Title,
        path: &str,
    ) -> Result<Option<String>> {
        let TitleId::Media(id) = title.item.id() else {
            return Ok(None);
        };
        let Some((parent, season, number)) = db.episode_parent(id).await? else {
            return Ok(None);
        };
        let key = TitleId::Collection(parent);
        let Some(folder) = db.published_path(key).await? else {
            return Ok(None);
        };
        let Some(series) = db.title(key).await? else {
            return Ok(None);
        };
        for item in client
            .candidates("Series", series.metadata.display_title())
            .await?
        {
            if item.path.as_deref() != Some(&folder) || shared(&series, &item) == Some(false) {
                continue;
            }
            for entry in client.season_episodes(&item.id, season).await? {
                if playable(&entry, "Episode")
                    && entry.path.as_deref() == Some(path)
                    && entry.index_number == Some(number)
                    && entry.parent_index_number == Some(season)
                    && shared(title, &entry) != Some(false)
                {
                    db.match_jellyfin(key, &item.id).await?;
                    return Ok(Some(entry.id));
                }
            }
        }
        Ok(None)
    }

    async fn find_item(
        db: &Database,
        client: &jellyfin::Client,
        title: &Title,
        kind: &str,
        managed: Option<&str>,
    ) -> Result<Option<String>> {
        let id = title.item.id();
        if let Some(known) = db.jellyfin_item(id).await? {
            let entries = client.by_ids(std::slice::from_ref(&known)).await?;
            if entries.iter().any(|e| {
                e.id == known
                    && (playable(e, kind) || mixed_episode(e, kind, managed))
                    && shared(title, e) != Some(false)
            }) && has_content(client, &known, kind).await?
            {
                return Ok(Some(client.watch(&known)));
            }
            db.unmatch_jellyfin(&known).await?;
        }

        if kind == "Episode"
            && let Some(path) = managed
            && let Some(item) = Self::organized_episode(db, client, title, path).await?
        {
            db.match_jellyfin(id, &item).await?;
            return Ok(Some(client.watch(&item)));
        }

        let mut terms = vec![title.metadata.title.clone()];
        if let Some(original) = title
            .metadata
            .original_title
            .as_ref()
            .filter(|s| **s != title.metadata.title)
        {
            terms.push(original.clone());
        }
        if let Some(stem) = managed
            .and_then(|p| p.rsplit(['/', '\\']).next())
            .and_then(|v| v.rsplit_once('.'))
        {
            terms.push(stem.0.into());
        }

        // Jellyfin can name a single-file movie after the download directory.
        if kind == "Movie"
            && let Some(folder) = managed.and_then(|path| path.rsplit(['/', '\\']).nth(1))
            && !folder.eq_ignore_ascii_case("movies")
        {
            terms.push(folder.to_owned());
        }
        let mut searched = std::collections::BTreeSet::new();
        let mut path_match = None;
        for term in terms
            .iter()
            .filter(|v| !v.trim().is_empty() && searched.insert(v.to_lowercase()))
        {
            for entry in client.candidates(kind, term).await? {
                if !playable(&entry, kind) {
                    continue;
                }
                match shared(title, &entry) {
                    Some(true) if has_content(client, &entry.id, kind).await? => {
                        db.match_jellyfin(id, &entry.id).await?;
                        return Ok(Some(client.watch(&entry.id)));
                    }
                    None if managed.is_some() && entry.path.as_deref() == managed => {
                        path_match = Some(entry.id);
                    }
                    _ => {}
                }
            }
        }
        if path_match.is_none()
            && kind == "Episode"
            && let Some(folder) = managed.and_then(|path| path.rsplit(['/', '\\']).nth(1))
            && folder.starts_with("crabber-")
        {
            for entry in client.candidates("Movie", folder).await? {
                if mixed_episode(&entry, kind, managed) && shared(title, &entry) != Some(false) {
                    path_match = Some(entry.id);
                    break;
                }
            }
        }
        if let Some(item) = path_match
            && has_content(client, &item, kind).await?
        {
            db.match_jellyfin(id, &item).await?;
            return Ok(Some(client.watch(&item)));
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_library_episode_requires_exact_verified_path_and_real_video() {
        let path = "/media/usenet/crabber-job/series.s01e01.mkv";
        let mut item: Entry = serde_json::from_value(serde_json::json!({
            "Id":"item", "Type":"Movie", "Path":path
        }))
        .unwrap();
        assert!(mixed_episode(&item, "Episode", Some(path)));
        assert!(!mixed_episode(&item, "Episode", None));
        assert!(!mixed_episode(&item, "Episode", Some("/media/other.mkv")));
        item.location_type = Some("Virtual".into());
        assert!(!mixed_episode(&item, "Episode", Some(path)));
    }
}
