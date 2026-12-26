use super::{Database, matching};
use crate::media::TitleId;
use anyhow::Result;
use std::{collections::BTreeSet, time::Duration};

pub(super) async fn listen(db: &Database, client: &jellyfin::Client) {
    let Some(library) = db.library.get() else {
        return;
    };
    // One active subscription per server even with multiple signed-in administrators.
    let _active = library.listener.lock().await;
    let mut delay = 1;
    loop {
        if let Ok(mut events) = client.events().await {
            if let Ok(ids) = db.tracked_items().await {
                for batch in ids.chunks(100) {
                    if recheck(db, batch).await.is_err() {
                        tracing::warn!("Jellyfin recovery check unavailable");
                    }
                }
            }

            while let Ok(changes) = events.next_change().await {
                delay = 1;
                let mut ids = changes.items_added;
                ids.extend(changes.items_updated);
                ids.extend(changes.items_removed);
                for batch in ids.chunks(100) {
                    if recheck(db, batch).await.is_err() {
                        tracing::warn!("Jellyfin change could not be verified");
                    }
                }
            }
        }
        tokio::time::sleep(Duration::from_secs(delay)).await;
        delay = (delay * 2).min(60);
    }
}

pub(super) async fn recheck(db: &Database, ids: &[String]) -> Result<()> {
    let Some(library) = db.library.get() else {
        return Ok(());
    };
    // A user-scoped event is only a hint. Check against the shared background view.
    let current = library.background(db).await?.by_ids(ids).await?;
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
            if let Some(job) = db.request_for(title.parse()?).await? {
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
