use super::{Error, Json, Row, Value};

#[derive(Clone)]
pub(super) struct JsonRows {
    path: String,
    attribute: Option<String>,
    multiple: bool,
    skip_missing: bool,
    count: Option<String>,
}

impl JsonRows {
    pub fn new(path: &str, spec: &Value) -> Self {
        Self {
            path: path.to_owned(),
            attribute: spec["attribute"].as_str().map(str::to_owned),
            multiple: spec["multiple"] == true,
            skip_missing: spec["missingAttributeEqualsNoResults"] == true,
            count: spec["count"]["selector"].as_str().map(str::to_owned),
        }
    }

    pub fn visit(&self, page: &str, mut visit: impl FnMut(Row<'_>)) -> Result<(), Error> {
        let data = serde_json::from_str(page).map_err(|_| Error::Invalid)?;
        let Some(rows) = lookup(&data, &self.path) else {
            return match self.count.as_ref().and_then(|path| lookup(&data, path)) {
                Some(count) if count.as_u64() == Some(0) => Ok(()),
                _ => Err(Error::Invalid),
            };
        };

        for parent in rows.as_array().ok_or(Error::Invalid)? {
            let Some(attr) = &self.attribute else {
                visit(Row::Json(parent, None));
                continue;
            };
            let Some(value) = lookup(parent, attr).filter(|v| !v.is_null()) else {
                if self.skip_missing {
                    continue;
                }
                return Err(Error::Invalid);
            };

            if self.multiple {
                for child in value.as_array().ok_or(Error::Invalid)? {
                    visit(Row::Json(child, Some(parent)));
                }
            } else {
                visit(Row::Json(value, Some(parent)));
            }
        }
        Ok(())
    }
}

pub(super) fn field(row: &Json, parent: Option<&Json>, key: &str) -> Option<String> {
    let value = match key.strip_prefix("..") {
        Some(path) => lookup(parent?, path)?,
        None => lookup(row, key)?,
    };
    match value {
        Json::String(v) => Some(v.clone()),
        Json::Number(v) => Some(v.to_string()),
        _ => None,
    }
}

fn lookup<'a>(mut data: &'a Json, path: &str) -> Option<&'a Json> {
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
