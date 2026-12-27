use super::{Deployment, Settings, api};
use crate::indexers::Kind;
use connectrpc::ConnectError;
use std::{num::NonZeroU16, time::Duration};

#[cfg(test)]
mod tests;

pub(super) fn details(
    deployment: &Deployment,
    settings: &Settings,
    saved: &serde_json::Value,
) -> api::GetSettingsResponse {
    let path = |key| saved.pointer(key)?.as_str().map(str::to_owned);
    let mut result = api::GetSettingsResponse {
        host: settings.server.host.clone(),
        port: settings.server.port.into(),
        media: settings.indexers.media.clone(),
        tmdb_configured: settings.tmdb.key.is_some(),
        jellyfin_media: path("/jellyfin/paths/remote"),
        torrent_remote: path("/qbittorrent/paths/remote"),
        usenet_complete: path("/sabnzbd/complete"),
        usenet_remote: path("/sabnzbd/remote"),
        flaresolverr_configured: settings.indexers.flaresolverr.is_some(),
        ..Default::default()
    };
    for key in [
        "retention",
        "history",
        "adult",
        "server.host",
        "server.port",
        "indexers.media",
        "indexers.flaresolverr",
        "jellyfin.paths",
        "qbittorrent",
        "sabnzbd",
        "tmdb.key",
    ] {
        if let Some(source) = deployment.managed_by(key) {
            result.managed_by.insert(key.to_owned(), source.to_owned());
        }
    }

    for (id, config) in &settings.indexers.sources {
        let key = format!("indexers.sources.{id}");
        if let Some(source) = deployment.managed_by(&key) {
            result.managed_by.insert(key, source.to_owned());
        }
        let kind = match config.kind {
            Kind::Nzbgeek => "nzbgeek",
            Kind::Newznab => "newznab",
            Kind::Torznab => "torznab",
            Kind::Cardigann => "cardigann",
        };
        result.source_kinds.insert(id.clone(), kind.to_owned());
        if config.flaresolverr {
            result.solver_sources.push(id.clone());
        }
    }
    result
}

pub(super) async fn check_tmdb(
    key: &str,
    metrics: &crabber_http::Metrics,
) -> Result<(), ConnectError> {
    let invalid = || ConnectError::invalid_argument("Check the TMDB v3 API key");
    let key = tmdb::ApiKey::parse(key.to_owned()).ok_or_else(invalid)?;
    let limits = crabber_http::Limits::metadata(NonZeroU16::MIN, Duration::from_millis(100));
    let client = tmdb::Client::new(key, limits, metrics)
        .map_err(|_| ConnectError::unavailable("TMDB unavailable"))?;
    client
        .list(
            tmdb::Feed::TrendingMovies,
            time::OffsetDateTime::now_utc().date(),
        )
        .await
        .map_err(|_| invalid())?;
    Ok(())
}
