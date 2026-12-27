use super::Library;
use crate::{Database, media::TitleId};
use anyhow::{Context, Result};
use std::{collections::HashMap, time::Duration};
use tokio::{sync::Mutex, time::Instant};

pub(super) type Refreshes = Mutex<HashMap<String, Instant>>;

fn next(age: i64) -> Option<i64> {
    [10, 30, 60, 90, 120, super::INDEXING_DEADLINE]
        .into_iter()
        .find(|&at| at > age)
}

pub(super) async fn check(db: &Database, key: &str) -> Result<()> {
    let Some(library) = db.library.get() else {
        return Ok(());
    };
    let Some((revision, age)) = db.library_check(key).await? else {
        return Ok(());
    };
    let title = TitleId::Media(key.parse()?);
    if db.jellyfin_item(title).await?.is_some() {
        return Ok(());
    }
    let Some(path) = db.published_path(title).await? else {
        return Ok(());
    };

    if library.lookup(db, title, Some(&path)).await?.is_some() {
        return Ok(());
    }
    let Some(offset) = next(age) else {
        return Ok(());
    };
    if age >= 120 && db.published_path(title).await?.as_ref() == Some(&path) {
        library.refresh_containing(db, &path).await?;
    }
    db.advance_library_check(revision, offset).await?;
    Ok(())
}

fn contains(root: &str, path: &str) -> bool {
    let root = root.trim_end_matches(['/', '\\']);
    !root.is_empty()
        && path
            .strip_prefix(root)
            .is_some_and(|tail| tail.starts_with('/'))
}

impl Library {
    async fn refresh_containing(&self, db: &Database, path: &str) -> Result<()> {
        let path = path.replace('\\', "/");
        // A season pack can have dozens of pending episodes. Reuse a recent
        // successful scan of the same folder instead of queuing one per file.
        let mut recent = self.refreshes.lock().await;
        recent.retain(|_, at| at.elapsed() < Duration::from_secs(120));
        if recent.keys().any(|root| contains(root, &path)) {
            return Ok(());
        }

        let folders = self
            .request(db, |client| async move { client.libraries().await })
            .await?;
        let (root, id) = folders
            .iter()
            .flat_map(|folder| {
                folder
                    .locations
                    .iter()
                    .map(|root| (root.replace('\\', "/"), &folder.item_id))
            })
            .filter(|(root, _)| contains(root, &path))
            .max_by_key(|(root, _)| root.len())
            .context("No Jellyfin library contains the published file")?;
        self.request(db, |client| async move { client.refresh_library(id).await })
            .await?;
        recent.insert(root, Instant::now());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_checks_skip_missed_slots_and_stop_at_deadline() {
        assert_eq!(next(61), Some(90));
        assert_eq!(next(119), Some(120));
        assert_eq!(next(120), Some(300));
        assert_eq!(next(305), None);
    }

    #[tokio::test]
    async fn missing_pack_refreshes_only_the_containing_library_once() -> Result<()> {
        use crate::{
            library::tests::account_fixture,
            scheduler::{Scheduler, SchedulerMetrics},
        };
        use axum::{
            http::{StatusCode, Uri},
            routing::{get, post},
        };
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        };

        let temp = tempfile::tempdir()?;
        let db = Arc::new(Database::open(&temp.path().join("db")).await?);
        let scans = Arc::new(AtomicUsize::new(0));
        let count = scans.clone();
        let folders = serde_json::json!([
            {"Name": "Movies", "ItemId": "other", "Locations": ["/media/movies"]},
            {"Name": "TV", "ItemId": "213b69d361905f9faed1c7eb7dbbfe3b", "Locations": ["/media/shows"]}
        ]);
        let routes = account_fixture(&db, Arc::default())
            .await?
            .route(
                "/jf/Library/VirtualFolders",
                get(move || async move { folders.to_string() }),
            )
            .route(
                "/jf/Items/213b69d361905f9faed1c7eb7dbbfe3b/Refresh",
                post(move |uri: Uri| {
                    assert_eq!(uri.query(), Some("Recursive=true"));
                    count.fetch_add(1, Ordering::SeqCst);
                    async { StatusCode::NO_CONTENT }
                }),
            );

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}/jf", listener.local_addr()?);
        tokio::spawn(axum::serve(listener, routes).into_future());

        let mut registry = crate::metrics::registry();
        let metrics = crabber_http::Metrics::register(&mut registry);
        let mut scheduler = Scheduler::new(db.clone(), SchedulerMetrics::register(&mut registry));
        let settings = serde_json::from_value(serde_json::json!({"url":url}))?;
        Library::register(&db, Some(settings), None, &metrics, &mut scheduler).await?;
        let library = db.library.get().unwrap();
        tokio::try_join!(
            library.refresh_containing(&db, "/media/shows/A/E1.mkv"),
            library.refresh_containing(&db, "/media/shows/A/E2.mkv")
        )?;
        assert_eq!(scans.load(Ordering::SeqCst), 1);
        Ok(())
    }

    #[test]
    fn scan_respects_folder_boundaries() {
        assert!(contains("D:/Shows/", "D:/Shows/A/video.mkv"));
        assert!(!contains("/media/movies", "/media/movies-extra/A.mkv"));
        assert!(!contains("", "/media/movies/A.mkv"));
    }
}
