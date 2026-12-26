//! Evaluate definition data without executing code or reinterpreting user input.
use regex::Regex;
use serde_yaml_ng::Value;
use std::{collections::BTreeMap, sync::LazyLock};

pub type Vars = BTreeMap<String, String>;

pub fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(if *b { "true" } else { "" }.into()),
        _ => None,
    }
}

pub fn defaults(settings: &Value) -> Vars {
    let mut vars = Vars::from([
        (".True".into(), "true".into()),
        (".False".into(), String::new()),
        (".Categories".into(), String::new()),
    ]);
    for setting in settings.as_sequence().into_iter().flatten() {
        if matches!(
            setting["type"].as_str(),
            Some("select" | "checkbox" | "text")
        ) && let Some(name) = setting["name"].as_str()
            && let Some(value) = scalar(&setting["default"])
        {
            vars.insert(format!(".Config.{name}"), value);
        }
    }
    vars
}

fn function(name: &str, args: &[String]) -> Option<String> {
    let first = args.first()?;
    let truth = |b| if b { "true".to_owned() } else { String::new() };
    Some(match (name, args) {
        ("eq", [a, b]) => truth(a == b),
        ("ne", [a, b]) => truth(a != b),
        ("not", [a]) => truth(a.is_empty()),
        ("and", _) => args
            .iter()
            .find(|s| s.is_empty())
            .or_else(|| args.last())?
            .clone(),
        ("or", _) => args.iter().find(|s| !s.is_empty()).unwrap_or(first).clone(),
        ("join", [v, sep]) => v.split(',').collect::<Vec<_>>().join(sep),
        ("tolower", [v]) => v.to_lowercase(),
        ("toupper", [v]) => v.to_uppercase(),
        ("re_replace", [v, pattern, replacement])
            if v.len() <= 1024 && replacement.len() <= 128 =>
        {
            regex::RegexBuilder::new(pattern)
                .size_limit(524_288)
                .build()
                .ok()?
                .replacen(v, 64, replacement.as_str())
                .into_owned()
        }
        _ => return None,
    })
}

fn expression(tokens: &mut &[&str], vars: &Vars, depth: u8) -> Option<String> {
    if depth > 16 {
        return None;
    }
    let mut args = Vec::new();
    let mut op = None;
    while let Some((&word, rest)) = tokens.split_first() {
        *tokens = rest;
        let arg = match word {
            ")" if depth > 0 => break,
            "(" => expression(tokens, vars, depth + 1)?,
            name if name.starts_with('.') => vars.get(name)?.clone(),
            quoted if quoted.starts_with('"') => serde_json::from_str::<String>(quoted).ok()?,
            name if args.is_empty() && op.is_none() => {
                op = Some(name);
                continue;
            }
            _ => return None,
        };
        args.push(arg);
    }
    match op {
        Some(name) => function(name, &args),
        None if args.len() == 1 => args.pop(),
        _ => None,
    }
}

fn evaluate(text: &str, vars: &Vars) -> Option<String> {
    static TOKEN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#""(?:\\.|[^"\\])*"|[()]|[^\s()"]+"#).unwrap());
    let tokens = TOKEN
        .find_iter(text)
        .map(|m| m.as_str())
        .collect::<Vec<_>>();
    let mut depth = 0;
    for token in &tokens {
        match *token {
            "(" => depth += 1,
            ")" => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return None;
        }
    }
    if depth != 0 {
        return None;
    }
    expression(&mut tokens.as_slice(), vars, 0)
}

pub fn render(mut input: &str, vars: &Vars, path: bool) -> Option<String> {
    if input.len() > 8192 {
        return None;
    }
    let mut result = String::new();
    let mut stack = Vec::new();
    let mut enabled = true;
    while let Some((literal, tail)) = input.split_once("{{") {
        if enabled {
            result.push_str(literal);
        }
        let (tag, rest) = tail.split_once("}}")?;
        input = rest;
        let tag = tag.trim();
        if let Some(condition) = tag.strip_prefix("if ") {
            if stack.len() >= 16 {
                return None;
            }
            stack.push((enabled, false));
            enabled = enabled && !evaluate(condition, vars)?.is_empty();
        } else if tag == "else" {
            let (parent, seen) = stack.last_mut()?;
            if *seen {
                return None;
            }
            *seen = true;
            enabled = *parent && !enabled;
        } else if tag == "end" {
            enabled = stack.pop()?.0;
        } else if enabled {
            let value = evaluate(tag, vars)?;
            if path {
                if matches!(value.as_str(), "." | "..") {
                    return None;
                }
                result.push_str(
                    &url::form_urlencoded::byte_serialize(value.as_bytes())
                        .collect::<String>()
                        .replace('+', "%20"),
                );
            } else {
                result.push_str(&value);
            }
        }
        if result.len() > 8192 {
            return None;
        }
    }
    if !stack.is_empty() {
        return None;
    }
    result.push_str(input);
    Some(result)
}

#[test]
fn nested_conditions_do_not_evaluate_inactive_branches_or_input() {
    let mut vars = defaults(&Value::Null);
    vars.insert(".Keywords".into(), "{{ .Secret }}".into());
    let text = r#"{{ if and .Keywords (ne .Keywords "bad") }}{{ if .False }}{{ .Secret }}{{ else }}{{ .Keywords }}{{ end }}{{ end }}"#;
    assert_eq!(render(text, &vars, false).as_deref(), Some("{{ .Secret }}"));
    assert!(render("{{ if .True }}broken", &vars, false).is_none());
    assert!(render("{{ end }}", &vars, false).is_none());
}
