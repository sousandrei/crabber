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

pub(super) async fn validate(
    db: &Database,
    login: &jellyfin::Login,
    settings: Settings,
    indexers: &Indexers,
    metrics: &crabber_http::Metrics,
) -> Result<(bool, bool), ConnectError> {
    let torrents = settings.qbittorrent.is_some();
    let usenet = settings.sabnzbd.is_some();
    if !torrents && !usenet {
        return Err(invalid("Configure qBittorrent or SABnzbd"));
    }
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
    let check = |root: &Path| mapping.covers(root, &locations);

    if let Some(client) = settings.qbittorrent {
        let root = settings
            .indexers
            .media
            .as_deref()
            .ok_or_else(|| invalid("Choose a torrent media folder"))?;
        writable(Path::new(root)).await?;
        if !check(Path::new(root)) {
            return Err(invalid("Map the torrent destination to a Jellyfin library"));
        }
        client
            .validate(root, metrics)
            .await
            .map_err(|error| torrent_error(&error))?;
    }
    if let Some(client) = settings.sabnzbd {
        writable(&client.complete).await?;
        if !check(&client.complete) {
            return Err(invalid("Map completed NZBs to a Jellyfin library"));
        }
        client
            .validate(metrics)
            .await
            .map_err(|_| invalid("Check SABnzbd credentials and completed folder"))?;
    }
    let protocols = indexers
        .validate_sources(settings.indexers)
        .await
        .map_err(|_| invalid("Check indexer addresses, credentials and capabilities"))?;
    if torrents && !protocols.contains(&Protocol::Torrent) {
        return Err(invalid("Add a torrent indexer"));
    }
    if usenet && !protocols.contains(&Protocol::Usenet) {
        return Err(invalid("Add a Usenet indexer"));
    }
    Ok((torrents, usenet))
}
