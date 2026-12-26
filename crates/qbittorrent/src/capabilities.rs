use semver::Version;
use serde::Deserialize;

use super::{Client, DEADLINE, Error};

#[derive(Debug)]
pub struct Capabilities {
    pub application: Version,
    pub web_api: Version,
    /// An effective share limit can delete completed files.
    pub removes_files_at_limit: bool,
}

// Other preferences may include credentials. Never retain the full document.
#[derive(Deserialize)]
struct ShareLimits {
    #[serde(rename = "max_ratio_act")]
    action: i32,
    #[serde(rename = "max_ratio_enabled")]
    ratio: bool,
    #[serde(rename = "max_seeding_time_enabled")]
    seeding_time: bool,
    #[serde(rename = "max_inactive_seeding_time_enabled")]
    inactive_time: bool,
}

impl ShareLimits {
    fn removes_files(&self, overrides: super::Seeding) -> bool {
        // Action 1 removes the torrent alone. Only 3 also removes its files.
        self.action == 3
            && (self.ratio
                || self.seeding_time
                || self.inactive_time
                || overrides != super::Seeding::default())
    }
}

impl Client {
    /// Check whether hitting an inherited or explicit limit can remove the data.
    ///
    /// # Errors
    /// Reports transport errors and malformed preference responses.
    pub async fn removes_files_at_limit(&self) -> Result<bool, Error> {
        let body = self.get("api/v2/app/preferences", 1024 * 1024).await?;
        let limits: ShareLimits =
            serde_json::from_slice(&body).map_err(|_| Error::InvalidResponse)?;
        Ok(limits.removes_files(self.seeding))
    }

    /// Validate the connection and the media root in qBittorrent's filesystem.
    /// The directory probe is read-only and cannot confirm write access.
    ///
    /// # Errors
    /// Returns connection errors or reports an invalid or missing destination.
    pub async fn validate(&self, media_root: &str) -> Result<Capabilities, Error> {
        if media_root.trim().is_empty()
            || media_root.contains('\0')
            || media_root
                .split(['/', '\\'])
                .any(|segment| matches!(segment, "." | ".."))
        {
            return Err(Error::InvalidDestination);
        }

        tokio::time::timeout(DEADLINE, async {
            let info = self.capabilities().await?;
            self.check_directory(media_root).await?;
            Ok(info)
        })
        .await
        .map_err(|_| crabber_http::Error::Deadline)?
    }

    async fn check_directory(&self, media_root: &str) -> Result<(), Error> {
        // The remote OS may use different path syntax from the Crabber host.
        let query = [("dirPath", media_root), ("mode", "dirs")];
        let response = self
            .query("api/v2/app/getDirectoryContent", &query, 1024 * 1024)
            .await;
        let body = match response {
            Err(Error::Http(crabber_http::Error::Status { status, .. })) if status == 400 => {
                return Err(Error::InvalidDestination);
            }
            Err(Error::Http(crabber_http::Error::Status { status, .. })) if status == 404 => {
                return Err(Error::MissingDestination);
            }
            other => other?,
        };
        serde_json::from_slice::<Vec<String>>(&body).map_err(|_| Error::InvalidResponse)?;
        Ok(())
    }

    /// Check compatibility and inherited seeding behavior without changing settings.
    ///
    /// # Errors
    /// Reports authentication, unsupported versions, malformed responses and transport failures.
    pub async fn capabilities(&self) -> Result<Capabilities, Error> {
        tokio::time::timeout(DEADLINE, async {
            let application = self.check().await?;
            let api = self.get("api/v2/app/webapiVersion", 128).await?;
            let web_api = version(&api)?;

            Ok(Capabilities {
                application,
                web_api,
                removes_files_at_limit: self.removes_files_at_limit().await?,
            })
        })
        .await
        .map_err(|_| crabber_http::Error::Deadline)?
    }
}

pub(super) fn version(body: &[u8]) -> Result<Version, Error> {
    let text = std::str::from_utf8(body)
        .map_err(|_| Error::InvalidResponse)?
        .trim();
    Version::parse(text.strip_prefix('v').unwrap_or(text)).map_err(|_| Error::InvalidResponse)
}
