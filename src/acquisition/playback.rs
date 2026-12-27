use super::Manager;
use crate::media::TitleId;

impl Manager {
    // A scan can finish after the creation notification. Reconstruct the verified
    // path on demand without treating the local file as evidence of playback.
    pub(crate) async fn playback_path(&self, title: TitleId) -> sqlx::Result<Option<String>> {
        if self.db.media_root.is_some() {
            return self.db.published_path(title).await;
        }
        let (TitleId::Media(id), Some(library)) = (title, self.db.library.get()) else {
            return Ok(None);
        };
        let Some(key) = self.db.request_for(id).await? else {
            return Ok(None);
        };
        let Some(job) = self.db.current_transfer(&key).await? else {
            return Ok(None);
        };

        let local = if let Some(hash) = job.hash {
            let Some(manager) = &self.torrents else {
                return Ok(None);
            };
            manager.verified_path(&hash, id).await?
        } else {
            let Some(root) = &library.nzb else {
                return Ok(None);
            };
            self.db
                .nzb_titles(&job.id)
                .await?
                .into_iter()
                .find(|f| f.id == id && f.stamp.is_some())
                .and_then(|f| f.output)
                .map(|p| root.join(p))
        };
        Ok(local.and_then(|path| library.map(&path)))
    }
}
