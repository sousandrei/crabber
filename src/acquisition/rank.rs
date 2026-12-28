use super::{Availability, Quality, Request};
use crate::indexers::Candidate;
use regex::Regex;
use std::sync::LazyLock;
use znab::{Protocol, Release};

static YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:19|20)\d{2}\b").unwrap());
static TV: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bs(\d{1,3})(?:e(\d{1,4}))?\b").unwrap());

static SERIES_SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:(?:19|20)\d{2} )?(?:s\d{1,3}(?:e\d{1,4})?|complete)\b").unwrap()
});
static MOVIE_SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:(?:19|20)\d{2}|720p|1080p|2160p|4k|bluray|web|webdl|webrip|hdtv)\b").unwrap()
});
static EPISODE_RANGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bs\d{1,3}e\d{1,4} (?:e?\d{1,4}|s\d{1,3}e\d{1,4})\b").unwrap());

fn words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn identity(request: &Request, release: &Release, normalized: &str) -> bool {
    let q = &request.query;
    let mut matched = false;
    for (key, value) in &release.ids {
        let expected = match key.as_str() {
            "imdbid" => q.imdb.clone(),
            "tvdbid" => q.tvdb.map(|v| v.to_string()),
            "tmdbid" => q.tmdb.map(|v| v.to_string()),
            _ => None,
        };
        if let Some(expected) = expected {
            if expected.trim_start_matches("tt").trim_start_matches('0')
                != value.trim_start_matches("tt").trim_start_matches('0')
            {
                return false;
            }
            matched = true;
        }
    }
    let title = words(&q.title).join(" ");
    let suffix = normalized
        .strip_prefix(&title)
        .filter(|s| s.starts_with(' '));
    if !matched {
        // A shared prefix is insufficient for sequels and spin-offs.
        let Some(rest) = suffix.map(str::trim_start) else {
            return false;
        };
        let boundary = if q.season.is_some() {
            &SERIES_SUFFIX
        } else {
            &MOVIE_SUFFIX
        };
        if !boundary.is_match(rest) {
            return false;
        }
    }
    if let Some(year) = q.year {
        let found = YEAR
            .find(suffix.unwrap_or(normalized))
            .and_then(|v| v.as_str().parse::<u16>().ok());
        if found.is_some_and(|v| v != year) || (found.is_none() && !matched && q.season.is_none()) {
            return false;
        }
        if !matched
            && q.season.is_none()
            && suffix.and_then(|s| s.split_whitespace().next()) != Some(year.to_string().as_str())
        {
            return false;
        }
    }
    true
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Automatic,
    Manual,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Eligibility {
    available: bool,
    pub within_preset: bool,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Score {
    pub eligibility: Eligibility,
    pub quality: Quality,
    pub(super) coverage: u8,
    language: bool,
    availability: u8,
    source: u8,
    codec: usize,
    audio: usize,
    priority: i32,
    protocol: bool,
    seeds: u32,
}

fn quality_and_availability(
    req: &Request,
    release: &Release,
    mode: Mode,
    has: impl Fn(&str) -> bool,
) -> Option<(Quality, Eligibility)> {
    let quality = if has("2160p") || has("4k") {
        if has("remux") {
            Quality::Max
        } else {
            Quality::Uhd
        }
    } else if has("1080p") {
        Quality::FullHd
    } else if has("720p") {
        Quality::Hd
    } else {
        return None;
    };
    let available = release.seeders != Some(0);
    let within_preset = quality <= req.quality
        && (quality == req.quality || req.availability != Availability::Strict)
        && (!has("remux") || req.quality == Quality::Max);
    if mode == Mode::Automatic && (!available || !within_preset) {
        return None;
    }
    Some((
        quality,
        Eligibility {
            available,
            within_preset,
        },
    ))
}

fn score(
    req: &Request,
    release: &Release,
    protocol: Protocol,
    priority: i32,
    codecs: &[String],
    audio: &[String],
    mode: Mode,
) -> Option<Score> {
    let tokens = words(&release.title);
    let normalized = tokens.join(" ");
    let has = |s: &str| tokens.iter().any(|w| w.eq_ignore_ascii_case(s));
    if !identity(req, release, &normalized)
        || [
            "cam",
            "hdcam",
            "camrip",
            "telesync",
            "telecine",
            "hdts",
            "ts",
            "tcrip",
            "screener",
            "dvdscr",
            "workprint",
        ]
        .iter()
        .any(|s| has(s))
    {
        return None;
    }
    if protocol == Protocol::Usenet
        && (EPISODE_RANGE.is_match(&normalized) || TV.find_iter(&normalized).nth(1).is_some())
    {
        return None;
    }
    let coverage = match (req.query.season, TV.captures(&normalized)) {
        (None, None) => 2,
        (Some(s), Some(c)) if c[1].parse::<u32>().ok() == Some(s) => {
            if let Some(ep) = c.get(2) {
                if req.query.episode != Some(ep.as_str().parse().ok()?) {
                    return None;
                }
                2
            } else if req.query.episode.is_none() {
                3
            } else if protocol == Protocol::Torrent {
                1
            } else {
                return None;
            }
        }
        (Some(_), None) if protocol == Protocol::Torrent && has("complete") => 0,
        _ => return None,
    };
    let (quality, eligibility) = quality_and_availability(req, release, mode, has)?;

    let source = if has("bluray")
        || normalized.contains("blu ray")
        || normalized.contains("web dl")
        || has("webdl")
    {
        3
    } else if has("webrip") || normalized.contains("web rip") {
        2
    } else {
        u8::from(has("hdtv"))
    };
    let preference =
        |prefs: &[String]| prefs.iter().rev().position(|v| has(v)).map_or(0, |i| i + 1);
    Some(Score {
        eligibility,
        quality,
        coverage,
        language: req
            .language
            .as_deref()
            .map_or_else(|| !has("dubbed"), |lang| has(lang) || has("multi")),
        // Prefer a healthy swarm over a fragile one, without letting large
        // reported counts outweigh quality, coverage or language.
        availability: match (protocol, release.seeders) {
            (Protocol::Torrent, Some(0..=1)) => 0,
            (Protocol::Torrent, Some(2..=4)) => 1,
            _ => 2,
        },
        source,
        codec: preference(codecs),
        audio: preference(audio),
        priority,
        protocol: protocol == req.preferred.unwrap_or(Protocol::Usenet),
        seeds: release.seeders.unwrap_or_default(),
    })
}

pub(super) fn has_episode(req: &Request, releases: &[Candidate]) -> bool {
    releases.iter().any(|item| {
        score(
            req,
            item.details(),
            item.protocol(),
            0,
            &[],
            &[],
            Mode::Automatic,
        )
        .is_some_and(|s| s.coverage == 2)
    })
}

pub(super) fn rank(
    req: &Request,
    releases: Vec<Candidate>,
    codecs: &[String],
    audio: &[String],
) -> Vec<(Score, Candidate)> {
    ranked(req, releases, codecs, audio, Mode::Automatic)
}

pub(super) fn ranked(
    req: &Request,
    releases: Vec<Candidate>,
    codecs: &[String],
    audio: &[String],
    mode: Mode,
) -> Vec<(Score, Candidate)> {
    let mut list: Vec<_> = releases
        .into_iter()
        .filter_map(|item| {
            let score = score(
                req,
                item.details(),
                item.protocol(),
                item.settings().priority.unwrap_or_default(),
                codecs,
                audio,
                mode,
            )?;
            Some((score, item))
        })
        .collect();
    list.sort_by(|(a, left), (b, right)| {
        b.cmp(a)
            .then_with(|| left.source().cmp(right.source()))
            .then_with(|| left.title().cmp(right.title()))
    });
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::MediaId;

    #[test]
    fn manual_choices_relax_only_quality_and_availability() {
        let mut req = crate::acquisition::tests::request(&[MediaId::generate()]);
        req.availability = Availability::Strict;
        let grade = |title: &str, seeders, mode| {
            let item = Release {
                title: title.into(),
                link: String::new(),
                size: 1,
                seeders: Some(seeders),
                ids: vec![],
            };
            score(&req, &item, Protocol::Torrent, 0, &[], &[], mode)
        };
        let preferred = grade("Fixture.S01E01.1080p", 4, Mode::Manual).unwrap();
        for (title, seeds) in [
            ("Fixture.S01E01.720p", 4),
            ("Fixture.S01E01.2160p", 4),
            ("Fixture.S01E01.1080p", 0),
        ] {
            assert!(grade(title, seeds, Mode::Automatic).is_none());
            let alternative = grade(title, seeds, Mode::Manual).unwrap();
            assert!(alternative < preferred);
            assert_eq!(alternative.eligibility.within_preset, seeds == 0);
        }
        for title in [
            "Fixture.S01E02.720p",
            "Fixture.S01E01.720p.CAM",
            "Other.S01E01.1080p",
        ] {
            assert!(grade(title, 0, Mode::Manual).is_none());
        }
    }

    #[test]
    fn conflicting_ids_and_wrong_episodes_never_beat_a_valid_fallback() {
        let mut req = crate::acquisition::tests::request(&[MediaId::generate()]);
        req.query.tvdb = Some(42);
        let mut release = Release {
            title: "Fixture.S01E01.1080p.WEB-DL".into(),
            size: 1,
            link: String::new(),
            seeders: None,
            ids: vec![("tvdbid".into(), "21".into())],
        };
        let grade = |request: &Request, release: &Release, protocol| {
            score(request, release, protocol, 0, &[], &[], Mode::Automatic)
        };
        assert!(grade(&req, &release, Protocol::Usenet).is_none());
        release.ids.clear();
        for name in [
            "Fixture.S01E01.1080p.HDCAM",
            "Fixture.S01E02.1080p",
            "Fixture.S01E01-E02.1080p",
            "Fixture.S01E01.and.S01E03.1080p",
            "Fixture.Spinoff.S01E01.1080p",
            "Fixture.S01E01.2160p",
            "Fixture.S01.1080p",
        ] {
            release.title = name.into();
            assert!(grade(&req, &release, Protocol::Usenet).is_none());
        }

        release.title = "Fixture.S01E01.720p.WEB-DL".into();
        assert!(grade(&req, &release, Protocol::Usenet) > grade(&req, &release, Protocol::Torrent));
        req.availability = Availability::Strict;
        assert!(grade(&req, &release, Protocol::Usenet).is_none());
        release.title = "Fixture.S01E01.1080p.HDTV".into();
        let lower = grade(&req, &release, Protocol::Usenet);
        release.title = "Fixture.S01E01.1080p.BluRay".into();
        assert!(grade(&req, &release, Protocol::Torrent) > lower);

        release.seeders = Some(2);
        let fragile = grade(&req, &release, Protocol::Torrent);
        release.title = "Fixture.S01E01.1080p.WEBRip".into();
        release.seeders = Some(8);
        assert!(grade(&req, &release, Protocol::Torrent) > fragile);
        release.title = "Fixture.S01E01.720p.WEBRip".into();
        req.availability = Availability::AcceptLower;
        assert!(grade(&req, &release, Protocol::Torrent) < fragile);
    }
}
