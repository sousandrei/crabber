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
