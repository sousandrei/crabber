use super::api;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct History {
    failed: Vec<String>,
    #[serde(default)]
    replacement_reasons: BTreeMap<usize, String>,
}

pub(super) fn replacements(id: &str, json: &str) -> serde_json::Result<api::ReplacementHistory> {
    let history: History = serde_json::from_str(json)?;
    let releases = history
        .failed
        .iter()
        .enumerate()
        .map(|(index, fingerprint)| {
            // Fingerprints include a title that may itself contain colons.
            let (protocol, label) = fingerprint.split_once(':').unwrap_or_default();
            let (title, size) = label.rsplit_once(':').unwrap_or_default();
            api::ReplacedRelease {
                client: match protocol {
                    "Usenet" => "SABnzbd",
                    "Torrent" => "qBittorrent",
                    _ => "Unknown client",
                }
                .into(),
                title: title.into(),
                size_bytes: size.parse().ok().filter(|n| *n > 0),
                reason: history.replacement_reasons.get(&index).cloned(),
                ..Default::default()
            }
        })
        .collect();
    Ok(api::ReplacementHistory {
        acquisition_id: id.into(),
        releases,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_attempts_keep_their_positions_and_do_not_inherit_new_reasons() {
        let data = r#"{"failed":["Usenet:series: episode:123","Torrent:pack:0"],"replacement_reasons":{"1":"Torrent stalled"}}"#;
        let result = replacements("a", data).unwrap();
        assert_eq!(result.releases[0].title, "series: episode");
        assert_eq!(result.releases[0].size_bytes, Some(123));
        assert!(result.releases[0].reason.is_none());
        assert_eq!(
            result.releases[1].reason.as_deref(),
            Some("Torrent stalled")
        );
        assert!(result.releases[1].size_bytes.is_none());
    }
}
