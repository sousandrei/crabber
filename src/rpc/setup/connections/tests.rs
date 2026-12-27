use super::{Deployment, api, details};
use crate::rpc::setup::settings::merge;
use serde_json::json;

#[test]
fn connection_edits_preserve_unrelated_credentials_and_respect_overrides() -> anyhow::Result<()> {
    let env = config::Environment::default().source(Some(config::Map::from([(
        "CRABBER_INDEXERS_MEDIA".into(),
        "/media".into(),
    )])));
    let deploy = Deployment::from_sources(None, env)?;
    let saved = json!({
        "sabnzbd":{"url":"http://localhost:8080","key":"clientSecret","complete":"/downloads","remote":"/remote"},
        "indexers":{"sources":{"geek":{"kind":"nzbgeek","key":"indexerSecret"}}}
    });
    let change = api::SetupSettings {
        tmdb_key: Some("movieSecret".into()),
        ..Default::default()
    };
    let proposed = merge(&deploy, saved.clone(), &change, None)?;
    let settings = deploy.effective(vec![], &proposed)?;
    let response = details(&deploy, &settings, &proposed);
    assert_eq!(response.usenet_remote.as_deref(), Some("/remote"));
    assert_eq!(response.managed_by["indexers.media"], "environment");
    assert!(response.tmdb_configured);
    assert!(!format!("{response:?}").contains("Secret"));

    let locked = api::SetupSettings {
        media: Some("/other".into()),
        ..Default::default()
    };
    assert!(merge(&deploy, proposed.clone(), &locked, None).is_err());
    let remove = api::SetupSettings {
        tmdb_key: Some(String::new()),
        ..Default::default()
    };
    assert_eq!(merge(&deploy, proposed, &remove, None)?, saved);
    let disconnect = api::SetupSettings {
        remove_sabnzbd: true,
        remove_sources: vec!["geek".into()],
        ..Default::default()
    };
    let proposed = merge(&deploy, saved, &disconnect, None)?;
    let settings = deploy.effective(vec![], &proposed)?;
    assert!(settings.sabnzbd.is_none());
    assert!(settings.indexers.sources.is_empty());
    assert_eq!(settings.indexers.media.as_deref(), Some("/media"));
    Ok(())
}
