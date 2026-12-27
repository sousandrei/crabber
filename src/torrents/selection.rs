use std::{collections::BTreeMap, sync::LazyLock};

use regex::Regex;

use super::{Episode, Error, Wanted};

static EPISODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:^|[^a-z0-9])s([0-9]+)e([0-9]+)").unwrap());
static CONTINUATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:[ ._-]*e[0-9]|\s*[-+&]\s*[0-9]+\b)").unwrap());

fn episode(name: &str) -> Option<Episode> {
    let mut matches = EPISODE.captures_iter(name);
    let first = matches.next()?;
    let suffix = &name[first.get(0)?.end()..];
    // A range or a multi-episode file cannot be selected as one episode.
    if matches.next().is_some()
        || suffix.starts_with(char::is_alphanumeric)
        || CONTINUATION.is_match(suffix)
    {
        return None;
    }
    Some(Episode {
        season: first[1].parse().ok()?,
        number: first[2].parse().ok()?,
    })
}

pub(crate) fn video(path: &str, length: u64) -> Option<&str> {
    if length == 0
        || path.split(|c: char| !c.is_alphanumeric()).any(|part| {
            matches!(
                part.to_ascii_lowercase().as_str(),
                "sample" | "samples" | "trailer" | "trailers" | "extras" | "featurettes"
            )
        })
    {
        return None;
    }
    let name = path.rsplit(['/', '\\']).next()?;
    let (stem, extension) = name.rsplit_once('.')?;
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "mkv" | "mp4" | "avi" | "mov" | "m4v" | "webm" | "ts" | "m2ts" | "mpg" | "mpeg"
    )
    .then_some(stem)
}

pub(crate) fn match_files<'a>(
    files: impl Iterator<Item = (&'a str, u64)>,
    wanted: &Wanted<'_>,
) -> Result<Vec<usize>, Error> {
    let mut candidates = files
        .enumerate()
        .filter_map(|(index, (path, length))| Some((index, video(path, length)?)));
    let Wanted::Episodes(episodes) = wanted else {
        return match (candidates.next(), candidates.next()) {
            (Some((index, name)), None) if !EPISODE.is_match(name) => Ok(vec![index]),
            _ => Err(Error::Movie),
        };
    };
    if episodes.is_empty() {
        return Err(Error::Empty);
    }

    let mut selected = BTreeMap::new();
    for (index, name) in candidates {
        if let Some(key) = episode(name)
            && episodes.contains_key(&key)
            && selected.insert(key, index).is_some()
        {
            return Err(Error::Coverage(key));
        }
    }
    episodes
        .keys()
        .map(|key| selected.get(key).copied().ok_or(Error::Coverage(*key)))
        .collect()
}

pub(super) fn indices(
    files: &[qbittorrent::File],
    wanted: &Wanted<'_>,
) -> Result<Vec<usize>, Error> {
    match_files(files.iter().map(|f| (f.path.as_str(), f.length)), wanted)
}
