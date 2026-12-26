use std::{
    io,
    path::{Path, PathBuf},
};

use tokio::fs;

use super::{Error, File, Job};

fn link(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Reject junctions as well as symlinks.
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

async fn directory(path: &Path) -> Result<(), Error> {
    let meta = fs::symlink_metadata(path).await?;
    if !path.is_absolute() || !meta.is_dir() || link(&meta) {
        return Err(Error::UnsafeOutput);
    }
    Ok(())
}

async fn file_id(path: PathBuf) -> Result<String, Error> {
    let id = tokio::task::spawn_blocking(move || file_id::get_file_id(path))
        .await
        .map_err(io::Error::other)??;
    Ok(serde_json::to_string(&id).map_err(io::Error::other)?)
}

async fn available(job: &Job, files: &[File]) -> Result<(), Error> {
    let incomplete = Path::new(&job.incomplete);
    directory(incomplete.parent().ok_or(Error::UnsafeOutput)?).await?;
    directory(Path::new(&job.completed)).await?;
    let root = file_id(PathBuf::from(&job.completed)).await?;
    for stamp in files.iter().filter_map(|f| f.stamp.as_ref()) {
        if stamp.split_once('|').is_none_or(|(saved, _)| saved != root) {
            return Err(Error::UnsafeOutput);
        }
    }
    Ok(())
}

async fn inspect(root: &str, name: &str) -> Result<Option<std::fs::Metadata>, Error> {
    let mut path = PathBuf::from(root);
    if cfg!(not(windows)) && name.contains('\\') {
        return Err(Error::UnsafeOutput);
    }
    let mut parts = name.split(['/', '\\']);
    loop {
        let meta = match fs::symlink_metadata(&path).await {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            result => result?,
        };
        if link(&meta) {
            return Err(Error::UnsafeOutput);
        }
        let Some(part) = parts.next() else {
            return if meta.is_file() {
                Ok(Some(meta))
            } else {
                Err(Error::UnsafeOutput)
            };
        };
        if !meta.is_dir() || matches!(part, "" | "." | "..") || part.contains([':', '\0']) {
            return Err(Error::UnsafeOutput);
        }
        path.push(part);
    }
}

async fn identity(job: &Job, file: &File) -> Result<Option<String>, Error> {
    let Some(meta) = inspect(&job.completed, &file.path).await? else {
        return Ok(None);
    };
    if i64::try_from(meta.len()).ok() != Some(file.bytes) {
        return Err(Error::UnsafeOutput);
    }
    let path = Path::new(&job.completed).join(&file.path);
    let root = file_id(PathBuf::from(&job.completed)).await?;
    let id = file_id(path).await?;
    let modified = serde_json::to_string(&meta.modified()?).map_err(io::Error::other)?;
    Ok(Some(format!("{root}|{id}|{modified}")))
}

/// Only record evidence while the client still confirms the job and file index.
pub(super) async fn capture(job: &Job, file: &mut File) -> Result<(), Error> {
    let observed = identity(job, file).await?;
    if file.stamp.is_some() && file.stamp != observed {
        return Err(Error::UnsafeOutput);
    }
    file.stamp = observed;
    Ok(())
}

pub(super) async fn preflight(job: &Job, files: &[File]) -> Result<(), Error> {
    available(job, files).await?;
    for file in files {
        if let Some(stamp) = identity(job, file).await?
            && (file.title.is_none() || file.stamp.as_ref() != Some(&stamp))
        {
            return Err(Error::UnsafeOutput);
        }
        inspect(&job.incomplete, &file.path).await?;
        let partial = format!("{}.!qB", file.path);
        inspect(&job.incomplete, &partial).await?;
        if inspect(&job.completed, &partial).await?.is_some() {
            return Err(Error::UnsafeOutput);
        }
    }
    Ok(())
}

/// Once the client entry has gone, an exact saved identity is required for local removal.
pub(super) async fn absent(job: &Job, files: &[File], removing: bool) -> Result<bool, Error> {
    available(job, files).await?;
    let mut retained = false;
    for file in files.iter().filter(|f| f.title.is_some()) {
        for root in [&job.incomplete, &job.completed] {
            if inspect(root, &format!("{}.!qB", file.path))
                .await?
                .is_some()
            {
                return Err(Error::Pending);
            }
        }
        if inspect(&job.incomplete, &file.path).await?.is_some() {
            return Err(Error::Pending);
        }
        let Some(stamp) = identity(job, file).await? else {
            continue;
        };
        if !removing {
            retained = true;
            continue;
        }
        if file.stamp.as_ref() != Some(&stamp) {
            return Err(Error::UnsafeOutput);
        }
        fs::remove_file(Path::new(&job.completed).join(&file.path)).await?;
        if inspect(&job.completed, &file.path).await?.is_some() {
            return Err(Error::Pending);
        }
    }
    available(job, files).await?;
    Ok(!retained)
}
