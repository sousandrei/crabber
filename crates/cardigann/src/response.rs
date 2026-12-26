use super::{Blocker, Error, Hit, Url, Value, filters::Filter, template};
use scraper::{ElementRef, Html, Selector};
use serde_json::Value as Json;

#[derive(Clone)]
enum Rows {
    Html(Selector),
    Json(String, Option<String>),
    Xml(Vec<String>),
}

#[derive(Clone)]
pub(super) struct Fields {
    rows: Rows,
    title: Field,
    size: Field,
    links: Vec<Field>,
    seeders: Option<Field>,
}

#[derive(Clone, Copy)]
enum Row<'a> {
    Html(ElementRef<'a>),
    Json(&'a Json),
    Xml(roxmltree::Node<'a, 'a>),
}

fn json_path<'a>(mut data: &'a Json, path: &str) -> Option<&'a Json> {
    for part in path
        .trim_start_matches('$')
        .split(['.', '[', ']'])
        .filter(|s| !s.is_empty())
    {
        data = if data.is_array() {
            data.get(part.parse::<usize>().ok()?)?
        } else {
            data.get(part)?
        };
    }
    Some(data)
}

#[derive(Clone)]
struct Field {
    key: String,
    css: Option<Selector>,
    attribute: Option<String>,
    constant: Option<String>,
    expression: Option<Box<Expression>>,
    filters: Vec<Filter>,
}

#[derive(Clone)]
struct Expression {
    text: String,
    defaults: template::Vars,
    inputs: Vec<(String, Field)>,
}

impl Expression {
    fn compile(text: &str, fields: &Value, rows: &Rows, vars: &template::Vars) -> Option<Self> {
        static RESULT: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r"\.Result\.([\w-]+)").unwrap());
        let mut probe = vars.clone();
        let mut inputs = Vec::new();
        for found in RESULT.captures_iter(text) {
            if probe.contains_key(&found[0]) {
                continue;
            }
            if inputs.len() >= 16 {
                return None;
            }
            // Bind direct row fields only. Cycles and chained programs remain unsupported.
            let field = Field::parse(&fields[&found[1]], rows, vars)?;
            probe.insert(found[0].to_owned(), "sample".to_owned());
            inputs.push((found[0].to_owned(), field));
        }
        template::render(text, &probe, false)?;
        Some(Self {
            text: text.to_owned(),
            defaults: vars.clone(),
            inputs,
        })
    }

    fn evaluate(&self, row: Row<'_>) -> Option<String> {
        let mut vars = self.defaults.clone();
        for (name, input) in &self.inputs {
            vars.insert(name.clone(), input.read(row).unwrap_or_default());
        }
        template::render(&self.text, &vars, false).filter(|s| !s.trim().is_empty())
    }
}

impl Field {
    fn bind(name: &str, fields: &Value, rows: &Rows, vars: &template::Vars) -> Option<Self> {
        let mut spec = fields[name].clone();
        if let Some(text) = spec["text"].as_str().filter(|s| s.contains(".Result.")) {
            let expression = Expression::compile(text, fields, rows, vars)?;
            spec["text"] = Value::String(String::new());
            let mut field = Self::parse(&spec, rows, vars)?;
            field.expression = Some(Box::new(expression));
            return Some(field);
        }
        Self::parse(&spec, rows, vars)
    }

    fn parse(v: &Value, rows: &Rows, vars: &template::Vars) -> Option<Self> {
        let constant = template::scalar(&v["text"]).and_then(|s| template::render(&s, vars, false));
        let key = if constant.is_some() {
            ""
        } else {
            v["selector"].as_str()?
        };
        let css = if matches!(rows, Rows::Html(_)) && constant.is_none() {
            Some(Selector::parse(key).ok()?)
        } else {
            None
        };

        let mut filters = Vec::new();
        if !v["filters"].is_null() {
            let steps = v["filters"].as_sequence()?;
            if steps.len() > 32 {
                return None;
            }
            for step in steps {
                let mut step = step.clone();
                if let Some(args) = step["args"].as_sequence_mut() {
                    for arg in args {
                        if let Some(text) = arg.as_str().filter(|s| s.contains("{{")) {
                            *arg = Value::String(template::render(text, vars, false)?);
                        }
                    }
                }
                filters.push(Filter::parse(&step)?);
            }
        }
        Some(Self {
            key: key.to_owned(),
            css,
            attribute: v["attribute"].as_str().map(str::to_owned),
            constant,
            expression: None,
            filters,
        })
    }

    fn read(&self, row: Row<'_>) -> Option<String> {
        let text = if let Some(expr) = &self.expression {
            expr.evaluate(row)?
        } else if let Some(value) = &self.constant {
            value.clone()
        } else {
            match row {
                Row::Html(row) => {
                    let node = row.select(self.css.as_ref()?).next()?;
                    if let Some(attr) = &self.attribute {
                        node.attr(attr)?.to_owned()
                    } else {
                        node.text().collect::<String>().trim().to_owned()
                    }
                }
                Row::Json(row) => match json_path(row, &self.key)? {
                    Json::String(v) => v.clone(),
                    Json::Number(v) => v.to_string(),
                    _ => return None,
                },
                Row::Xml(row) => {
                    let node = row
                        .descendants()
                        .find(|node| node.is_element() && node.tag_name().name() == self.key)?;
                    if let Some(attr) = &self.attribute {
                        node.attribute(attr.as_str())?.to_owned()
                    } else {
                        node.text()?.trim().to_owned()
                    }
                }
            }
        };
        self.filters
            .iter()
            .try_fold(text, |value, filter| filter.apply(value))
    }
}

impl Fields {
    pub fn compile(v: &Value, vars: &template::Vars) -> Result<Self, Blocker> {
        let rows = v["rows"]["selector"].as_str().ok_or(Blocker::Rows)?;
        let kind = v["paths"][0]["response"]["type"].as_str().unwrap_or("html");
        let rows = match kind.to_ascii_lowercase().as_str() {
            "html" => Rows::Html(Selector::parse(rows).map_err(|_| Blocker::Rows)?),
            "json" => Rows::Json(
                rows.to_owned(),
                v["rows"]["attribute"].as_str().map(str::to_owned),
            ),
            "xml" => Rows::Xml(rows.split('>').map(|v| v.trim().to_owned()).collect()),
            _ => return Err(Blocker::Response),
        };
        let field = |name: &str| Field::bind(name, &v["fields"], &rows, vars);
        let links: Vec<_> = ["download", "magnet"]
            .into_iter()
            .filter_map(field)
            .collect();
        if links.is_empty() {
            return Err(Blocker::Download);
        }
        Ok(Self {
            title: field("title").ok_or(Blocker::Title)?,
            size: field("size").ok_or(Blocker::Size)?,
            links,
            seeders: field("seeders"),
            rows,
        })
    }

    fn hit(&self, row: Row<'_>, base: &Url) -> Option<Hit> {
        let link = self
            .links
            .iter()
            .find_map(|f| safe_link(base, &f.read(row)?))?;
        Some(Hit {
            title: self.title.read(row)?,
            link,
            size: bytes(&self.size.read(row)?)?,
            seeders: self
                .seeders
                .as_ref()
                .and_then(|f| f.read(row)?.parse().ok()),
        })
    }

    pub fn extract(&self, page: &str, base: &Url) -> Result<Vec<Hit>, Error> {
        let mut hits = Vec::new();
        let mut seen = false;
        let mut visit = |row: Row<'_>| {
            seen = true;
            if let Some(hit) = self.hit(row, base) {
                hits.push(hit);
            }
        };
        match &self.rows {
            Rows::Html(selector) => {
                let html = Html::parse_document(page);
                for row in html.select(selector) {
                    visit(Row::Html(row));
                }
            }
            Rows::Json(path, attribute) => {
                let data = serde_json::from_str(page).map_err(|_| Error::Invalid)?;
                let rows = json_path(&data, path)
                    .and_then(Json::as_array)
                    .ok_or(Error::Invalid)?;
                for row in rows {
                    if let Some(attr) = attribute {
                        let fields = json_path(row, attr).ok_or(Error::Invalid)?;
                        visit(Row::Json(fields));
                    } else {
                        visit(Row::Json(row));
                    }
                }
            }
            Rows::Xml(path) => {
                let doc = roxmltree::Document::parse(page).map_err(|_| Error::Invalid)?;
                for node in doc.descendants().filter(roxmltree::Node::is_element) {
                    if node
                        .ancestors()
                        .map(|n| n.tag_name().name())
                        .take(path.len())
                        .eq(path.iter().rev().map(String::as_str))
                    {
                        visit(Row::Xml(node));
                    }
                }
            }
        }
        if seen && hits.is_empty() {
            return Err(Error::Invalid);
        }
        Ok(hits)
    }
}

pub(super) fn safe_link(base: &Url, value: &str) -> Option<String> {
    if value.trim().is_empty() {
        return None;
    }
    let link = base.join(value).ok()?;
    if link.scheme() == "magnet" {
        return link.as_str().starts_with("magnet:?").then(|| link.into());
    }
    (link.origin() == base.origin()
        && link.path().starts_with(base.path())
        && link.username().is_empty()
        && link.password().is_none()
        && link.fragment().is_none())
    .then(|| link.into())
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

/// A definition may point at an HTML details page instead of the payload.
#[derive(Clone, Default)]
pub(super) struct Download(Vec<Field>);

impl Download {
    pub fn parse(spec: &Value, settings: &Value) -> Result<Self, Blocker> {
        if spec.is_null() {
            return Ok(Self::default());
        }
        if !spec["before"].is_null()
            || !spec["infohash"].is_null()
            || spec["method"]
                .as_str()
                .is_some_and(|s| !s.eq_ignore_ascii_case("get"))
        {
            return Err(Blocker::Download);
        }
        let Some(selectors) = spec["selectors"].as_sequence() else {
            return Err(Blocker::Download);
        };
        let rows = Rows::Html(Selector::parse("html").map_err(|_| Blocker::Rows)?);
        let vars = template::defaults(settings);
        let fields: Vec<_> = selectors
            .iter()
            .filter_map(|s| Field::parse(s, &rows, &vars))
            .collect();
        if fields.is_empty() {
            return Err(Blocker::Download);
        }
        Ok(Self(fields))
    }

    pub fn direct(&self) -> bool {
        self.0.is_empty()
    }

    pub fn resolve(&self, base: &Url, page_url: &str, body: &str) -> Result<String, Error> {
        let page = Url::parse(page_url).map_err(|_| Error::Invalid)?;
        let document = Html::parse_document(body);
        let row = Row::Html(document.root_element());
        self.0
            .iter()
            .find_map(|field| {
                let value = field.read(row)?;
                let target = page.join(&value).ok()?;
                safe_link(base, target.as_str()).filter(|s| s != page_url)
            })
            .ok_or(Error::Invalid)
    }
}
