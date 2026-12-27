use super::api;
use crate::{Database, database::capacity::estimated_bytes};
use connectrpc::ConnectError;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{sync::Mutex, time::timeout};

#[derive(Default)]
pub(crate) struct Sampler(Arc<Mutex<Option<Load>>>);

struct Load {
    system: sysinfo::System,
    last: Option<Instant>,
    cpu: Option<f32>,
}

impl Sampler {
    async fn load(&self) -> Option<(Option<f32>, u64, u64)> {
        let mut guard = self.0.clone().lock_owned().await;
        tokio::task::spawn_blocking(move || {
            if guard.is_none() {
                *guard = Some(Load {
                    system: sysinfo::System::new().ok()?,
                    last: None,
                    cpu: None,
                });
            }
            let sample = guard.as_mut()?;
            // CPU usage needs two readings. Share the baseline between viewers.
            if sample
                .last
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
            {
                sample.system.refresh_memory();
                sample.system.refresh_cpu_usage();
                if sample.last.is_some() && !sample.system.cpus().is_empty() {
                    sample.cpu = Some(sample.system.global_cpu_usage());
                }
                sample.last = Some(Instant::now());
            }
            Some((
                sample.cpu,
                sample.system.total_memory(),
                sample.system.available_memory(),
            ))
        })
        .await
        .ok()
        .flatten()
    }

    pub(super) async fn read(
        &self,
        db: &Database,
        info: api::SystemInfo,
    ) -> api::GetResourcesResponse {
        let limit = Duration::from_secs(2);
        let (load, storage, reserved) = tokio::join!(
            timeout(limit, self.load()),
            timeout(limit, db.storage.volumes()),
            timeout(limit, db.reserved_bytes())
        );
        let mut result = api::GetResourcesResponse {
            info: info.into(),
            ..Default::default()
        };
        if let Ok(Some((cpu, total, available))) = load {
            result.cpu_percent = cpu;
            if total > 0 {
                result.total_memory = Some(total);
                result.available_memory = Some(available);
            }
        }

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
