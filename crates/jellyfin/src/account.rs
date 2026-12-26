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
    /// Promote only the verified legacy account during an administrator sign-in.
    /// # Errors
    /// Rejects different servers, users, disabled accounts and unexpected policies.
    pub async fn upgrade_service(
        &self,
        server: &str,
        id: &str,
        name: &str,
        password: &str,
    ) -> Result<(), Error> {
        if !self.administrator
            || self.client.id != server
            || self.user_id == id
            || Uuid::parse_str(id).is_err()
        {
            return Err(Error::Identity);
        }

        let legacy = self.client.server.login(server, name, password).await?;
        let verified = legacy.client.service_policy(id).await;
        let _ = legacy.client.logout().await;
        let mut policy = verified?;
        if legacy.user_id != id || policy["IsAdministrator"] != legacy.administrator {
            return Err(Error::Identity);
        }
        // A crash after promotion can leave the old encrypted record in place.
        if !legacy.administrator {
            policy["IsAdministrator"] = json!(true);
            self.client
                .post(&format!("Users/{id}/Policy"), &policy)
                .await?;
        }
        Ok(())
    }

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
        policy["IsAdministrator"] = json!(true);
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
    /// Rejects a different server, substituted account or missing administrator privileges.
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
        if !login.administrator || login.user_id != user_id {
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
    /// Require a hidden, enabled service administrator.
    pub async fn check_account(&self, expected: &str) -> Result<(), Error> {
        if self.service_policy(expected).await?["IsAdministrator"] != true {
            return Err(Error::Identity);
        }
        Ok(())
    }

    async fn service_policy(&self, expected: &str) -> Result<Value, Error> {
        if self.server.identity().await? != self.id {
            return Err(Error::Identity);
        }

        let User { id, policy } = self.get("Users/Me", &()).await?;
        if id != expected
            || policy["IsHidden"] != true
            || policy["IsDisabled"] != false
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
        Ok(policy)
    }
}
