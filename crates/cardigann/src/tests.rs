use super::*;
use std::io::Write;
use zip::{ZipWriter, write::SimpleFileOptions};

fn fixture(second: &str) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let public = r"---
id: example
name: Example
type: public
language: en
links: [https://example.test/]
requestDelay: 2.5
search:
  paths: [{path: /search}]
  inputs: {q: '{{ if .Keywords }}{{ .Keywords }}{{ else }}latest{{ end }}'}
  rows: {selector: article}
  fields:
    title:
      selector: a
      filters:
        - {name: re_replace, args: ['^Title: (.*)$', '$1']}
    size:
      selector: span
      filters:
        - {name: split, args: ['|', -1]}
        - {name: regexp, args: 'size: (.+)'}
        - {name: replace, args: [Gi, GiB]}
    download: {selector: a, attribute: href}
";
    for (name, data) in [("public", public), ("second", second)] {
        zip.start_file(
            format!("repo/definitions/v11/{name}.yml"),
            SimpleFileOptions::default(),
        )
        .unwrap();
        write!(zip, "\u{feff}{data}").unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn catalog_keeps_gated_sources_and_executes_ordered_field_filters() {
    let defs = catalog(&fixture(
        r"---
id: gated
name: Members
type: private
language: en
links: [https://members.test/]
login: {method: cookie, captcha: {type: challenge}}
caps: {modes: {tv-search: [q, season, ep]}}
",
    ))
    .unwrap();
    let gated = &defs["gated"];
    assert_eq!(gated.blocker(), Some(Blocker::Authentication));
    assert_eq!(gated.login_method.as_deref(), Some("cookie"));
    assert_eq!(gated.modes, ["tv-search"]);

    let source = &defs["example"];
    assert_eq!(source.delay.as_millis(), 2500);
    let search = source.search.as_ref().unwrap();
    let hits = search
        .extract(
            "<article><a href='/file'>Title: Example</a><span>info|size: 1.5 Gi</span></article>",
            &Url::parse(&source.homepage).unwrap(),
        )
        .unwrap();
    assert_eq!(hits[0].title, "Example");
    assert_eq!(hits[0].size, 3 << 29);
    assert!(catalog(&fixture("id: [broken")).is_err());
}

#[test]
fn structured_responses_extract_only_valid_rows_and_scoped_links() {
    for (kind, rows, link, page) in [
        (
            "json",
            "data.items",
            "{selector: file.href}",
            r#"{"data":{"items":[{"name":"Sample","size":123,"file":{"href":"file"}},{"name":"Foreign","size":100,"file":{"href":"//other.test/x"}}]}}"#,
        ),
        (
            "xml",
            "rss > channel > item",
            "{selector: enclosure, attribute: url}",
            r#"<rss><channel><item><name>Sample</name><size>123</size><enclosure url="file"/></item><item><name>Foreign</name><size>100</size><enclosure url="//other.test/x"/></item></channel></rss>"#,
        ),
    ] {
        let rules: Value = serde_yaml_ng::from_str(&format!(
            "
paths:
  - path: /
    response: {{type: {kind}}}
rows: {{selector: '{rows}'}}
fields:
  title: {{selector: name}}
  size: {{selector: size}}
  download: {link}
"
        ))
        .unwrap();
        let fields = response::Fields::compile(&rules, &template::Vars::new()).unwrap();
        let base = Url::parse("https://example.test/").unwrap();
        let hits = fields.extract(page, &base).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].link, "https://example.test/file");
        assert_eq!(hits[0].size, 123);
        assert!(fields.extract("broken", &base).is_err());
    }
}

#[test]
fn nested_releases_inherit_movie_fields_and_keep_links_on_site() {
    let rules: Value = serde_yaml_ng::from_str(r#"
paths: [{response: {type: json}}]
rows:
  selector: data.movies
  attribute: torrents
  multiple: true
  missingAttributeEqualsNoResults: true
  count: {selector: data.count}
fields:
  year: {selector: ..year}
  quality: {selector: quality}
  source: {selector: type}
  short:
    selector: ..name
    filters: [{name: append, args: ' ({{ .Result.year }})'}]
  title:
    selector: ..long
    default: '{{ .Result.short }}'
    filters:
      - {name: replace, args: [":", ""]}
      - {name: append, args: ' {{ .Result.quality }} {{ if eq .Result.source "web" }}WEBRip{{ else }}BRRip{{ end }}'}
  size: {selector: bytes}
  download:
    selector: url
    filters:
      - {name: re_replace, args: ['^https://old\.test/', '{{ .Config.sitelink }}']}
"#).unwrap();
    let fields = response::Fields::compile(&rules, &template::Vars::new()).unwrap();
    let site = Url::parse("https://example.test/").unwrap();
    let page = r#"{"data":{"movies":[
        {"name":"Missing"},
        {"name":"Example","year":2024,"torrents":[
            {"quality":"720p","type":"web","bytes":42,"url":"https://old.test/a"},
            {"quality":"1080p","type":"bluray","bytes":84,"url":"/b"},
            {"quality":"2160p","bytes":99,"url":"https://other.test/c"}
        ]},
        {"long":"Second: Film","torrents":[{"quality":"720p","bytes":10,"url":"/d"}]}
    ]}}"#;
    let hits = fields.extract(page, &site).unwrap();
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0].title, "Example (2024) 720p WEBRip");
    assert_eq!(hits[0].link, "https://example.test/a");
    assert_eq!(hits[1].title, "Example (2024) 1080p BRRip");
    assert_eq!(hits[1].size, 84);
    assert_eq!(hits[2].title, "Second Film 720p BRRip");

    assert!(
        fields
            .extract(r#"{"data":{"count":0}}"#, &site)
            .unwrap()
            .is_empty()
    );
    assert!(fields.extract(r#"{"data":{"count":1}}"#, &site).is_err());
    assert!(
        fields
            .extract(r#"{"data":{"movies":[{"torrents":{}}]}}"#, &site)
            .is_err()
    );
}

#[test]
fn detail_selectors_expand_settings_before_matching_and_still_check_origins() {
    let rules: Value = serde_yaml_ng::from_str(
        r#"
settings:
  - {name: primary, type: select, default: 'magnet:'}
  - {name: backup, type: select, default: '/file/'}
download:
  selectors:
    - {selector: 'a.download[href*="{{ .Config.primary }}"]', attribute: href}
    - {selector: 'a.download[href*="{{ .Config.backup }}"]', attribute: href}
"#,
    )
    .unwrap();
    let download = response::Download::parse(&rules["download"], &rules["settings"]).unwrap();
    let site = Url::parse("https://example.test/").unwrap();
    let resolve = |body| download.resolve(&site, "https://example.test/details", body);
    let links = r#"<a class="download" href="https://other.test/file/1"></a>
        <a class="download" href="magnet:?xt=example"></a>"#;
    assert_eq!(resolve(links).unwrap(), "magnet:?xt=example");
    assert_eq!(
        resolve(r#"<a class="download" href="/file/2"></a>"#).unwrap(),
        "https://example.test/file/2"
    );
    assert!(resolve(r#"<a class="download" href="https://other.test/file/3"></a>"#).is_err());
    assert!(response::Download::parse(&rules["download"], &Value::Null).is_err());
}
