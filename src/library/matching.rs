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
            if entries
                .iter()
                .any(|e| e.id == known && playable(e, kind) && shared(title, e) != Some(false))
            {
                return Ok(Some(client.watch(&known)));
            }
            db.unmatch_jellyfin(&known).await?;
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
                    Some(true) => {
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
        if let Some(item) = path_match {
            db.match_jellyfin(id, &item).await?;
            return Ok(Some(client.watch(&item)));
        }
        Ok(None)
    }
}
