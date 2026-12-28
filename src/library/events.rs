use super::{Database, matching};
use crate::media::TitleId;
use anyhow::Result;
use std::{collections::BTreeSet, time::Duration};
use tokio::time::{Instant, sleep};

/// The server owns this future. Dropping it during shutdown closes the socket.
pub(crate) async fn listen(db: &Database) {
    let Some(library) = db.library.get() else {
        return std::future::pending().await;
    };
    let mut delay = 1;
    let mut next_poll = Instant::now();
    loop {
        if let Ok(session) = library.background(db).await {
            if let Ok(mut events) = session.client.events().await {
                tracing::info!("Jellyfin event stream connected");
                recover(db).await;
                loop {
                    tokio::select! {
                        () = library.reconnect.notified() => break,
                        change = events.next_change() => {
                            let Ok(change) = change else { break };
                            delay = 1;
                            let mut ids = change.items_added;
                            ids.extend(change.items_updated);
                            ids.extend(change.items_removed);
                            check_batches(db, &ids).await;
                            for id in ids.into_iter().chain(change.playback_changed) {
                                if db.playback_changed(&id).await.is_err(){
                                    tracing::warn!("Could not schedule playback check");
                                }
                            }
                        }
                    }
                }
            }

            // An expired socket can close without an HTTP status. Check the
            // account before treating an empty scoped query as a removal.
            match session.client.check_account(&session.id).await {
                Err(jellyfin::Error::Credentials | jellyfin::Error::Identity) => {
                    library.invalidate(&session).await;
                }
                Ok(()) if Instant::now() >= next_poll => {
                    recover(db).await;
                    next_poll = Instant::now() + Duration::from_mins(1);
                }
                _ => {}
            }
        }

        tracing::warn!(retry_seconds = delay, "Jellyfin event stream unavailable");
        tokio::select! {
            () = library.reconnect.notified() => delay = 1,
            () = sleep(Duration::from_secs(delay)) => delay = (delay * 2).min(60),
        }
    }
}

pub(crate) async fn recover(db: &Database) {
    if let Ok(ids) = db.tracked_items().await {
        check_batches(db, &ids).await;
    }
}

async fn check_batches(db: &Database, ids: &[String]) {
    for batch in ids.chunks(100) {
        if recheck(db, batch).await.is_err() {
            tracing::warn!("Jellyfin library changes could not be verified");
        }
    }
}

pub(super) async fn recheck(db: &Database, ids: &[String]) -> Result<()> {
    let Some(library) = db.library.get() else {
        return Ok(());
    };
    let current = library
        .request(db, |client| async move { client.by_ids(ids).await })
        .await?;
    for entry in &current {
        if !matches!(entry.kind.as_str(), "Movie" | "Episode") {
            continue;
        }
        let mut candidates = BTreeSet::new();
        for (system, value) in &entry.provider_ids {
            candidates.extend(
                db.provider_titles(&system.to_ascii_lowercase(), value)
                    .await?,
            );
        }
        for candidate in candidates {
            let id = TitleId::Media(candidate.parse()?);
            if let Some(title) = db.title(id).await?
                && let Some(kind) = matching::kind(title.item)
                && matching::playable(entry, kind)
                && matching::shared(&title, entry) == Some(true)
                && db.jellyfin_item(id).await?.is_none()
            {
                db.match_jellyfin(id, &entry.id).await?;
            }
        }
    }

    for id in ids {
        if current.iter().any(|e| e.id == *id) {
            continue;
        }
        for title in db.affected_titles(id).await? {
            if let Ok(media) = title.parse()
                && let Some(job) = db.request_for(media).await?
            {
                if let Some(transfer) = db.current_transfer(&job).await?
                    && transfer.state != "Removing"
                {
                    let (kind, scope) = transfer
                        .hash
                        .as_deref()
                        .map_or(("sabnzbd", transfer.id.as_str()), |hash| {
                            ("torrent_ownership", hash)
                        });
                    db.schedule_job(
                        kind,
                        scope,
                        time::OffsetDateTime::now_utc().unix_timestamp(),
                        None,
                        true,
                    )
                    .await?;
                }
                db.schedule_job(
                    "acquisition",
                    &job,
                    time::OffsetDateTime::now_utc().unix_timestamp(),
                    None,
                    true,
                )
                .await?;
                library.changed.notify_one();
            }
        }
        db.unmatch_jellyfin(id).await?;
    }
    Ok(())
}
