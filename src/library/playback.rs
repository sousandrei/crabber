use super::{Database, Library};
use crate::configuration::History;
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

pub(crate) struct Target {
    pub item: String,
    pub path: String,
    pub requester: Option<String>,
    pub completed: i64,
}

impl Library {
    pub(crate) async fn history(
        &self,
        db: &Database,
        targets: &[Target],
    ) -> Result<Vec<Option<i64>>> {
        let session = self.background(db).await?;
        let service = &session.id;
        self.request(db, |client| async move {
            client.check_account(service).await?;
            let requester_only = matches!(db.history.get(), Some(History::Requester));
            let users = if requester_only {
                targets
                    .iter()
                    .map(|t| t.requester.clone().context("missing requester"))
                    .collect::<Result<BTreeSet<_>>>()?
            } else {
                client
                    .users()
                    .await?
                    .into_iter()
                    .filter(|id| id != service)
                    .collect()
            };
            ensure!(!users.is_empty(), "no viewing accounts");

            let mut watched = vec![None; targets.len()];
            for user in users {
                let mut selected = BTreeMap::new();
                for (i, t) in targets.iter().enumerate() {
                    if !requester_only || t.requester.as_ref() == Some(&user) {
                        ensure!(
                            selected.insert(t.item.clone(), i).is_none(),
                            "ambiguous Jellyfin item"
                        );
                    }
                }
                let ids: Vec<_> = selected.keys().cloned().collect();
                for chunk in ids.chunks(100) {
                    for entry in client.history(&user, chunk).await? {
                        let i = selected[&entry.id];
                        ensure!(entry.path == targets[i].path, "Jellyfin path mismatch");
                        if entry.user_data.played {
                            let raw = entry
                                .user_data
                                .last_played_date
                                .context("missing watch time")?;
                            let at = OffsetDateTime::parse(&raw, &Rfc3339)?.unix_timestamp();
                            // Viewing a previous copy must not shorten a fresh download's lifetime.
                            if at >= targets[i].completed {
                                watched[i] = watched[i].max(Some(at));
                            }
                        }
                    }
                }
            }
            Ok::<_, anyhow::Error>(watched)
        })
        .await
    }

    pub(crate) async fn playing(&self, db: &Database, targets: &[Target]) -> Result<bool> {
        let active = self
            .request(db, |client| async move { client.playing().await })
            .await?;
        Ok(active
            .iter()
            .any(|id| targets.iter().any(|t| t.item == *id)))
    }
}

impl Database {
    // Cleanup can be retried long after intent was cleared. The guard survives
    // removal of the selection and disappears with the client job.
    pub(crate) async fn removal_safe(&self, job: &str) -> Result<bool> {
        let Some(raw) = self.removal_guard(job).await? else {
            return Ok(true);
        };
        let items: Vec<String> = serde_json::from_str(&raw)?;
        ensure!(!items.is_empty(), "missing playback guard");
        let library = self.library.get().context("Jellyfin unavailable")?;
        let active = library
            .request(self, |client| async move { client.playing().await })
            .await?;
        Ok(!active.iter().any(|id| items.contains(id)))
    }
}
