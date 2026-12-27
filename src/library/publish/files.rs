use crate::database::publishing::{Link, Source};
use anyhow::{Context, Result, ensure};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub(super) fn label(title: &str, year: Option<i32>) -> String {
    let clean = title.replace(|c: char| c.is_control() || "<>:\"/\\|?*".contains(c), " ");
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut name = clean.chars().take(72).collect::<String>();
    while name.len() > 180 {
        name.pop();
    }
    let name = name.trim_matches([' ', '.']);
    let name = if name.is_empty() { "Untitled" } else { name };
    let mut label = year.map_or_else(|| name.to_owned(), |year| format!("{name} ({year})"));
    let upper = label
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.len() == 4
            && upper.as_bytes()[3].is_ascii_digit()
    {
        label.insert(0, '_');
    }
    label
}

fn checked(path: &Path) -> io::Result<fs::Metadata> {
    let meta = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    if meta.is_symlink() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(meta)
}

fn resolve(root: &Path, relative: &str, create: bool) -> io::Result<PathBuf> {
    let mut path = root.to_owned();
    if !path.is_absolute() || !checked(root)?.is_dir() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut parts = relative.split(['/', '\\']).peekable();
    while let Some(part) = parts.next() {
        if matches!(part, "" | "." | "..") || part.contains([':', '\0']) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        path.push(part);
        if parts.peek().is_some() {
            if create
                && let Err(e) = fs::create_dir(&path)
                && e.kind() != io::ErrorKind::AlreadyExists
            {
                return Err(e);
            }
            if !checked(&path)?.is_dir() {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
    }
    Ok(path)
}

fn identity(path: &Path) -> Result<String> {
    let meta = checked(path)?;
    ensure!(meta.is_file(), "expected regular video");
    Ok(serde_json::to_string(&(
        file_id::get_file_id(path)?,
        meta.len(),
        meta.modified()?,
    ))?)
}

fn verified(from: &Path, source: &Source, input: &Path) -> Result<String> {
    let stamp = identity(input)?;
    let base = serde_json::to_string(&file_id::get_file_id(from)?)?;
    let expected = if let Some(bytes) = source.bytes {
        let meta = checked(input)?;
        ensure!(i64::try_from(meta.len())? == bytes, "torrent size changed");
        let id = serde_json::to_string(&file_id::get_file_id(input)?)?;
        let modified = serde_json::to_string(&meta.modified()?)?;
        format!("{base}|{id}|{modified}")
    } else {
        format!("{base}|{stamp}")
    };
    ensure!(
        source.stamp == expected,
        "download changed after verification"
    );

    Ok(stamp)
}

pub(super) fn publish(from: &Path, source: &Source, root: &Path, target: &str) -> Result<String> {
    let input = resolve(from, &source.file, false)?;
    let stamp = verified(from, source, &input)?;
    let output = resolve(root, &format!("library/{target}"), true)?;
    if let Err(error) = fs::hard_link(&input, &output)
        && error.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(error).context("could not hard-link video into the library");
    }
    ensure!(
        identity(&output)? == stamp,
        "library destination is occupied"
    );
    Ok(stamp)
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Recovery {
    Intact,
    Original,
    Library,
    Missing,
}

fn existing(root: &Path, relative: &str) -> io::Result<Option<PathBuf>> {
    // A disconnected mount is never proof of a missing file.
    checked(root)?;
    let result = resolve(root, relative, false).and_then(|path| checked(&path).map(|_| path));
    match result {
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        other => other.map(Some),
    }
}

pub(super) fn recover(from: &Path, source: &Source, root: &Path, link: &Link) -> Result<Recovery> {
    ensure!(link.source_stamp == source.stamp, "stale library record");
    let base = serde_json::to_string(&file_id::get_file_id(from)?)?;
    ensure!(
        source
            .stamp
            .split_once('|')
            .is_some_and(|(saved, _)| saved == base),
        "download mount changed"
    );
    let relative = format!("library/{}", link.relative_path);
    let input = existing(from, &source.file)?;
    let output = existing(root, &relative)?;
    if let Some(path) = &input {
        ensure!(
            verified(from, source, path)? == link.identity,
            "original changed"
        );
    }
    if let Some(path) = &output {
        ensure!(
            identity(path)? == link.identity,
            "library file was replaced"
        );
    }

    match (input, output) {
        (Some(_), Some(_)) => Ok(Recovery::Intact),
        (None, None) => Ok(Recovery::Missing),
        (Some(_), None) => {
            publish(from, source, root, &link.relative_path)?;
            Ok(Recovery::Library)
        }
        (None, Some(path)) => {
            // Verify the surviving file against both records, including the original mount.
            verified(from, source, &path)?;
            let target = resolve(from, &source.file, true)?;
            fs::hard_link(path, &target)?;
            ensure!(
                verified(from, source, &target)? == link.identity,
                "restored file changed"
            );
            Ok(Recovery::Original)
        }
    }
}

pub(super) fn remove(root: &Path, target: &str, stamp: &str) -> Result<()> {
    let output = match resolve(root, &format!("library/{target}"), false) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        result => result?,
    };
    if let Err(e) = checked(&output)
        && e.kind() == io::ErrorKind::NotFound
    {
        return Ok(());
    }
    ensure!(identity(&output)? == stamp, "library file was replaced");
    fs::remove_file(&output)?;
    prune_empty_folders(root, &output)
}

// Only try the season and title directories above this verified link.
// remove_dir checks emptiness atomically, including files added during cleanup.
fn prune_empty_folders(root: &Path, output: &Path) -> Result<()> {
    let library = root.join("library");
    for folder in output.ancestors().skip(1).take(2) {
        if folder.parent() == Some(library.as_path()) {
            break;
        }
        match fs::remove_dir(folder) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) if error.kind() == io::ErrorKind::DirectoryNotEmpty => break,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pruning_preserves_siblings_and_library_roots() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let series = root.join("library/shows/Example");
        let season = series.join("Season 01");
        let sibling = series.join("Season 02");
        fs::create_dir_all(&season)?;
        fs::create_dir(&sibling)?;
        fs::write(season.join("E02.mkv"), b"keep")?;

        let episode = season.join("E01.mkv");
        prune_empty_folders(root, &episode)?;
        assert_eq!(fs::read(season.join("E02.mkv"))?, b"keep");
        fs::remove_file(season.join("E02.mkv"))?;
        prune_empty_folders(root, &episode)?;
        assert!(!season.exists());
        assert!(sibling.is_dir());

        let movies = root.join("library/movies");
        fs::create_dir_all(movies.join("Film"))?;
        prune_empty_folders(root, &movies.join("Film/Film.mkv"))?;
        assert!(!movies.join("Film").exists());
        assert!(movies.is_dir());
        Ok(())
    }

    #[test]
    fn recovery_restores_only_verified_names_and_never_replaces_files() -> Result<()> {
        for torrent in [false, true] {
            let temp = tempfile::tempdir()?;
            let root = temp.path();
            let from = root.join("downloads");
            fs::create_dir_all(from.join("pack"))?;
            let input = from.join("pack/episode.mkv");
            fs::write(&input, b"video")?;
            let target = "shows/Example/Season 01/Example S01E01.mkv";
            let output = root.join("library").join(target);
            let base = serde_json::to_string(&file_id::get_file_id(&from)?)?;
            let stamp = if torrent {
                format!(
                    "{base}|{}|{}",
                    serde_json::to_string(&file_id::get_file_id(&input)?)?,
                    serde_json::to_string(&input.metadata()?.modified()?)?
                )
            } else {
                format!("{base}|{}", identity(&input)?)
            };
            let source = Source {
                folder: None,
                file: "pack/episode.mkv".into(),
                stamp,
                bytes: torrent.then_some(5),
            };
            let link = Link {
                relative_path: target.into(),
                identity: publish(&from, &source, root, target)?,
                source_stamp: source.stamp.clone(),
            };
            let check = || recover(&from, &source, root, &link);

            fs::remove_file(&output)?;
            assert_eq!(check()?, Recovery::Library);
            fs::remove_file(&input)?;
            fs::remove_dir(from.join("pack"))?;
            assert_eq!(check()?, Recovery::Original);
            assert_eq!(check()?, Recovery::Intact);
            assert_eq!(
                file_id::get_file_id(&input)?,
                file_id::get_file_id(&output)?
            );

            fs::remove_file(&input)?;
            fs::write(&input, b"other")?;
            assert!(check().is_err());
            assert_eq!(fs::read(&input)?, b"other");
            fs::remove_file(&input)?;
            fs::remove_file(&output)?;
            assert_eq!(check()?, Recovery::Missing);
            fs::write(&output, b"other")?;
            assert!(check().is_err());
            assert!(!input.exists());
        }
        Ok(())
    }

    #[test]
    fn publishing_and_cleanup_preserve_client_files_and_unowned_replacements() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let base = serde_json::to_string(&file_id::get_file_id(root)?)?;
        let input = root.join("episode.mkv");
        fs::write(&input, b"original")?;
        let target = "shows/Example/Season 01/Example S01E02.mkv";
        let output = root.join("library").join(target);
        let source = Source {
            folder: None,
            file: "episode.mkv".into(),
            stamp: format!("{base}|{}", identity(&input)?),
            bytes: None,
        };

        let stamp = publish(root, &source, root, target)?;
        assert_eq!(publish(root, &source, root, target)?, stamp);
        assert_eq!(
            file_id::get_file_id(&input)?,
            file_id::get_file_id(&output)?
        );
        remove(root, target, &stamp)?;
        assert!(!root.join("library/shows/Example").exists());
        assert!(root.join("library/shows").is_dir());
        assert_eq!(fs::read(&input)?, b"original");

        let torrent = Source {
            folder: Some("shows".into()),
            bytes: Some(8),
            stamp: format!(
                "{base}|{}|{}",
                serde_json::to_string(&file_id::get_file_id(&input)?)?,
                serde_json::to_string(&input.metadata()?.modified()?)?
            ),
            ..source
        };
        publish(root, &torrent, root, target)?;
        fs::remove_file(&output)?;
        fs::write(&output, b"unowned")?;
        assert!(remove(root, target, &stamp).is_err());
        assert!(publish(root, &torrent, root, target).is_err());
        assert_eq!(fs::read(output)?, b"unowned");
        assert!(publish(root, &torrent, root, "../escaped.mkv").is_err());
        fs::write(input, b"modified video")?;
        assert!(publish(root, &torrent, root, "other.mkv").is_err());
        Ok(())
    }
}
