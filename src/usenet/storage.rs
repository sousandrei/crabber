use super::{Error, Settings, Title};
use crate::torrents::{Episode, Wanted, match_files};
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};

fn checked(path: &Path) -> Result<fs::Metadata, Error> {
    let meta = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(Error::Unsafe);
        }
    }
    if meta.is_symlink() {
        return Err(Error::Unsafe);
    }
    Ok(meta)
}

fn root_id(root: &Path) -> Result<String, Error> {
    if !checked(root)?.is_dir() {
        return Err(Error::Unsafe);
    }
    serde_json::to_string(&file_id::get_file_id(root)?).map_err(|_| Error::Unsafe)
}

fn stamp(root: &Path, path: &Path) -> Result<String, Error> {
    let meta = checked(path)?;
    if !meta.is_file() {
        return Err(Error::Unsafe);
    }
    let file = serde_json::to_string(&(file_id::get_file_id(path)?, meta.len(), meta.modified()?))
        .map_err(|_| Error::Unsafe)?;
    Ok(format!("{}|{file}", root_id(root)?))
}

#[derive(Clone)]
pub(super) struct Storage {
    local: PathBuf,
    remote: String,
}

impl Storage {
    pub fn folder(&self) -> &Path {
        &self.local
    }
    pub fn new(settings: &Settings) -> Result<Self, Error> {
        let local = &settings.complete;
        if !local.is_absolute() || local.components().any(|c| c == Component::ParentDir) {
            return Err(Error::Unsafe);
        }
        let remote = settings
            .remote
            .as_deref()
            .or_else(|| local.to_str())
            .ok_or(Error::Unsafe)?;
        let remote = remote.replace('\\', "/");
        if remote.split('/').any(|p| matches!(p, "." | "..")) || remote.contains(char::is_control) {
            return Err(Error::Unsafe);
        }
        if !remote.starts_with('/')
            && !matches!(remote.as_bytes(), [drive,b':',b'/',..] if drive.is_ascii_alphabetic())
        {
            return Err(Error::Unsafe);
        }
        Ok(Self {
            local: local.clone(),
            remote: remote.trim_end_matches('/').to_owned(),
        })
    }

    fn path(&self, name: &str, relative: &str) -> Result<PathBuf, Error> {
        if !checked(&self.local)?.is_dir() {
            return Err(Error::Unsafe);
        }
        let mut path = self.local.clone();
        let mut parts = relative.split('/');
        if parts.next() != Some(name) {
            return Err(Error::Unsafe);
        }
        path.push(name);
        for part in parts {
            if matches!(part, "" | "." | "..")
                || part.contains([':', '\\', '\0'])
                || !checked(&path)?.is_dir()
            {
                return Err(Error::Unsafe);
            }
            path.push(part);
        }
        Ok(path)
    }

    // Only claim the selected video files in this unique submission directory.
    pub fn verify(&self, name: &str, reported: &str, titles: &mut [Title]) -> Result<(), Error> {
        let normalized = reported.replace('\\', "/");
        let relative = normalized
            .strip_prefix(&format!("{}/", self.remote))
            .ok_or(Error::Unsafe)?
            .trim_end_matches('/');
        // History can point straight to the renamed file. Check its siblings
        // before treating that file as the sole video in the submission.
        let root = if relative.split_once('/').is_some_and(|(folder, file)| {
            folder == name && file.rsplit_once('.').is_some_and(|(stem, _)| stem == name)
        }) {
            if !checked(&self.path(name, relative)?)?.is_file() {
                return Err(Error::Unsafe);
            }
            name
        } else {
            relative
        };
        let mut pending = vec![root.to_owned()];
        let mut files = Vec::new();
        while let Some(rel) = pending.pop() {
            let path = self.path(name, &rel)?;
            let meta = checked(&path)?;
            if meta.is_dir() {
                for entry in fs::read_dir(path)? {
                    let child = entry?
                        .file_name()
                        .into_string()
                        .map_err(|_| Error::Unsafe)?;
                    pending.push(format!("{rel}/{child}"));
                }
            } else if meta.is_file() {
                files.push((rel, meta.len()));
            }
        }

        let episodes: BTreeMap<_, _> = titles
            .iter()
            .filter_map(|t| {
                Some((
                    Episode {
                        season: t.season?,
                        number: t.episode?,
                    },
                    t.id,
                ))
            })
            .collect();
        titles.sort_by_key(|t| (t.season, t.episode));
        let wanted = if titles.len() == 1 && episodes.is_empty() {
            Wanted::Movie(titles[0].id)
        } else if episodes.len() == titles.len() {
            Wanted::Episodes(&episodes)
        } else {
            return Err(Error::Unsafe);
        };
        let indices = match_outputs(name, &files, &wanted)?;
        for (index, title) in indices.into_iter().zip(titles) {
            let rel = &files[index].0;
            title.stamp = Some(stamp(&self.local, &self.path(name, rel)?)?);
            title.output = Some(rel.clone());
        }
        Ok(())
    }

    // A changed mount or a partially present pack is not evidence that the whole job is gone.
    pub fn missing(&self, name: &str, titles: &[Title]) -> Result<bool, Error> {
        let root = root_id(&self.local)?;
        let mut missing = 0;
        for title in titles {
            let relative = title.output.as_deref().ok_or(Error::Unsafe)?;
            let saved = title.stamp.as_deref().ok_or(Error::Unsafe)?;
            if saved
                .split_once('|')
                .is_none_or(|(expected, _)| expected != root)
            {
                return Err(Error::Unsafe);
            }
            match self
                .path(name, relative)
                .and_then(|path| stamp(&self.local, &path))
            {
                Ok(current) if current == saved => {}
                Err(Error::Storage(e)) if e.kind() == std::io::ErrorKind::NotFound => missing += 1,
                _ => return Err(Error::Unsafe),
            }
        }
        if titles.is_empty()
            || (missing != 0 && missing != titles.len())
            || root_id(&self.local)? != root
        {
            return Err(Error::Unsafe);
        }
        Ok(missing > 0)
    }

    pub fn cleanup(&self, name: &str, titles: &[Title]) -> Result<(), Error> {
        let root = root_id(&self.local)?;
        for title in titles {
            let (Some(relative), Some(saved)) = (&title.output, &title.stamp) else {
                continue;
            };
            if saved
                .split_once('|')
                .is_none_or(|(expected, _)| expected != root)
            {
                return Err(Error::Unsafe);
            }
            let identity = || {
                let path = self.path(name, relative)?;
                if stamp(&self.local, &path)? != *saved {
                    return Err(Error::Unsafe);
                }
                Ok(path)
            };
            match identity() {
                Ok(path) => {
                    fs::remove_file(&path)?;
                    if path.try_exists()? {
                        return Err(Error::Unsafe);
                    }
                }
                Err(Error::Storage(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                    if root_id(&self.local)? != root {
                        return Err(Error::Unsafe);
                    }
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

fn match_outputs(
    name: &str,
    files: &[(String, u64)],
    wanted: &Wanted<'_>,
) -> Result<Vec<usize>, Error> {
    // SABnzbd may rename an obfuscated video to the exact submission name.
    // The generated name carries no independent evidence of episode coverage.
    let paths = files.iter().map(|(path, size)| {
        let local = path.split_once('/').map_or(path.as_str(), |(_, p)| p);
        (local, *size)
    });
    let mut renamed = None;
    let mut count = 0;
    for (index, (path, size)) in paths.clone().enumerate() {
        let is_job_name = path.rsplit_once('.').is_some_and(|(stem, _)| stem == name);
        let candidate = if is_job_name {
            &path[name.len()..]
        } else {
            path
        };
        if crate::torrents::video(candidate, size).is_some() {
            count += 1;
            if is_job_name {
                renamed = Some(index);
            }
        }
    }

    if let Some(index) = renamed {
        if count != 1 || matches!(wanted, Wanted::Episodes(items) if items.len() != 1) {
            return Err(Error::Coverage);
        }
        return Ok(vec![index]);
    }

    match_files(paths, wanted).map_err(|_| Error::Coverage)
}
