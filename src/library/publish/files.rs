use crate::database::publishing::Source;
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

pub(super) fn publish(from: &Path, source: &Source, root: &Path, target: &str) -> Result<String> {
    let input = resolve(from, &source.file, false)?;
    let stamp = identity(&input)?;
    let base = serde_json::to_string(&file_id::get_file_id(from)?)?;
    let expected = if let Some(bytes) = source.bytes {
        let meta = checked(&input)?;
        ensure!(i64::try_from(meta.len())? == bytes, "torrent size changed");
        let id = serde_json::to_string(&file_id::get_file_id(&input)?)?;
        let modified = serde_json::to_string(&meta.modified()?)?;
        format!("{base}|{id}|{modified}")
    } else {
        format!("{base}|{stamp}")
    };
    ensure!(
        source.stamp == expected,
        "download changed after verification"
    );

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
    fs::remove_file(output)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(!output.exists());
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
