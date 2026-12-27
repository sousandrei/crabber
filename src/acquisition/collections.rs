use super::{Error, Manager, Preferences};
use crate::{
    database::{acquisition::SelectionChange, collections::Intent},
    media::{CollectionKind, Item, MediaId},
};
use std::collections::BTreeSet;

impl Manager {
    pub(crate) async fn download(
        &self,
        root: Item,
        units: BTreeSet<MediaId>,
        preferences: &Preferences,
        user: &str,
    ) -> Result<Vec<String>, Error> {
        let series = match root {
            Item::Collection(id, CollectionKind::Series) => Some(id.to_string()),
            Item::Collection(id, CollectionKind::Season) => {
                Some(self.db.series_parent(id).await?.ok_or(Error::Invalid)?)
            }
            _ => None,
        };
        if units.is_empty() && series.is_none() {
            return Err(Error::Invalid);
        }
        let count = units.len();
        let mut requests = preferences.requests(&self.db, units).await?;
        // A single missing episode may use a complete archive only when the
        // viewer explicitly selected the collection.
        if series.is_some() && self.usenet.is_some() {
            for request in &mut requests {
                if request.query.episode.is_some() && request.query.season.is_some() && count > 1 {
                    request.allow_pack = true;
                }
            }
        }
        let intent;
        let encoded = serde_json::to_string(preferences)?;
        let change = if let Some(series_id) = series {
            intent = Intent {
                collection_id: root.id().to_string(),
                series_id,
                requested_by: user.to_owned(),
                preferences: encoded,
            };
            SelectionChange::Collection(&intent, count)
        } else {
            SelectionChange::Manual(&encoded)
        };
        self.request_batch(&requests, Some(user), change).await
    }

    pub(super) async fn add_episode(&self, scope: &str) -> Result<(), Error> {
        let Some(intent) = self.db.addition(scope).await? else {
            return Ok(());
        };
        let preferences: Preferences = serde_json::from_str(&intent.preferences)?;
        let id = scope.parse().map_err(|_| Error::Invalid)?;
        let requests = preferences.requests(&self.db, BTreeSet::from([id])).await?;
        if !requests.is_empty() {
            self.request_batch(
                &requests,
                Some(&intent.requested_by),
                SelectionChange::Addition(&intent, scope),
            )
            .await?;
        }
        Ok(())
    }
}
