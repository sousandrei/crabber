use super::{
    Value,
    template::{self, Vars},
};

#[derive(Default)]
pub struct Query<'a> {
    pub keywords: &'a str,
    pub category: u32,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub imdb: Option<&'a str>,
    pub tmdb: Option<u64>,
    pub tvdb: Option<u64>,
    pub year: Option<u16>,
}

impl Query<'_> {
    pub(super) fn bind(&self, vars: &mut Vars, categories: &[(String, String)]) {
        let imdb = self.imdb.unwrap_or_default();
        let group = match self.category / 1000 {
            2 => "Movies",
            5 => "TV",
            6 => "XXX",
            _ => "",
        };
        let ids = categories
            .iter()
            .filter(|(_, name)| !group.is_empty() && name.split('/').next() == Some(group))
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>()
            .join(",");
        vars.insert(".Categories".into(), ids);
        vars.insert(".Keywords".into(), self.keywords.into());
        for (name, value) in [
            ("Keywords", self.keywords.into()),
            ("Season", number(self.season)),
            ("Ep", number(self.episode)),
            ("IMDBID", imdb.into()),
            ("IMDBIDShort", imdb.trim_start_matches("tt").into()),
            ("TMDBID", number(self.tmdb)),
            ("TVDBID", number(self.tvdb)),
            ("Year", number(self.year)),
        ] {
            vars.insert(format!(".Query.{name}"), value);
        }
    }
}

fn number(n: Option<impl ToString>) -> String {
    n.map_or_else(String::new, |v| v.to_string())
}

pub fn mappings(caps: &Value) -> Vec<(String, String)> {
    let mut result: Vec<_> = caps["categorymappings"]
        .as_sequence()
        .into_iter()
        .flatten()
        .filter_map(|m| Some((template::scalar(&m["id"])?, m["cat"].as_str()?.to_owned())))
        .collect();
    result.extend(
        caps["categories"]
            .as_mapping()
            .into_iter()
            .flatten()
            .filter_map(|(id, cat)| Some((template::scalar(id)?, cat.as_str()?.to_owned()))),
    );
    result.sort();
    result.dedup();
    result
}

/// Category loops produce repeated parameters. Parse those pairs before encoding them
/// so a keyword can never inject extra fields into the query.
pub fn category_params(pattern: &str, vars: &Vars) -> Option<Vec<(String, String)>> {
    if pattern.contains(".Query") || pattern.contains(".Keywords") {
        return None;
    }
    let expanded = if let Some((before, rest)) = pattern.split_once("{{ range .Categories }}") {
        let rest = rest.replace("{{ end }}", "{{end}}");
        let (body, after) = rest.split_once("{{end}}")?;
        let mut expanded = before.to_owned();
        for id in vars
            .get(".Categories")?
            .split(',')
            .filter(|v| !v.is_empty())
        {
            if !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            {
                return None;
            }
            expanded.push_str(&body.replace("{{.}}", id).replace("{{ . }}", id));
            if expanded.len() > 8192 {
                return None;
            }
        }
        expanded.push_str(after);
        expanded
    } else {
        pattern.to_owned()
    };
    let raw = template::render(&expanded, vars, false)?;
    Some(
        url::form_urlencoded::parse(raw.as_bytes())
            .into_owned()
            .collect(),
    )
}
