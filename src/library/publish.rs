//! Publish verified videos without changing the download client's file tree.
mod files;
use crate::database::publishing::Source;
use crate::{
    Database,
    database::publishing::Link,
    media::{Item, MediaId, MediaKind, TitleId},
    scheduler::Scheduler,
};
use anyhow::{Context, Result, ensure};
pub(crate) use files::Recovery;
use std::{path::Path, sync::Arc};

pub(crate) async fn register(db: &Arc<Database>, scheduler: &mut Scheduler) -> Result<()> {
    let database = db.clone();
    let jobs = scheduler.register("publish", move |scope| {
        let db = database.clone();
        async move { reconcile(&db, scope.parse()?).await }
    });
    if db.library.get().is_some() && db.media_root.is_some() {
        for title in db.unpublished().await? {
            jobs.enqueue(&title).await?;
        }
    }
    Ok(())
}

async fn destination(db: &Database, id: MediaId, source: &Path) -> Result<String> {
    let extension = source
        .extension()
        .and_then(|v| v.to_str())
        .context("missing video extension")?;
    ensure!(
        extension.bytes().all(|b| b.is_ascii_alphanumeric()),
        "invalid video extension"
    );
    let parent = db.episode_parent(id).await?;
    let key = parent.map_or(TitleId::Media(id), |(series, _, _)| {
        TitleId::Collection(series)
    });
    let title = db.title(key).await?.context("missing catalog title")?;
    ensure!(
        !matches!(
            title.item,
            Item::Media(_, MediaKind::Episode | MediaKind::Special)
        ),
        "episode without an unambiguous series"
    );
    let label = files::label(title.metadata.display_title(), title.metadata.year);
    Ok(if let Some((_, season, episode)) = parent {
        format!("shows/{label}/Season {season:02}/{label} S{season:02}E{episode:02}.{extension}")
    } else {
        format!("movies/{label}/{label}.{extension}")
    })
}

// Run from the owning client's reconciliation job so a pending Delete never
// competes with a separate background worker restoring the original.
pub(crate) async fn recover(
    db: &Database,
    id: MediaId,
    from: &Path,
    source: Source,
) -> Result<Option<Recovery>> {
    let Some(root) = db.media_root.as_ref() else {
        return Ok(None);
    };
    let Some(link) = db.link(id).await? else {
        return Ok(None);
    };
    if link.source_stamp != source.stamp {
        return Ok(None);
    }

    let from = from.to_owned();
    let base = root.clone();
    let result =
        tokio::task::spawn_blocking(move || files::recover(&from, &source, &base, &link)).await??;
    if result == Recovery::Library {
        let path = db
            .published_path(TitleId::Media(id))
            .await?
            .context("missing library mapping")?;
        let scope = serde_json::to_string(&(id, path, jellyfin::Update::Created))?;
        db.schedule_job(
            "jellyfin",
            &scope,
            time::OffsetDateTime::now_utc().unix_timestamp(),
            None,
            true,
        )
        .await?;
        db.jobs_changed.notify_one();
    }
    Ok(Some(result))
}

async fn reconcile(db: &Database, id: MediaId) -> Result<()> {
    let library = db.library.get().context("missing Jellyfin")?;
    let root = db.media_root.as_ref().context("missing media folder")?;
    let remote = |relative: &str| {
        library
            .map(&root.join("library").join(relative))
            .context("library path outside Jellyfin mapping")
    };
    let source = db.source_file(id).await?;
    let old = db.link(id).await?;

    if let Some(link) = old.as_ref() {
        if source
            .as_ref()
            .is_some_and(|s| s.stamp == link.source_stamp)
        {
            return Ok(());
        }
        let path = remote(&link.relative_path)?;
        let base = root.clone();
        let file = link.relative_path.clone();
        let expected = link.identity.clone();
        tokio::task::spawn_blocking(move || files::remove(&base, &file, &expected)).await??;
        db.record_link(id, &path, None).await?;
        tracing::info!(media_id=%id,"library link removed");
    }

    let Some(source) = source else { return Ok(()) };
    let from = if let Some(folder) = &source.folder {
        let name = folder
            .rsplit(['/', '\\'])
            .next()
            .context("missing torrent folder")?;
        ensure!(
            matches!(name, "movies" | "shows"),
            "unexpected torrent destination"
        );
        root.join(name)
    } else {
        library.nzb.clone().context("missing Usenet folder")?
    };
    let relative_path = destination(db, id, Path::new(&source.file)).await?;
    let path = remote(&relative_path)?;
    let target = relative_path.clone();
    let base = root.clone();
    let source_stamp = source.stamp.clone();
    let identity =
        tokio::task::spawn_blocking(move || files::publish(&from, &source, &base, &target))
            .await??;
    db.record_link(
        id,
        &path,
        Some(&Link {
            relative_path,
            identity,
            source_stamp,
        }),
    )
    .await?;
    tracing::info!(media_id=%id,"library link published");
    Ok(())
}
