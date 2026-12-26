use super::{Client, Error, Login, Server};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct User {
    id: String,
    policy: Value,
}

const DISABLED: &[&str] = &[
    "IsAdministrator",
    "EnableContentDeletion",
    "EnableContentDownloading",
    "EnableLiveTvManagement",
    "EnableLiveTvAccess",
    "EnableMediaPlayback",
    "EnableAudioPlaybackTranscoding",
    "EnableVideoPlaybackTranscoding",
    "EnablePlaybackRemuxing",
    "EnableSyncTranscoding",
    "EnableMediaConversion",
    "EnableCollectionManagement",
    "EnableSubtitleManagement",
    "EnableLyricManagement",
    "EnableRemoteControlOfOtherUsers",
    "EnableSharedDeviceControl",
    "EnablePublicSharing",
    "EnableAllFolders",
];

impl Login {
    /// Provision a new user without modifying any pre-existing Jellyfin account.
    /// # Errors
    /// Requires an administrator and at least one video library.
    pub async fn create_account(&self, name: &str, password: &str) -> Result<String, Error> {
        if !self.administrator || password.is_empty() {
            return Err(Error::Credentials);
        }
        let libraries = self.client.libraries().await?;
        let folders: Vec<_> = libraries
            .iter()
            .filter(|l| {
                matches!(
                    l.collection_type.as_deref(),
                    None | Some("" | "movies" | "tvshows" | "homevideos" | "mixed")
                )
            })
            .map(|l| &l.item_id)
            .collect();
        if folders.is_empty() {
            return Err(Error::Invalid);
        }

        let reply = self
            .client
            .server
            .http
            .post_document(
                "Users/New",
                &json!({"Name":name,"Password":password}),
                self.client.headers.clone(),
                super::LIMIT,
            )
            .await?;
        let User { id, mut policy } =
            serde_json::from_slice(&reply.body).map_err(|_| Error::Invalid)?;
        if Uuid::parse_str(&id).is_err()
            || !policy.is_object()
            || policy["IsAdministrator"] != false
        {
            return Err(Error::Invalid);
        }
        for flag in DISABLED {
            policy[*flag] = json!(false);
        }
        policy["IsHidden"] = json!(true);
        policy["EnabledFolders"] = json!(folders);
        policy["EnableContentDeletionFromFolders"] = json!([]);
        policy["SyncPlayAccess"] = json!("None");
        self.client
            .post(&format!("Users/{id}/Policy"), &policy)
            .await?;
        Ok(id)
    }
}

impl Server {
    /// Sign in using a stable device ID for this installation only.
    /// # Errors
    /// Rejects a different server, substituted account or elevated permissions.
    pub async fn service_login(
        &self,
        server: &str,
        user_id: &str,
        name: &str,
        password: &str,
    ) -> Result<Client, Error> {
        let device = format!(
            "crabber-{}",
            Uuid::parse_str(user_id)
                .map_err(|_| Error::Invalid)?
                .simple()
        );
        let login = self.authenticate(server, name, password, &device).await?;
        if login.administrator || login.user_id != user_id {
            let _ = login.client.logout().await;
            return Err(Error::Identity);
        }
        if let Err(error) = login.client.check_account(user_id).await {
            let _ = login.client.logout().await;
            return Err(error);
        }
        Ok(login.client)
    }
}

impl Client {
    /// # Errors
    /// Only a hidden, enabled and restricted service account is suitable.
    pub async fn check_account(&self, expected: &str) -> Result<(), Error> {
        if self.server.identity().await? != self.id {
            return Err(Error::Identity);
        }

        let User { id, policy } = self.get("Users/Me", &()).await?;
        if id != expected
            || policy["IsHidden"] != true
            || policy["IsDisabled"] != false
            || policy["IsAdministrator"] != false
            || policy["EnableContentDeletion"] != false
            || policy["EnableAllFolders"] != false
            || policy["EnabledFolders"]
                .as_array()
                .is_none_or(Vec::is_empty)
            || policy["EnableContentDeletionFromFolders"]
                .as_array()
                .is_some_and(|v| !v.is_empty())
            || DISABLED.iter().any(|key| policy[*key] == true)
        {
            return Err(Error::Identity);
        }
        Ok(())
    }
}
