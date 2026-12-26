//! Declarative transformations on a single result field.
use regex::{Regex, RegexBuilder};
use serde_yaml_ng::Value;

#[derive(Clone)]
pub(super) enum Filter {
    Capture(Regex),
    Substitute(Regex, String),
    Split(char, i32),
    Trim(Option<char>),
    Append(String),
    Prepend(String),
    Lower,
    Upper,
}

fn literal(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    (!s.contains("{{") && s.len() <= 256).then(|| s.to_owned())
}

fn pattern(s: &str) -> Option<Regex> {
    RegexBuilder::new(s).size_limit(512 * 1024).build().ok()
}

impl Filter {
    pub fn parse(v: &Value) -> Option<Self> {
        let args = &v["args"];
        Some(match v["name"].as_str()? {
            "regexp" => Self::Capture(pattern(args.as_str()?)?),
            "re_replace" => Self::Substitute(pattern(args[0].as_str()?)?, literal(&args[1])?),
            "replace" => Self::Substitute(
                pattern(&regex::escape(&literal(&args[0])?))?,
                literal(&args[1])?.replace('$', "$$"),
            ),
            "split" => Self::Split(
                args[0].as_str()?.chars().next()?,
                if let Some(n) = args[1].as_i64() {
                    n.try_into().ok()?
                } else {
                    args[1].as_str()?.parse().ok()?
                },
            ),
            "trim" => Self::Trim(args.as_str().and_then(|s| s.chars().next())),
            "append" => Self::Append(literal(args)?),
            "prepend" => Self::Prepend(literal(args)?),
            "tolower" => Self::Lower,
            "toupper" => Self::Upper,
            _ => return None,
        })
    }

    pub fn apply(&self, input: String) -> Option<String> {
        if input.len() > 8192 {
            return None;
        }
        let result = match self {
            Self::Capture(re) => re.captures(&input)?.get(1)?.as_str().to_owned(),
            Self::Substitute(re, to) => {
                let mut output = String::new();
                let mut end = 0;
                for hit in re.captures_iter(&input) {
                    let m = hit.get(0)?;
                    output.push_str(&input[end..m.start()]);
                    hit.expand(to, &mut output);
                    if output.len() > 8192 {
                        return None;
                    }
                    end = m.end();
                }
                output.push_str(&input[end..]);
                output
            }
            Self::Split(sep, n) => {
                let mut parts = input.split(*sep);
                let index = usize::try_from(n.unsigned_abs()).ok()?;
                if *n < 0 {
                    parts.nth_back(index - 1)?
                } else {
                    parts.nth(index)?
                }
                .to_owned()
            }
            Self::Trim(Some(c)) => input.trim_matches(*c).to_owned(),
            Self::Trim(None) => input.trim().to_owned(),
            Self::Append(s) => input + s,
            Self::Prepend(s) => s.clone() + &input,
            Self::Lower => input.to_lowercase(),
            Self::Upper => input.to_uppercase(),
        };
        (result.len() <= 8192).then_some(result)
    }
}
