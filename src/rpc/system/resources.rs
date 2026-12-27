use super::api;
use crate::{Database, database::capacity::estimated_bytes};
use connectrpc::ConnectError;
use std::time::Duration;
use tokio::time::timeout;

pub(super) async fn read(db: &Database, info: api::SystemInfo) -> api::GetResourcesResponse {
    let limit = Duration::from_secs(2);
    let (storage, reserved) = tokio::join!(
        timeout(limit, db.storage.volumes()),
        timeout(limit, db.reserved_bytes())
    );
    let mut result = api::GetResourcesResponse {
        info: info.into(),
        ..Default::default()
    };

    if let Ok(Ok(bytes)) = reserved {
        result.database_ready = true;
        result.reserved_bytes = bytes.try_into().ok();
    }

    if let Ok(roots) = storage {
        result.storage_ready = roots.iter().all(|(_, stats)| stats.is_some());
        result.volumes = roots
            .into_iter()
            .map(|(client, stats)| api::MediaVolume {
                client: client.into(),
                total_bytes: stats.as_ref().map(fs2::FsStats::total_space),
                available_bytes: stats.as_ref().map(fs2::FsStats::available_space),
                ..Default::default()
            })
            .collect();
    }
    result
}

pub(super) async fn sizes(
    db: &Database,
    ids: &[&str],
) -> Result<api::GetMediaSizesResponse, ConnectError> {
    let json = serde_json::to_string(ids)
        .map_err(|_| ConnectError::invalid_argument("Invalid media IDs"))?;
    let rows = db
        .media_sizes(&json)
        .await
        .map_err(|_| ConnectError::unavailable("Cannot load file sizes"))?;
    let files = rows
        .into_iter()
        .filter_map(|row| {
            Some(api::MediaFile {
                bytes: estimated_bytes(row.bytes, row.stamp.as_deref())?,
                media_id: row.id,
                download_id: row.job,
                client: if row.torrent {
                    "qBittorrent"
                } else {
                    "SABnzbd"
                }
                .into(),
                ..Default::default()
            })
        })
        .collect();

    Ok(api::GetMediaSizesResponse {
        files,
        ..Default::default()
    })
}
