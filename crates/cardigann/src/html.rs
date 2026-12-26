use super::{Error, Hit, Url, Value};
use scraper::{ElementRef, Html, Selector};

#[derive(Clone)]
pub(super) struct Search {
    path: String,
    params: Vec<(String, String)>,
    rows: Selector,
    title: Field,
    size: Field,
    link: Field,
    seeders: Option<Field>,
}

#[derive(Clone)]
struct Field(Selector, Option<String>);

impl Field {
    fn parse(v: &Value) -> Option<Self> {
        if !v["filters"].is_null() {
            return None;
        }
        Some(Self(
            Selector::parse(v["selector"].as_str()?).ok()?,
            v["attribute"].as_str().map(str::to_owned),
        ))
    }
    fn read(&self, row: ElementRef<'_>) -> Option<String> {
        let node = row.select(&self.0).next()?;
        if let Some(attr) = &self.1 {
            return node.attr(attr).map(str::to_owned);
        }
        Some(node.text().collect::<String>().trim().to_owned())
    }
}

fn bytes(s: &str) -> Option<u64> {
    let normalized = s.to_ascii_lowercase().replace([',', ' '], "");
    let at = normalized
        .find(char::is_alphabetic)
        .unwrap_or(normalized.len());
    let (number, unit) = normalized.split_at(at);
    let factor = match unit {
        "" | "b" => 1,
        "kb" | "kib" => 1 << 10,
        "mb" | "mib" => 1 << 20,
        "gb" | "gib" => 1 << 30,
        "tb" | "tib" => 1 << 40,
        _ => return None,
    };
    let (n, f) = number.split_once('.').unwrap_or((number, ""));
    let scale = 10_u128.checked_pow(f.len().try_into().ok()?)?;
    let amount = n
        .parse::<u128>()
        .ok()?
        .checked_mul(factor)?
        .checked_add(f.parse::<u128>().unwrap_or_default().checked_mul(factor)? / scale)?;
    u64::try_from(amount).ok().filter(|v| *v != 0)
}

fn input(value: &Value, settings: &Value) -> Option<String> {
    let Some(text) = value.as_str() else {
        return value.as_u64().map(|n| n.to_string());
    };
    let Some(name) = text
        .strip_prefix("{{ .Config.")
        .and_then(|v| v.strip_suffix(" }}"))
    else {
        return Some(text.to_owned());
    };

    let option = settings
        .as_sequence()?
        .iter()
        .find(|setting| setting["name"] == name && setting["type"] == "select")?;
    let default = &option["default"];
    default
        .as_str()
        .map(str::to_owned)
        .or_else(|| default.as_u64().map(|n| n.to_string()))
}

const KEYWORDS: &str = "{{ .Keywords }}";

fn search_path(path: &str) -> Option<String> {
    let mut path = path.to_owned();
    if let Some((before, rest)) = path.split_once("{{ if .Keywords }}") {
        let (branches, after) = rest.split_once("{{ end }}")?;
        let search = branches
            .split_once("{{ else }}")
            .map_or(branches, |(yes, _)| yes);
        path = format!("{before}{search}{after}");
    }
    (!path.replace(KEYWORDS, "").contains("{{")).then_some(path)
}

impl Search {
    pub fn parse(v: &Value, settings: &Value) -> Option<Self> {
        let first = &v["paths"][0];
        let path = search_path(first["path"].as_str()?)?;
        if !first["method"]
            .as_str()
            .is_none_or(|m| m.eq_ignore_ascii_case("get"))
        {
            return None;
        }
        let mut params = Vec::new();
        for inputs in [&v["inputs"], &first["inputs"]] {
            if let Some(map) = inputs.as_mapping() {
                for (k, v) in map {
                    let s = input(v, settings)?;
                    if s.replace("{{ .Keywords }}", "").contains("{{") {
                        return None;
                    }
                    params.push((k.as_str()?.to_owned(), s));
                }
            }
        }
        if !path.contains(KEYWORDS) && !params.iter().any(|(_, v)| v.contains("{{ .Keywords }}")) {
            return None;
        }
        let fields = &v["fields"];
        Some(Self {
            path,
            params,
            rows: Selector::parse(v["rows"]["selector"].as_str()?).ok()?,
            title: Field::parse(&fields["title"])?,
            size: Field::parse(&fields["size"])?,
            link: Field::parse(&fields["download"]).or_else(|| Field::parse(&fields["magnet"]))?,
            seeders: Field::parse(&fields["seeders"]),
        })
    }

    pub fn url(&self, base: &Url, keywords: &str) -> Result<String, Error> {
        let encoded = url::form_urlencoded::byte_serialize(keywords.as_bytes())
            .collect::<String>()
            .replace('+', "%20");
        if self.path.contains(KEYWORDS) && matches!(keywords, "." | "..") {
            return Err(Error::Invalid);
        }
        let mut url = base
            .join(&self.path.replace(KEYWORDS, &encoded))
            .map_err(|_| Error::Invalid)?;
        if url.origin() != base.origin()
            || !url.path().starts_with(base.path())
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(Error::Invalid);
        }
        for (k, v) in &self.params {
            url.query_pairs_mut()
                .append_pair(k, &v.replace("{{ .Keywords }}", keywords));
        }
        Ok(url.into())
    }

    pub fn extract(&self, page: &str, base: &Url) -> Result<Vec<Hit>, Error> {
        let html = Html::parse_document(page);
        let mut rows = html.select(&self.rows).peekable();
        let empty = rows.peek().is_none();
        let hits: Vec<_> = rows
            .filter_map(|row| {
                let title = self.title.read(row)?;
                let link = base.join(&self.link.read(row)?).ok()?;
                if link.scheme() != "magnet" && link.origin() != base.origin() {
                    return None;
                }
                let size = bytes(&self.size.read(row)?)?;
                let seeders = self
                    .seeders
                    .as_ref()
                    .and_then(|f| f.read(row)?.parse().ok());
                Some(Hit {
                    title,
                    link: link.into(),
                    size,
                    seeders,
                })
            })
            .collect();
        if hits.is_empty() && !empty {
            return Err(Error::Invalid);
        }
        Ok(hits)
    }
}

#[test]
fn public_get_encodes_keywords_and_limits_downloads_to_the_source() {
    let mut definition: Value = serde_yaml_ng::from_str(
        r"
paths: [{path: /search}]
inputs: {q: '{{ .Keywords }}'}
rows: {selector: article}
fields:
  title: {selector: a}
  size: {selector: span}
  download: {selector: a, attribute: href}
",
    )
    .unwrap();
    let search = Search::parse(&definition, &Value::Null).unwrap();
    let base = Url::parse("https://example.test/").unwrap();
    assert_eq!(
        search.url(&base, "A & B").unwrap(),
        "https://example.test/search?q=A+%26+B"
    );

    let hits = search
        .extract(
            "<article><a href='/one'>A</a><span>1.5 GiB</span></article>
        <article><a href='//other.test/file'>B</a><span>4 GiB</span></article>",
            &base,
        )
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].size, 3 << 29);
    assert_eq!(hits[0].link, "https://example.test/one");

    definition["inputs"]["f"] = Value::String("{{ .Config.filter-id }}".into());
    let settings =
        serde_yaml_ng::from_str("[{name: filter-id, type: select, default: 0}]").unwrap();
    let configured = Search::parse(&definition, &settings).unwrap();
    assert!(configured.url(&base, "example").unwrap().contains("&f=0"));
    assert!(Search::parse(&definition, &Value::Null).is_none());
    definition["inputs"].as_mapping_mut().unwrap().remove("f");
    definition["inputs"]["q"] = Value::String("{{ .Config.key }} {{ .Keywords }}".into());
    assert!(Search::parse(&definition, &Value::Null).is_none());
}

#[test]
fn template_keywords_cannot_inject_query_parameters_or_change_hosts() {
    let definition: Value = serde_yaml_ng::from_str(
        r"
paths: [{path: '{{ if .Keywords }}search/?q={{ .Keywords }}{{ else }}latest/{{ end }}'}]
rows: {selector: article}
fields:
  title: {selector: a}
  size: {selector: span}
  magnet: {selector: a, attribute: href}
",
    )
    .unwrap();
    let mut search = Search::parse(&definition, &Value::Null).unwrap();
    let base = Url::parse("https://example.test/").unwrap();
    let url = Url::parse(&search.url(&base, "//evil.test/?x=1 &key=y").unwrap()).unwrap();
    assert_eq!(url.query_pairs().count(), 1);
    assert_eq!(
        url.query_pairs().next().unwrap().1,
        "//evil.test/?x=1 &key=y"
    );
    search.path = "//other.test/{{ .Keywords }}".to_owned();
    assert!(search.url(&base, "example").is_err());
    assert!(search_path("{{ if .Keywords }}{{ .Config.key }}{{ end }}").is_none());
}
