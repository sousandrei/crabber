use super::{Error, Manager, Title, progress};
use crate::database::nzb::Job;
use sabnzbd::{Observation, Slot};
use time::OffsetDateTime;

pub(super) fn terminal(state: &str) -> bool {
    matches!(
        state,
        "Completed" | "Needs replacement" | "Failed" | "Unverified"
    )
}

pub(super) fn failed(message: &str) -> &'static str {
    let lower = message.to_ascii_lowercase();
    if [
        "not enough repair blocks",
        "missing articles",
        "not enough articles",
        "unrepairable",
        "too many missing",
        "not enough par2",
    ]
    .iter()
    .any(|hint| lower.contains(hint))
    {
        "Needs replacement"
    } else {
        "Failed"
    }
}

impl Manager {
    pub(super) async fn refresh(&self, id: &str) -> Result<(), Error> {
        let Some(job) = self.db.nzb_job(id).await? else {
            return Ok(());
        };
        let titles = self.db.nzb_titles(id).await?;
        if terminal(&job.state) && !job.removing {
            self.feed
                .publish(id, &titles, Some(progress::status(&job.state, None)));
            return Ok(());
        }
        let result = self.sync(&job, &titles).await;
        if let Err(error) = &result {
            self.counters.lock().await.remove(id);
            let state = match error {
                Error::Client(sabnzbd::Error::Credentials) => Some("Invalid credentials"),
                Error::Client(_) => None,
                Error::Pending => Some("Checking"),
                _ => Some("Storage unavailable"),
            };
            self.feed
                .publish(id, &titles, state.map(|s| progress::status(s, None)));
        }
        result
    }

    async fn sync(&self, job: &Job, titles: &[Title]) -> Result<(), Error> {
        let id = &job.id;
        let name = format!("crabber-{id}");
        let counter = if job.removing {
            None
        } else {
            self.counters.lock().await.get(id).copied()
        };
        let observed = self
            .client
            .observe(job.client_id.as_deref(), &name, counter)
            .await?;
        if job.removing {
            self.cleanup(job, titles, &name, observed).await?;
            self.counters.lock().await.remove(id);
            self.feed.forget(id);
            if let Some(title) = titles.first()
                && let Some(request) = self.db.request_for(title.id).await?
            {
                self.acquisitions.enqueue(&request).await?;
            }
            return Ok(());
        }

        let mut next = None;
        match observed {
            Observation::Unchanged => next = counter,
            Observation::Missing => {
                self.feed.publish(
                    id,
                    titles,
                    Some(progress::status(
                        if job.client_id.is_some() {
                            "Missing"
                        } else {
                            "Submission uncertain"
                        },
                        None,
                    )),
                );
            }
            Observation::Queue(slot) => self.record(job, titles, &slot, &slot.status).await?,
            Observation::History(slot, stamp) => {
                let state = match slot.status.as_str() {
                    "Completed" => match self.verify(job, &name, &slot).await {
                        Ok(()) => "Completed",
                        Err(Error::Coverage) => "Unverified",
                        Err(e) => return Err(e),
                    },
                    "Failed" => failed(&slot.fail_message),
                    other => other,
                };
                self.record(job, titles, &slot, state).await?;
                if terminal(state) {
                    self.counters.lock().await.remove(id);
                    return Ok(());
                }
                next = Some(stamp);
            }
        }
        let mut counters = self.counters.lock().await;
        if let Some(value) = next {
            counters.insert(id.clone(), value);
        } else {
            counters.remove(id);
        }
        drop(counters);

        let seconds = if self.feed.visible(id) { 2 } else { 30 };
        if self.db.nzb_job(id).await?.is_some_and(|j| j.removing) {
            return Err(Error::Pending);
        }
        self.jobs
            .schedule(
                id,
                OffsetDateTime::now_utc() + time::Duration::seconds(seconds),
                None,
            )
            .await?;
        Ok(())
    }

    async fn record(
        &self,
        job: &Job,
        titles: &[Title],
        slot: &Slot,
        state: &str,
    ) -> Result<(), Error> {
        if state != "Completed" && (job.state != state || job.client_id.is_none()) {
            self.db
                .update_nzb(&job.id, &slot.nzo_id, state, &[])
                .await?;
        }
        let progress = progress::status(state, Some(slot));
        if terminal(state) || !slot.mbleft.is_empty() {
            self.db
                .progress_bytes(
                    &job.id,
                    i64::try_from(progress.remaining).unwrap_or(i64::MAX),
                )
                .await?;
        }
        if terminal(state)
            && let Some(t) = titles.first()
            && let Some(request) = self.db.request_for(t.id).await?
        {
            self.acquisitions.enqueue(&request).await?;
        }
        self.feed.publish(&job.id, titles, Some(progress));
        Ok(())
    }

    async fn verify(&self, job: &Job, name: &str, slot: &Slot) -> Result<(), Error> {
        let mut titles = self.db.nzb_titles(&job.id).await?;
        let storage = self.storage.clone();
        let name = name.to_owned();
        let reported = slot.storage.clone();
        let verified = tokio::task::spawn_blocking(move || {
            storage.verify(&name, &reported, &mut titles)?;
            Ok::<_, Error>(titles)
        })
        .await
        .map_err(|_| Error::Unsafe)??;
        self.db
            .update_nzb(&job.id, &slot.nzo_id, "Completed", &verified)
            .await?;
        Ok(())
    }

    async fn cleanup(
        &self,
        job: &Job,
        titles: &[Title],
        name: &str,
        observed: Observation,
    ) -> Result<(), Error> {
        let remote = job.client_id.as_deref().ok_or(Error::Unsafe)?;
        match observed {
            Observation::Queue(_) => self.client.remove(remote, false).await?,
            Observation::History(slot, _) => {
                if !matches!(slot.status.as_str(), "Completed" | "Failed") {
                    return Err(Error::Pending);
                }
                if slot.status == "Completed" && titles.iter().any(|t| t.output.is_none()) {
                    self.verify(job, name, &slot).await?;
                }
                self.client.remove(remote, true).await?;
            }
            Observation::Missing => {}
            Observation::Unchanged => return Err(Error::Pending),
        }
        if !matches!(
            self.client.observe(Some(remote), name, None).await?,
            Observation::Missing
        ) {
            return Err(Error::Pending);
        }
        let files = self.db.nzb_titles(&job.id).await?;
        let storage = self.storage.clone();
        let name = name.to_owned();
        tokio::task::spawn_blocking(move || storage.cleanup(&name, &files))
            .await
            .map_err(|_| Error::Unsafe)??;
        self.db.finish_nzb(&job.id).await?;
        Ok(())
    }
}
