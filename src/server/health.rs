use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use axum::{Router, extract::State, http::StatusCode, routing::get};

use crate::database::Database;

#[derive(Clone, Default)]
pub(super) struct Readiness(Arc<AtomicBool>);

impl Readiness {
    pub(super) fn set(&self, ready: bool) {
        self.0.store(ready, Ordering::Relaxed);
    }

    pub(super) fn status(&self) -> StatusCode {
        if self.0.load(Ordering::Relaxed) {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}

pub(super) fn routes(readiness: Readiness, database: Arc<Database>) -> Router {
    Router::new()
        .route("/health/live", get(|| async { StatusCode::OK }))
        .route("/health/ready", get(ready))
        .with_state((readiness, database))
}

async fn ready(State((readiness, database)): State<(Readiness, Arc<Database>)>) -> StatusCode {
    if readiness.status() != StatusCode::OK || !database.available().await {
        return StatusCode::SERVICE_UNAVAILABLE;
    }

    // Shutdown may have started while awaiting SQLite.
    readiness.status()
}

#[cfg(test)]
mod tests {
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    use super::*;

    async fn assert_probes(app: &Router, expected: StatusCode) {
        for (path, status) in [
            ("/health/live", StatusCode::OK),
            ("/health/ready", expected),
        ] {
            let request = Request::get(path).body(Body::empty()).unwrap();
            let response = app.clone().oneshot(request).await.unwrap();

            assert_eq!(response.status(), status, "{path}");
            let body = axum::body::to_bytes(response.into_body(), 0).await.unwrap();
            assert!(body.is_empty());
        }
    }

    #[tokio::test]
    async fn a_replacement_mount_stays_unready_until_the_original_returns() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let media = dir.path().join("media");
        let offline = dir.path().join("offline");
        let mut db = Database::open(&dir.path().join("crabber.db")).await?;
        db.storage.configure([("qBittorrent", media.clone())]);
        let db = Arc::new(db);
        let readiness = Readiness::default();
        readiness.set(true);
        let app = routes(readiness, db.clone());

        assert_probes(&app, StatusCode::SERVICE_UNAVAILABLE).await;
        std::fs::create_dir(&media)?;
        assert_probes(&app, StatusCode::OK).await;
        assert!(db.storage.volumes().await[0].1.is_some());
        std::fs::rename(&media, &offline)?;
        assert_probes(&app, StatusCode::SERVICE_UNAVAILABLE).await;

        std::fs::create_dir(&media)?;
        assert_probes(&app, StatusCode::SERVICE_UNAVAILABLE).await;
        assert!(db.storage.volumes().await[0].1.is_none());
        std::fs::rename(&media, dir.path().join("replacement"))?;
        std::fs::rename(offline, media)?;
        assert_probes(&app, StatusCode::OK).await;
        db.close().await;
        Ok(())
    }

    #[tokio::test]
    async fn liveness_is_independent_of_readiness() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let db = Arc::new(Database::open(&dir.path().join("crabber.db")).await?);
        let readiness = Readiness::default();
        let app = routes(readiness.clone(), db.clone());
        assert_probes(&app, StatusCode::SERVICE_UNAVAILABLE).await;

        readiness.set(true);
        assert_probes(&app, StatusCode::OK).await;

        readiness.set(false);
        assert_probes(&app, StatusCode::SERVICE_UNAVAILABLE).await;

        db.close().await;
        readiness.set(true);
        assert_probes(&app, StatusCode::SERVICE_UNAVAILABLE).await;
        Ok(())
    }
}
