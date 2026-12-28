use qbittorrent::Client;

use super::{Error, State, Tracker, Transfer};
use crate::{
    Database, database::torrents::Stage, scheduler::Scheduler, torrents::ownership::destination,
};

pub(super) const KIND: &str = "torrent_recovery";

impl Transfer {
    async fn persist(&mut self, db: &Database) -> sqlx::Result<()> {
        if self.clock.pending_write() {
            if let Some(checkpoint) = self.clock.checkpoint() {
                db.save_checkpoint(&self.job.id, &checkpoint).await?;
            } else {
                db.clear_checkpoint(&self.job.id).await?;
            }
            self.clock.mark_saved();
        }
        Ok(())
    }
}

impl Tracker {
    pub(in crate::torrents) async fn retry(&self, id: &str) -> sqlx::Result<bool> {
        let mut state = self.state.lock().await;
        if state.unavailable || state.disk_full {
            return Ok(false);
        }
        let Some(transfer) = state.transfers.values_mut().find(|t| t.job.id == id) else {
            return Ok(false);
        };
        let Some(p) = transfer
            .progress
            .as_ref()
            .filter(|p| p.torrent.state == "stalledDL")
        else {
            return Ok(false);
        };
        let eligible = transfer.clock.status(p).0;
        if !transfer.clock.expedite() {
            return Ok(false);
        }
        transfer.persist(&self.db).await?;
        self.recovery.enqueue(&transfer.job.hash).await?;
        if eligible
            && let Some(title) = transfer.titles.first()
            && let Some(id) = self.db.request_for(*title).await?
        {
            self.acquisitions
                .schedule(&id, time::OffsetDateTime::now_utc(), None)
                .await?;
        }
        self.changes.send_replace(());
        Ok(true)
    }

    pub(super) fn register_recovery(&self, scheduler: &mut Scheduler, client: Option<Client>) {
        let tracker = self.clone();
        scheduler.register(KIND, move |hash| {
            let tracker = tracker.clone();
            let client = client.clone();
            async move {
                if let Some(client) = client {
                    tracker.recover(&client, &hash).await?;
                }
                Ok(())
            }
        });
    }

    pub(super) async fn observe_progress(&self, state: &mut State, now: i64) -> sqlx::Result<()> {
        // Even an empty incremental reply confirms continued inactivity.
        for transfer in state.transfers.values_mut() {
            let Some(p) = &transfer.progress else {
                continue;
            };
            let stalled = transfer.clock.status(p).0;
            if state.disk_full {
                // Storage pressure is not evidence that the torrent has lost its peers.
                transfer.clock.suspend();
            } else {
                transfer.clock.observe(p, now);
            }

            let completed = p.torrent.state.ends_with("UP");
            let changed = transfer.last_space != Some((p.amount_left, completed));
            let ready = (!stalled && transfer.clock.status(p).0) || (completed && changed);
            // Magnet metadata can report zero remaining before the size is known.
            if changed && !p.torrent.fetching_metadata() {
                self.db
                    .progress_bytes(
                        &transfer.job.id,
                        i64::try_from(p.amount_left).unwrap_or(i64::MAX),
                    )
                    .await?;
                transfer.last_space = Some((p.amount_left, completed));
            }
            if ready
                && let Some(title) = transfer.titles.first()
                && let Some(id) = self.db.request_for(*title).await?
            {
                if completed {
                    self.acquisitions
                        .schedule(&id, time::OffsetDateTime::now_utc(), None)
                        .await?;
                } else {
                    // Restoring an idle clock after restart or an outage can
                    // report the same stall again. Keep its search backoff.
                    self.acquisitions.enqueue(&id).await?;
                }
            }
            let due = transfer.clock.due(p);
            transfer.persist(&self.db).await?;
            if due {
                self.recovery.enqueue(&transfer.job.hash).await?;
            }
        }
        Ok(())
    }

    async fn recover(&self, client: &Client, hash: &str) -> Result<(), Error> {
        let Some(job) = self.db.torrent(hash).await? else {
            return Ok(());
        };
        if self.db.removal_pending(&job.id).await? {
            return Ok(());
        }
        let state = self.state.lock().await;
        let Some(transfer) = state.transfers.get(hash) else {
            return Ok(());
        };
        let Some(p) = &transfer.progress else {
            return Ok(());
        };
        if state.unavailable
            || state.disk_full
            || job.stage != Stage::Managed
            || job.id != transfer.job.id
            || !transfer.clock.due(p)
        {
            return Ok(());
        }
        let remaining = p.amount_left;
        drop(state);

        if !client
            .reannounce_if_unchanged(hash, destination(&job), remaining)
            .await?
        {
            return Ok(());
        }

        // Another sync can finish while the client request is in flight.
        let mut state = self.state.lock().await;
        if let Some(transfer) = state.transfers.get_mut(hash)
            && transfer.job.id == job.id
            && let Some(p) = &transfer.progress
            && p.amount_left == remaining
            && transfer.clock.due(p)
        {
            transfer.clock.recovered(p);
            transfer.persist(&self.db).await?;
            self.changes.send_replace(());
            tracing::info!(
                job_id = job.id,
                "requested fresh peers for stalled transfer"
            );
        }
        Ok(())
    }
}
