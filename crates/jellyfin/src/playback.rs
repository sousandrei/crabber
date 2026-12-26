use super::{Client, Error, Identity};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Session {
    now_playing_item: Option<Identity>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct HistoryItem {
    pub id: String,
    pub path: String,
    pub user_data: UserData,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct UserData {
    pub played: bool,
    pub last_played_date: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Page {
    items: Vec<HistoryItem>,
    total_record_count: usize,
}

impl Client {
    /// # Errors
    /// Requires administrator access to the full user list.
    pub async fn users(&self) -> Result<Vec<String>, Error> {
        let users: Vec<Identity> = self.get("Users", &()).await?;
        Ok(users.into_iter().map(|u| u.id).collect())
    }

    /// Includes paused sessions. Missing playback data cannot confirm inactivity.
    /// # Errors
    /// Returns authentication, transport or decoding failures.
    pub async fn playing(&self) -> Result<Vec<String>, Error> {
        let sessions: Vec<Session> = self.get("Sessions", &()).await?;
        Ok(sessions
            .into_iter()
            .filter_map(|s| s.now_playing_item.map(|item| item.id))
            .collect())
    }

    /// Fetch history for one user's selected items only.
    /// # Errors
    /// Rejects missing or partial batches so callers can defer expiry.
    pub async fn history(&self, user: &str, ids: &[String]) -> Result<Vec<HistoryItem>, Error> {
        if user.is_empty()
            || ids.is_empty()
            || ids.iter().any(|id| id.is_empty() || id.contains(','))
        {
            return Err(Error::Invalid);
        }
        let page: Page = self
            .get(
                "Items",
                &[
                    ("recursive", "true"),
                    ("ids", &ids.join(",")),
                    ("userId", user),
                    ("fields", "Path"),
                    ("enableUserData", "true"),
                    ("enableImages", "false"),
                ],
            )
            .await?;
        if page.total_record_count != ids.len()
            || page.items.len() != ids.len()
            || !ids
                .iter()
                .all(|id| page.items.iter().any(|item| item.id == *id))
        {
            return Err(Error::Unavailable);
        }
        Ok(page.items)
    }
}
