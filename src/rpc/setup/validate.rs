use crate::{Database, configuration::Settings, indexers::Indexers};
use connectrpc::ConnectError;
use std::path::Path;
use znab::Protocol;

fn invalid(message: &'static str) -> ConnectError {
    ConnectError::failed_precondition(message)
}

fn torrent_error(error: &crate::torrents::Error) -> ConnectError {
    use crate::torrents::Error::{Client, UnsafeOutput};
    use qbittorrent::Error::{
        Credentials, Forbidden, InvalidDestination, InvalidResponse, MissingDestination,
        Unauthorized, Unsupported,
    };

    invalid(match error {
        Client(Credentials | Unauthorized) => {
            "Check the qBittorrent username and password or API key"
        }
        Client(Forbidden) => {
            "qBittorrent denied access. Check the API key or Web UI access settings"
        }
        Client(InvalidDestination | MissingDestination) | UnsafeOutput => {
            "Check the folder in qBittorrent. If it runs in Docker, use the path inside the container"
        }
        Client(Unsupported(_)) => "Use qBittorrent 5.2 or newer",
        Client(InvalidResponse) => "Expected the qBittorrent Web API. Check the Web UI URL",
        _ => "Could not reach qBittorrent. Check the Web UI address and port",
    })
}

pub(super) async fn completed_folder(
    input: &super::api::UsenetSetup,
    metrics: &crabber_http::Metrics,
) -> Result<String, ConnectError> {
    let client = sabnzbd::Client::new(&input.url, input.key.clone(), metrics)
        .map_err(|_| invalid("Check the SABnzbd address and API key"))?;
    let detected = client.completed_folder().await.map_err(|_| {
        invalid("Could not read the completed folder. Check the SABnzbd URL and full API key")
    })?;
    resolve_folder(
        input.complete.as_deref(),
        input.remote.as_deref(),
        &detected,
    )
}

fn resolve_folder(
    local: Option<&str>,
    remote: Option<&str>,
    detected: &str,
) -> Result<String, ConnectError> {
    let normalize = |path: &str| path.replace('\\', "/").trim_end_matches('/').to_owned();
    if let Some(expected) = remote.or(local)
        && normalize(expected) != normalize(detected)
    {
        return Err(ConnectError::invalid_argument(format!(
            "SABnzbd saves to {detected}. Leave the completed folder blank to detect it or map the different client path."
        )));
    }
    if remote.is_some() && local.is_none() {
        return Err(invalid("Enter the completed folder as Crabber sees it"));
    }
    Ok(local.unwrap_or(detected).to_owned())
}

async fn writable(path: &Path) -> Result<(), ConnectError> {
    let root = path.to_owned();
    tokio::task::spawn_blocking(move || {
        if !root.is_absolute()
            || root
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
            || fs2::available_space(&root)? == 0
        {
            return Ok(false);
        }
        let probe = tempfile::NamedTempFile::new_in(&root)?;
        probe.close()?;
        Ok::<_, std::io::Error>(true)
    })
    .await
    .ok()
    .and_then(Result::ok)
    .filter(|v| *v)
    .map(|_| ())
    .ok_or_else(|| invalid("Choose a writable absolute media folder with free space"))
}

async fn check_links(from: &Path, to: &Path, message: &'static str) -> Result<(), ConnectError> {
    let source = from.to_owned();
    let target = to.to_owned();
    tokio::task::spawn_blocking(move || {
        // Use private scratch paths on the actual mounts. No media files are opened.
        let probe = tempfile::NamedTempFile::new_in(source)?.into_temp_path();
        let directory = tempfile::tempdir_in(target)?;
        std::fs::hard_link(&probe, directory.path().join("probe"))?;
        directory.close()?;
        probe.close()
    })
    .await
    .map_err(|_| invalid(message))?
    .map_err(|_| invalid(message))
}

pub(super) async fn validate(
    db: &Database,
    login: &jellyfin::Login,
    settings: Settings,
    indexers: &Indexers,
    metrics: &crabber_http::Metrics,
) -> Result<(bool, bool), ConnectError> {
    let torrents = settings.qbittorrent.is_some();
    let usenet = settings.sabnzbd.is_some();
    if settings
        .indexers
        .media
        .as_deref()
        .is_some_and(|p| !Path::new(p).is_absolute())
    {
        return Err(invalid("Choose an absolute media folder"));
    }
    let library = db
        .library
        .get()
        .ok_or_else(|| invalid("Connect Jellyfin"))?;
    let locations = login
        .client
        .libraries()
        .await
        .map_err(|_| invalid("Check Jellyfin administrator access"))?;
    library
        .verify_account(db)
        .await
        .map_err(|_| invalid("Check Jellyfin service access"))?;
    let mapping = settings
        .jellyfin
        .ok_or_else(|| invalid("Connect Jellyfin"))?;
    let root = settings
        .indexers
        .media
        .as_deref()
        .ok_or_else(|| invalid("Choose a media folder"))?;
    writable(Path::new(root)).await?;
    let organized = Path::new(root).join("library");
    for (folder, kind) in [("movies", "movies"), ("shows", "tvshows")] {
        if !locations.iter().any(|library| {
            library.collection_type.as_deref() == Some(kind)
                && mapping.covers(&organized.join(folder), std::slice::from_ref(library))
        }) {
            return Err(invalid(
                "Connect Jellyfin to library/movies and library/shows inside the media folder",
            ));
        }
    }

    if let Some(client) = settings.qbittorrent {
        for folder in ["movies", "shows"] {
            check_links(
                &Path::new(root).join(folder),
                &organized.join(folder),
                "Keep qBittorrent’s movies and shows folders on the same writable filesystem as their matching library folders. Hard links must be supported.",
            ).await?;
        }
        client
            .validate(root, metrics)
            .await
            .map_err(|error| torrent_error(&error))?;
    }
    if let Some(client) = settings.sabnzbd {
        writable(&client.complete).await?;
        for folder in ["movies", "shows"] {
            check_links(
                &client.complete,
                &organized.join(folder),
                "Keep the SABnzbd completed folder and both library folders on the same writable filesystem. Hard links must be supported.",
            ).await?;
        }

        client
            .validate(metrics)
            .await
            .map_err(|_| invalid("Check SABnzbd credentials and completed folder"))?;
    }
    let protocols = check_sources(indexers, settings.indexers).await?;
    if torrents && !protocols.contains(&Protocol::Torrent) {
        return Err(invalid("Add a torrent indexer"));
    }
    if usenet && !protocols.contains(&Protocol::Usenet) {
        return Err(invalid("Add a Usenet indexer"));
    }
    Ok((torrents, usenet))
}

pub(super) async fn check_sources(
    indexers: &Indexers,
    settings: crate::indexers::Settings,
) -> Result<Vec<Protocol>, ConnectError> {
    indexers
        .validate_sources(settings)
        .await
        .map_err(|(name, error)| {
            let reason = match error {
                znab::Error::Credentials => {
                    "Access denied. Check the credentials and site permissions."
                }
                znab::Error::Limited => "Search limit reached. Try again later.",
                znab::Error::Invalid => {
                    "Check the site address and settings. Crabber couldn’t read the search results."
                }
                znab::Error::Unsupported => {
                    "This search isn’t supported by the current site definition."
                }
                znab::Error::Unavailable => {
                    "The test search failed. Check the site address or try another indexer."
                }
            };
            ConnectError::failed_precondition(format!("{name} — {reason}"))
        })
}

#[cfg(test)]
mod tests {
    use super::resolve_folder;

    #[test]
    fn detected_folder_must_match_the_client_side_of_a_mapping() {
        let detected = "/media/usenet";
        assert_eq!(resolve_folder(None, None, detected).unwrap(), detected);
        assert!(resolve_folder(Some("/media"), None, detected).is_err());
        assert!(resolve_folder(None, Some(detected), detected).is_err());
        assert_eq!(
            resolve_folder(Some("D:/nzb"), Some("/media/usenet/"), detected).unwrap(),
            "D:/nzb"
        );
        assert!(resolve_folder(Some("D:/nzb"), Some("/other"), detected).is_err());
    }
}
