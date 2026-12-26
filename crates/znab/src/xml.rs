use super::{Error, Query, Release};
use quick_xml::{Reader, de::from_reader, events::Event};
use serde::Deserialize;

pub(super) fn check(body: &[u8]) -> Result<(), Error> {
    let mut reader = Reader::from_reader(body);
    loop {
        match reader.read_event().map_err(|_| Error::Invalid)? {
            Event::Start(e) | Event::Empty(e) if e.name().as_ref() == "error" => {
                let code = e
                    .try_get_attribute("code")
                    .ok()
                    .flatten()
                    .and_then(|a| a.value.parse::<u16>().ok());
                return Err(match code {
                    Some(100..=199) => Error::Credentials,
                    Some(500 | 429) => Error::Limited,
                    _ => Error::Invalid,
                });
            }
            Event::Start(e) if matches!(e.name().as_ref(), "rss" | "caps") => return Ok(()),
            Event::Decl(_) | Event::Comment(_) | Event::Text(_) => {}
            _ => return Err(Error::Invalid),
        }
    }
}

#[derive(Deserialize, Default)]
struct Mode {
    #[serde(rename = "@available", default)]
    available: String,
    #[serde(rename = "@supportedParams", default)]
    params: String,
}
impl Mode {
    fn enabled(&self) -> bool {
        matches!(self.available.as_str(), "yes" | "true" | "1")
    }
    fn accepts(&self, name: &str) -> bool {
        self.params.split(',').any(|p| p.trim() == name)
    }
}

#[derive(Deserialize, Default)]
struct Modes {
    #[serde(default)]
    search: Mode,
    #[serde(default, rename = "movie-search")]
    movie: Mode,
    #[serde(default, rename = "tv-search")]
    tv: Mode,
}

#[derive(Deserialize, Default)]
struct Categories {
    #[serde(default, rename = "category")]
    items: Vec<Category>,
}
#[derive(Deserialize)]
struct Category {
    #[serde(rename = "@id")]
    id: u32,
    #[serde(default)]
    subcat: Vec<Category>,
}

#[derive(Deserialize)]
pub struct Capabilities {
    searching: Modes,
    #[serde(default)]
    categories: Categories,
}
impl Capabilities {
    pub fn categories(&self) -> impl Iterator<Item = u32> + '_ {
        self.categories
            .items
            .iter()
            .flat_map(|c| std::iter::once(c.id).chain(c.subcat.iter().map(|s| s.id)))
    }

    pub(super) fn parameters(&self, q: &Query) -> Result<Vec<(&'static str, String)>, Error> {
        let (kind, mode) = if q.season.is_some() {
            ("tvsearch", &self.searching.tv)
        } else {
            ("movie", &self.searching.movie)
        };
        let (kind, mode) = if mode.enabled() {
            (kind, mode)
        } else if self.searching.search.enabled() {
            ("search", &self.searching.search)
        } else {
            return Err(Error::Unsupported);
        };
        let mut fields = vec![("t", kind.to_owned())];
        if q.category != 0 {
            if !self.categories.items.is_empty()
                && !self
                    .categories()
                    .any(|c| c == q.category || c / 1000 * 1000 == q.category)
            {
                return Err(Error::Unsupported);
            }
            fields.push(("cat", q.category.to_string()));
        }
        let ids = [
            ("tvdbid", q.tvdb.map(|v| v.to_string())),
            (
                "imdbid",
                q.imdb.as_ref().map(|v| v.trim_start_matches("tt").into()),
            ),
            ("tmdbid", q.tmdb.map(|v| v.to_string())),
        ];
        if let Some(pair) = ids
            .into_iter()
            .find_map(|(key, value)| value.filter(|_| mode.accepts(key)).map(|v| (key, v)))
        {
            fields.push(pair);
        } else if mode.accepts("q") || mode.params.is_empty() {
            fields.push((
                "q",
                if mode.accepts("season") {
                    q.title.clone()
                } else {
                    q.keywords()
                },
            ));
        } else {
            return Err(Error::Unsupported);
        }
        for (key, n) in [("season", q.season), ("ep", q.episode)] {
            if let Some(n) = n
                && mode.accepts(key)
            {
                fields.push((key, n.to_string()));
            }
        }
        Ok(fields)
    }
}

pub(super) fn caps(body: &[u8]) -> Result<Capabilities, Error> {
    let c: Capabilities = from_reader(body).map_err(|_| Error::Invalid)?;
    if ![&c.searching.search, &c.searching.movie, &c.searching.tv]
        .iter()
        .any(|m| m.enabled())
    {
        return Err(Error::Unsupported);
    }
    Ok(c)
}

#[derive(Deserialize)]
struct Feed {
    channel: Channel,
}
#[derive(Deserialize)]
struct Channel {
    #[serde(default)]
    item: Vec<Item>,
}
#[derive(Deserialize)]
struct Item {
    title: Option<String>,
    link: Option<String>,
    enclosure: Option<Enclosure>,
    size: Option<String>,
    #[serde(default)]
    attr: Vec<Attr>,
}
#[derive(Deserialize)]
struct Enclosure {
    #[serde(rename = "@url")]
    url: Option<String>,
    #[serde(rename = "@length")]
    length: Option<String>,
}
#[derive(Deserialize)]
struct Attr {
    #[serde(rename = "@name")]
    name: String,
    #[serde(rename = "@value")]
    value: String,
}
impl Item {
    fn release(self, base: &url::Url) -> Option<Release> {
        let attr = |name: &str| {
            self.attr
                .iter()
                .find(|a| a.name == name)
                .map(|a| a.value.as_str())
        };
        let size = [
            attr("size"),
            self.size.as_deref(),
            self.enclosure.as_ref().and_then(|e| e.length.as_deref()),
        ]
        .into_iter()
        .flatten()
        .filter_map(|s| s.parse::<u64>().ok())
        .find(|&n| n > 0)?;
        let link = self
            .enclosure
            .and_then(|e| e.url)
            .or(self.link)
            .or_else(|| attr("magneturl").map(str::to_owned))?;
        let seeders = attr("seeders").and_then(|v| v.parse().ok());
        let ids = self
            .attr
            .into_iter()
            .filter(|a| matches!(a.name.as_str(), "imdbid" | "tvdbid" | "tmdbid"))
            .map(|a| (a.name, a.value))
            .collect();
        Some(Release {
            title: self.title?,
            link: base.join(&link).ok()?.into(),
            size,
            seeders,
            ids,
        })
    }
}

pub(super) fn results(body: &[u8], endpoint: &str) -> Result<Vec<Release>, Error> {
    let feed: Feed = from_reader(body).map_err(|_| Error::Invalid)?;
    let base = url::Url::parse(endpoint).map_err(|_| Error::Invalid)?;
    let items = feed.channel.item;
    let empty = items.is_empty();
    let results: Vec<_> = items
        .into_iter()
        .filter_map(|item| item.release(&base))
        .collect();
    if !empty && results.is_empty() {
        return Err(Error::Invalid);
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_identifier_and_scoped_query_preserve_torznab_metadata() -> Result<(), Error> {
        let c=caps(br#"<caps><searching><tv-search available="yes" supportedParams="tvdbid,season,ep"/></searching><categories><category id="5000"><subcat id="5040"/></category></categories></caps>"#)?;
        let params = c.parameters(&Query {
            title: "Different".into(),
            tvdb: Some(21),
            season: Some(1),
            episode: Some(3),
            category: 5040,
            ..Query::default()
        })?;
        assert!(params.contains(&("tvdbid", "21".into())));
        assert!(params.contains(&("ep", "3".into())));
        assert!(!params.iter().any(|(k, _)| *k == "q"));
        let feed=br#"<rss xmlns:torznab="urn:test"><channel><item><title>A &amp; B</title><enclosure url="/release" length="0"/><torznab:attr name="size" value="512"/><torznab:attr name="seeders" value="11"/></item></channel></rss>"#;
        let releases = results(feed, "https://local.invalid/api")?;
        assert_eq!(releases[0].title, "A & B");
        assert_eq!(releases[0].seeders, Some(11));
        assert_eq!(releases[0].size, 512);
        Ok(())
    }
}

/// Check archive structure before retiring an existing download.
/// `SABnzbd` handles segment retrieval, repair and unpacking.
#[must_use]
pub fn valid_nzb(data: &[u8]) -> bool {
    let mut reader = Reader::from_reader(data);
    let mut path = Vec::new();
    let mut root = false;
    let mut found = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                if path.is_empty() {
                    if root || e.local_name().as_ref() != "nzb" {
                        return false;
                    }
                    root = true;
                }
                if e.local_name().as_ref() == "segment"
                    && !e
                        .try_get_attribute("bytes")
                        .ok()
                        .flatten()
                        .is_some_and(|attr| attr.value.parse::<u64>().is_ok_and(|bytes| bytes > 0))
                {
                    return false;
                }
                path.push(e.local_name().as_ref().to_owned());
            }
            Ok(Event::End(_)) => {
                path.pop();
            }
            Ok(Event::Text(t)) if !t.as_ref().trim_ascii().is_empty() => {
                if path.is_empty() {
                    return false;
                }
                found |= path == ["nzb", "file", "segments", "segment"];
            }
            Ok(Event::Eof) => return found && path.is_empty(),
            Ok(Event::Empty(_)) if path.is_empty() => return false,
            Err(_) => return false,
            _ => {}
        }
    }
}

#[test]
fn rejects_truncated_or_empty_manifests_before_replacement() {
    let archive = b"<nzb><file><segments><segment bytes='10'>msg</segment></segments></file></nzb>";
    assert!(valid_nzb(archive));
    assert!(!valid_nzb(&archive[..archive.len() - 6]));
    assert!(!valid_nzb(b"<html><nzb/></html>"));
    assert!(!valid_nzb(b"<nzb><file/></nzb>"));
}
