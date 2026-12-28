use super::api::{RetentionPolicy as Policy, SetupSettings};
use crate::configuration::Deployment;
use connectrpc::ConnectError;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn set(deploy: &Deployment, data: &mut Value, key: &str, value: Value) -> Result<(), ConnectError> {
    if deploy.locked(key) {
        return Err(ConnectError::failed_precondition(
            "This setting is managed by the deployment",
        ));
    }
    let mut slot = data;
    for segment in key.split('.') {
        slot = &mut slot[segment];
    }
    *slot = value;
    Ok(())
}

// Default to full validation for new fields and mixed edits.
pub(super) fn policy_only(input: &SetupSettings) -> bool {
    let patch = SetupSettings {
        adult_enabled: input.adult_enabled,
        requester_only: input.requester_only,
        retention: input.retention,
        ..Default::default()
    };
    patch != SetupSettings::default() && input == &patch
}

pub(super) fn merge(
    deploy: &Deployment,
    mut data: Value,
    input: &SetupSettings,
    default_root: Option<&str>,
) -> Result<Value, ConnectError> {
    let media = input.media.as_deref().or(default_root);
    if let Some(key) = &input.tmdb_key {
        if key.is_empty() {
            if deploy.locked("tmdb.key") {
                return Err(ConnectError::failed_precondition(
                    "TMDB is managed by the deployment",
                ));
            }
            if let Some(object) = data.as_object_mut() {
                object.remove("tmdb");
            }
        } else {
            set(deploy, &mut data, "tmdb.key", json!(key))?;
        }
    }
    let root = || media.ok_or_else(|| ConnectError::invalid_argument("Choose a media folder"));
    if let Some(path) = &input.media {
        set(deploy, &mut data, "indexers.media", json!(path))?;
    }
    if let Some(remote) = &input.jellyfin_media {
        set(
            deploy,
            &mut data,
            "jellyfin.paths",
            json!({"local":root()?,"remote":remote}),
        )?;
    }
    if input.qbittorrent.is_set() {
        let q = &input.qbittorrent;
        let mut value = json!({"url":q.url});
        for (key, v) in [
            ("key", &q.key),
            ("username", &q.username),
            ("password", &q.password),
        ] {
            if let Some(v) = v {
                value[key] = json!(v);
            }
        }
        if let Some(remote) = &q.remote {
            value["paths"] = json!({"local":root()?,"remote":remote});
        }
        set(deploy, &mut data, "qbittorrent", value)?;
    }

    if input.remove_sabnzbd {
        if deploy.locked("sabnzbd") {
            return Err(ConnectError::failed_precondition(
                "SABnzbd is managed by the deployment",
            ));
        }
        if let Some(saved) = data.as_object_mut() {
            saved.remove("sabnzbd");
        }
    } else if input.sabnzbd.is_set() {
        let s = &input.sabnzbd;
        let complete = s
            .complete
            .as_deref()
            .ok_or_else(|| ConnectError::invalid_argument("Choose a completed NZB folder"))?;
        let mut value = json!({"url":s.url,"key":s.key,"complete":complete});
        if let Some(remote) = &s.remote {
            value["remote"] = json!(remote);
        }
        set(deploy, &mut data, "sabnzbd", value)?;
    }

    indexers(deploy, &mut data, input)?;
    if let Some(value) = input.requester_only {
        set(
            deploy,
            &mut data,
            "history",
            json!(if value { "requester" } else { "anyone" }),
        )?;
    }
    let policy = match input.retention.as_known() {
        Some(Policy::KeepEverything) => "keep_everything",
        Some(Policy::Balanced) => "balanced",
        Some(Policy::SaveSpace) => "save_space",
        Some(Policy::Unspecified) => return Ok(data),
        _ => return Err(ConnectError::invalid_argument("Unknown retention policy")),
    };
    set(deploy, &mut data, "retention", json!(policy))?;
    Ok(data)
}

fn indexers(
    deploy: &Deployment,
    data: &mut Value,
    input: &SetupSettings,
) -> Result<(), ConnectError> {
    let mut seen = BTreeSet::new();
    for removed in &input.remove_sources {
        let id = removed.to_ascii_lowercase();
        if deploy.locked(&format!("indexers.sources.{id}"))
            || !seen.insert(id.clone())
            || data
                .get_mut("indexers")
                .and_then(|i| i.get_mut("sources"))
                .and_then(Value::as_object_mut)
                .and_then(|s| s.remove(&id))
                .is_none()
        {
            return Err(ConnectError::invalid_argument(
                "Choose an existing editable indexer",
            ));
        }
    }
    if let Some(adult) = input.adult_enabled {
        set(deploy, data, "adult", json!(adult))?;
    }
    if let Some(url) = &input.flaresolverr_url {
        let parsed = url::Url::parse(url)
            .map_err(|_| ConnectError::invalid_argument("Check FlareSolverr URL"))?;
        if !matches!(parsed.scheme(), "http" | "https")
            || !parsed.has_host()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
        {
            return Err(ConnectError::invalid_argument("Check FlareSolverr URL"));
        }
        set(deploy, data, "indexers.flaresolverr", json!(url))?;
    }
    for source in &input.sources {
        let id = source.id.to_ascii_lowercase();
        if id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            || !seen.insert(id.clone())
        {
            return Err(ConnectError::invalid_argument(
                "Use distinct indexer IDs containing letters, digits, hyphens or underscores",
            ));
        }
        let mut value = json!({"kind":source.kind,"flaresolverr":source.flaresolverr});
        for (key, v) in [
            ("url", &source.url),
            ("key", &source.key),
            ("username", &source.username),
            ("password", &source.password),
            ("cookie", &source.cookie),
        ] {
            if let Some(v) = v {
                value[key] = json!(v);
            }
        }
        set(deploy, data, &format!("indexers.sources.{id}"), value)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{SetupSettings, policy_only};

    #[test]
    fn only_explicit_local_changes_skip_connection_checks() {
        let mut input = SetupSettings::default();
        assert!(!policy_only(&input));
        input.adult_enabled = Some(false);
        assert!(policy_only(&input));
        input.requester_only = Some(true);
        assert!(policy_only(&input));
        input.remove_sources.push("source".into());
        assert!(!policy_only(&input));
        input.remove_sources.clear();
        input.tmdb_key = Some(String::new());
        assert!(!policy_only(&input));
    }
}
