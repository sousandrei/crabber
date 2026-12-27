use super::{Client, Error};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Library {
    pub name: String,
    pub item_id: String,
    pub collection_type: Option<String>,
    pub locations: Vec<String>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Item {
    pub id: String,
    #[serde(rename = "Type")]
    pub kind: String,
    pub path: Option<String>,
    #[serde(default)]
    pub provider_ids: BTreeMap<String, String>,
    pub location_type: Option<String>,
    pub index_number: Option<u32>,
    pub parent_index_number: Option<u32>,
    pub series_id: Option<String>,
    pub child_count: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Page {
    items: Vec<Item>,
    total_record_count: usize,
}

#[derive(Clone, Copy, serde::Serialize, Deserialize)]
pub enum Update {
    Created,
    Deleted,
}

impl Client {
    /// # Errors
    /// The caller must have library management permission.
    pub async fn libraries(&self) -> Result<Vec<Library>, Error> {
        self.get("Library/VirtualFolders", &()).await
    }

    /// # Errors
    /// Never interpret an incomplete result as proof that an item is missing.
    async fn items(&self, params: &[(&str, &str)]) -> Result<Vec<Item>, Error> {
        let mut query = vec![
            ("recursive", "true"),
            ("fields", "ProviderIds,Path,ChildCount"),
            ("enableImages", "false"),
            ("excludeLocationTypes", "Virtual"),
            ("limit", "200"),
        ];
        query.extend_from_slice(params);
        let page: Page = self.get("Items", &query).await?;
        if page.items.len() < page.total_record_count {
            return Err(Error::Unavailable);
        }
        Ok(page.items)
    }

    /// # Errors
    /// Returns transport or response errors. Search results are only candidates.
    pub async fn candidates(&self, kind: &str, title: &str) -> Result<Vec<Item>, Error> {
        if title.trim().is_empty() {
            return Err(Error::Invalid);
        }
        self.items(&[("includeItemTypes", kind), ("searchTerm", title)])
            .await
    }

    /// Empty season folders count as series children, but cannot be watched.
    ///
    /// # Errors
    /// Returns an error for an invalid parent ID or failed Jellyfin query.
    pub async fn has_episode(&self, parent: &str) -> Result<bool, Error> {
        uuid::Uuid::parse_str(parent).map_err(|_| Error::Invalid)?;
        let page: Page = self
            .get(
                "Items",
                &[
                    ("parentId", parent),
                    ("recursive", "true"),
                    ("includeItemTypes", "Episode"),
                    ("excludeLocationTypes", "Virtual"),
                    ("fields", "Path"),
                    ("enableImages", "false"),
                    ("limit", "1"),
                ],
            )
            .await?;
        Ok(page.items.iter().any(|item| {
            item.kind == "Episode"
                && item.location_type.as_deref() != Some("Virtual")
                && item.path.as_ref().is_some_and(|path| !path.is_empty())
        }))
    }

    /// # Errors
    /// Requires a valid Jellyfin series ID and an accessible season.
    pub async fn season_episodes(&self, series: &str, season: u32) -> Result<Vec<Item>, Error> {
        let id = uuid::Uuid::parse_str(series).map_err(|_| Error::Invalid)?;
        let page: Page = self
            .get(
                &format!("Shows/{}/Episodes", id.simple()),
                &[
                    ("season", season.to_string()),
                    ("fields", "ProviderIds,Path".to_owned()),
                    ("enableImages", "false".to_owned()),
                ],
            )
            .await?;
        Ok(page.items)
    }

    /// # Errors
    /// Rejects empty IDs to prevent accidentally enumerating a library.
    pub async fn by_ids(&self, ids: &[String]) -> Result<Vec<Item>, Error> {
        if ids.is_empty() || ids.iter().any(|id| uuid::Uuid::parse_str(id).is_err()) {
            return Err(Error::Invalid);
        }
        self.items(&[("ids", &ids.join(","))]).await
    }

    /// # Errors
    /// Fails if the request is rejected. Acceptance does not imply availability.
    pub async fn updated(&self, path: &str, change: Update) -> Result<(), Error> {
        self.post(
            "Library/Media/Updated",
            &serde_json::json!({"Updates":[{"Path":path,"UpdateType":change}]}),
        )
        .await
    }

    /// Queue a recursive scan of one virtual folder.
    ///
    /// # Errors
    /// Returns an error for an invalid folder ID or a rejected refresh.
    pub async fn refresh_library(&self, id: &str) -> Result<(), Error> {
        uuid::Uuid::parse_str(id).map_err(|_| Error::Invalid)?;
        self.post(
            &format!("Items/{id}/Refresh?Recursive=true"),
            &serde_json::json!({}),
        )
        .await
    }

    #[must_use]
    pub fn watch(&self, id: &str) -> String {
        let mut url = self.server.public.clone();
        let params = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("id", id)
            .append_pair("serverId", &self.id)
            .finish();
        url.set_fragment(Some(&format!("/details?{params}")));
        url.into()
    }
}
