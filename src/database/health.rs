use super::Database;
use std::{path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::Mutex;

#[derive(Default)]
pub(crate) struct Storage(Arc<Mutex<Vec<Root>>>);

struct Root {
    client: &'static str,
    path: PathBuf,
    identity: Option<file_id::FileId>,
}

impl Root {
    fn available(&mut self) -> bool {
        if !self.path.is_dir() {
            return false;
        }
        let Ok(current) = file_id::get_file_id(&self.path) else {
            return false;
        };
        *self.identity.get_or_insert(current) == current
    }
}

impl Storage {
    pub(crate) fn configure(&mut self, paths: impl IntoIterator<Item = (&'static str, PathBuf)>) {
        let roots = paths
            .into_iter()
            .map(|(client, path)| Root {
                client,
                path,
                identity: None,
            })
            .collect();
        self.0 = Arc::new(Mutex::new(roots));
    }

    pub(crate) async fn volumes(&self) -> Vec<(&'static str, Option<fs2::FsStats>)> {
        let mut roots = self.0.clone().lock_owned().await;
        tokio::task::spawn_blocking(move || {
            roots
                .iter_mut()
                .map(|root| {
                    let stats = if root.available() {
                        fs2::statvfs(&root.path).ok()
                    } else {
                        None
                    };
                    (root.client, stats)
                })
                .collect()
        })
        .await
        .unwrap_or_default()
    }

    async fn available(&self) -> bool {
        let mut roots = self.0.clone().lock_owned().await;
        if roots.is_empty() {
            return true;
        }

        // Hold the lock in the worker. A stalled mount must not consume another
        // blocking thread for each probe that arrives after the timeout.
        tokio::task::spawn_blocking(move || roots.iter_mut().all(Root::available))
            .await
            .unwrap_or(false)
    }
}

impl Database {
    pub(crate) async fn health(&self) -> (bool, bool) {
        let deadline = Duration::from_secs(2);
        let (database, storage) = tokio::join!(
            self.sqlite_available(),
            tokio::time::timeout(deadline, self.storage.available())
        );
        (database, storage.unwrap_or(false))
    }

    pub(crate) async fn available(&self) -> bool {
        self.health().await == (true, true)
    }
}
