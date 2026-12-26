use super::response::Fields;
use super::template::{self, Vars};
use super::{Blocker, Error, Hit, Url, Value};

#[derive(Clone)]
pub(super) struct Search {
    vars: Vars,
    path: String,
    params: Vec<(String, String)>,
    fields: Fields,
}

impl Search {
    pub fn compile(v: &Value, settings: &Value) -> Result<Self, Blocker> {
        let vars = template::defaults(settings);
        let first = &v["paths"][0];
        let path = first["path"].as_str().ok_or(Blocker::Request)?.to_owned();
        if first["method"]
            .as_str()
            .is_some_and(|m| !m.eq_ignore_ascii_case("get"))
        {
            return Err(Blocker::Request);
        }
        let mut params = std::collections::BTreeMap::new();
        let global = if first["inheritinputs"] == false {
            &Value::Null
        } else {
            &v["inputs"]
        };
        for inputs in [global, &first["inputs"]] {
            for (key, value) in inputs.as_mapping().into_iter().flatten() {
                params.insert(
                    key.as_str().ok_or(Blocker::Request)?.to_owned(),
                    template::scalar(value).ok_or(Blocker::Request)?,
                );
            }
        }
        let params = params.into_iter().collect::<Vec<_>>();
        let mut probe = vars.clone();
        super::Query {
            keywords: "probe",
            ..Default::default()
        }
        .bind(&mut probe, &[]);
        probe.insert(".Categories".into(), "1,2".into());
        let mut scoped = false;
        for (key, value) in
            std::iter::once(("", &path)).chain(params.iter().map(|(k, v)| (k.as_str(), v)))
        {
            if key == "$raw" {
                super::query::category_params(value, &probe).ok_or(Blocker::Request)?;
                continue;
            }
            let resolved = template::render(value, &probe, false).ok_or(Blocker::Request)?;
            scoped |= resolved.contains("probe");
        }
        if !scoped {
            return Err(Blocker::Request);
        }
        let fields = Fields::compile(v, &vars)?;
        Ok(Self {
            vars,
            path,
            params,
            fields,
        })
    }

    pub fn url(&self, base: &Url, keywords: &str) -> Result<String, Error> {
        self.scoped_url(
            base,
            &super::Query {
                keywords,
                ..Default::default()
            },
            &[],
        )
    }

    pub fn scoped_url(
        &self,
        base: &Url,
        query: &super::Query<'_>,
        categories: &[(String, String)],
    ) -> Result<String, Error> {
        let mut vars = self.vars.clone();
        query.bind(&mut vars, categories);
        let path = template::render(&self.path, &vars, true).ok_or(Error::Invalid)?;
        let mut url = base.join(&path).map_err(|_| Error::Invalid)?;
        if url.origin() != base.origin()
            || !url.path().starts_with(base.path())
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(Error::Invalid);
        }
        for (k, v) in &self.params {
            if k == "$raw" {
                url.query_pairs_mut()
                    .extend_pairs(super::query::category_params(v, &vars).ok_or(Error::Invalid)?);
            } else {
                let value = template::render(v, &vars, false).ok_or(Error::Invalid)?;
                if !value.is_empty() {
                    url.query_pairs_mut().append_pair(k, &value);
                }
            }
        }
        Ok(url.into())
    }

    pub fn extract(&self, page: &str, base: &Url) -> Result<Vec<Hit>, Error> {
        self.fields.extract(page, base)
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
    let search = Search::compile(&definition, &Value::Null).unwrap();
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
    let configured = Search::compile(&definition, &settings).unwrap();
    let configured_url = Url::parse(&configured.url(&base, "example").unwrap()).unwrap();
    assert!(
        configured_url
            .query_pairs()
            .any(|(key, value)| key == "f" && value == "0")
    );
    assert!(Search::compile(&definition, &Value::Null).is_err());
    definition["inputs"].as_mapping_mut().unwrap().remove("f");
    definition["inputs"]["q"] = Value::String("{{ .Config.key }} {{ .Keywords }}".into());
    assert!(Search::compile(&definition, &Value::Null).is_err());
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
    let mut search = Search::compile(&definition, &Value::Null).unwrap();
    let base = Url::parse("https://example.test/").unwrap();
    let url = Url::parse(&search.url(&base, "//evil.test/?x=1 &key=y").unwrap()).unwrap();
    assert_eq!(url.query_pairs().count(), 1);
    assert_eq!(
        url.query_pairs().next().unwrap().1,
        "//evil.test/?x=1 &key=y"
    );
    search.path = "//other.test/{{ .Keywords }}".to_owned();
    assert!(search.url(&base, "example").is_err());
    assert!(template::render("{{ .Config.key }}", &search.vars, false).is_none());
}
