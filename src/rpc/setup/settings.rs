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

pub(super) fn merge(
    deploy: &Deployment,
    mut data: Value,
    input: &SetupSettings,
    default_root: Option<&str>,
) -> Result<Value, ConnectError> {
    let media = input.media.as_deref().or(default_root);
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

    if input.sabnzbd.is_set() {
        let s = &input.sabnzbd;
        let complete = s
            .complete
            .as_deref()
            .or(media)
            .ok_or_else(|| ConnectError::invalid_argument("Choose a completed NZB folder"))?;
        let mut value = json!({"url":s.url,"key":s.key,"complete":complete});
        if let Some(remote) = &s.remote {
            value["remote"] = json!(remote);
        }
        set(deploy, &mut data, "sabnzbd", value)?;
    }

    let mut seen = BTreeSet::new();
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
        set(deploy, &mut data, &format!("indexers.sources.{id}"), value)?;
    }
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
