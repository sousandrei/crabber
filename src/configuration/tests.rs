use super::*;

#[tokio::test]
async fn deployment_overrides_do_not_replace_saved_settings() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("settings.db");
    let yaml = dir.path().join("config.yaml");
    fs::write(&yaml, "server:\n  host: 127.0.0.2\n  port: 4000")?;

    crate::database::Database::open(&path).await?.close().await;
    rusqlite::Connection::open(&path)?.execute_batch(
        "INSERT INTO shared_settings VALUES ('server.host', 'localhost'), ('server.port', '3000')",
    )?;

    let db = crate::database::Database::open(&path).await?;
    for (file, port, expected) in [
        (Some(yaml.as_path()), Some("5000"), 5000),
        (Some(yaml.as_path()), None, 4000),
        (None, None, 3000),
    ] {
        let mut vars = config::Map::new();
        vars.insert("OTHER_SERVER_HOST".into(), "ignored".into());
        vars.insert(
            "CRABBER_DATABASE_PATH".to_owned(),
            path.display().to_string(),
        );
        if let Some(value) = port {
            vars.insert("CRABBER_SERVER_PORT".to_owned(), value.to_owned());
        }

        let deployment = Deployment::from_sources(file, Environment::default().source(Some(vars)))?;
        assert_eq!(deployment.path, path);
        assert_eq!(
            deployment.managed_by("server.port"),
            port.map(|_| "environment").or(file.map(|_| "YAML"))
        );
        let settings = deployment.resolve(db.shared_settings().await?)?;
        assert_eq!(
            settings.server.host,
            if file.is_some() {
                "127.0.0.2"
            } else {
                "localhost"
            }
        );
        assert_eq!(settings.server.port, expected);
    }

    db.close().await;
    Ok(())
}

#[test]
fn stored_settings_cannot_redirect_the_database() -> Result<()> {
    let environment = Environment::default().source(Some(config::Map::new()));
    let deployment = Deployment::from_sources(None, environment)?;
    let redirect = SharedSetting {
        name: "database.path".into(),
        value: "other.db".into(),
    };

    assert!(deployment.resolve(vec![redirect]).is_err());
    Ok(())
}

fn load(yaml: &str, vars: &[(&str, &str)]) -> Result<Settings> {
    let file = tempfile::NamedTempFile::new()?;
    fs::write(file.path(), yaml)?;

    let env = Environment::default().source(Some(
        vars.iter()
            .map(|&(key, value)| (key.to_owned(), value.to_owned()))
            .collect(),
    ));

    Deployment::from_sources(Some(file.path()), env)?.resolve(vec![])
}

#[test]
fn no_file_uses_defaults_but_an_explicit_file_is_required() -> Result<()> {
    let env = Environment::default().source(Some(config::Map::new()));
    let settings = Deployment::from_sources(None, env.clone())?.resolve(vec![])?;

    assert_eq!(
        settings.server.host,
        if cfg!(feature = "dev-auth") {
            "127.0.0.1"
        } else {
            "0.0.0.0"
        }
    );
    assert_eq!(settings.server.port, 2722);

    let dir = tempfile::tempdir()?;
    let missing = dir.path().join("missing.yml");
    assert!(Deployment::from_sources(Some(&missing), env).is_err());

    Ok(())
}

#[test]
fn validation_reports_the_field_without_echoing_its_value() {
    let Err(error) = load("{}", &[("CRABBER_LOGGING_FORMAT", "sensitive-value")]) else {
        panic!("invalid format was accepted");
    };

    let diagnostic = format!("{error:#}");

    assert!(diagnostic.contains("logging.format"));
    assert!(!diagnostic.contains("sensitive-value"));
}

#[test]
fn rejects_bad_configuration_even_with_an_override() {
    for yaml in [
        "server: [",
        "other: {}",
        "server: {prt: 1}",
        "server: {host: 'http://example.org'}",
        "server: {port: 0}",
        "server: {port: 65536}",
        "server: {port: true}",
        "server: {port: 1.5}",
        "server: {host: true}",
        "logging: {level: 1}",
        "logging: {level: verbose}",
        "logging: {format: xml}",
    ] {
        assert!(
            load(yaml, &[("CRABBER_SERVER_PORT", "8080")]).is_err(),
            "{yaml}"
        );
    }
}

#[test]
fn rejects_invalid_environment_settings() {
    for var in [
        ("CRABBER_SERVER_PORT", ""),
        ("CRABBER_SERVER_POT", "1"),
        ("CRABBER_LOGGING_LEVEL", "info,crabber=invalid"),
    ] {
        assert!(load("{}", &[var]).is_err(), "{var:?}");
    }
}

#[test]
fn qbittorrent_is_optional_and_accepts_one_credential_method() -> Result<()> {
    let metrics = crabber_http::Metrics::register(&mut crate::metrics::registry());
    assert!(load("{}", &[])?.qbittorrent.is_none());
    let yaml = "qbittorrent:\n  url: http://localhost:8080";
    let key = load(yaml, &[("CRABBER_QBITTORRENT_KEY", "fixture")])?;
    key.qbittorrent.unwrap().client(&metrics)?;
    let password = format!("{yaml}\n  username: admin\n  password: fixture");
    load(&password, &[])?
        .qbittorrent
        .unwrap()
        .client(&metrics)?;
    let mixed = load(&password, &[("CRABBER_QBITTORRENT_KEY", "fixture")])?;
    assert!(mixed.qbittorrent.unwrap().client(&metrics).is_err());
    Ok(())
}

#[test]
fn seeding_limits_merge_by_field_without_truncating_invalid_values() -> Result<()> {
    let yaml = "qbittorrent:\n  url: http://localhost:8080\n  key: fixture\n  seeding:";
    let file = tempfile::NamedTempFile::new()?;
    fs::write(
        file.path(),
        format!("{yaml}\n    ratio: 1.5\n    minutes: 90"),
    )?;
    let mut vars = config::Map::new();
    vars.insert("CRABBER_QBITTORRENT_SEEDING_MINUTES".into(), "0".into());
    let env = Environment::default().source(Some(vars));

    let settings =
        Deployment::from_sources(Some(file.path()), env)?.resolve(vec![SharedSetting {
            name: "qbittorrent.seeding.inactive".into(),
            value: "30".into(),
        }])?;
    assert_eq!(
        settings.qbittorrent.unwrap().seeding,
        qbittorrent::Seeding::new(Some(1.5), Some(0), Some(30))?
    );

    for bad in [
        "ratio: -1",
        "minutes: 1.5",
        "inactive: 2147483648",
        "ratio: true",
    ] {
        assert!(load(&format!("{yaml}\n    {bad}"), &[]).is_err(), "{bad}");
    }
    assert!(
        load(
            yaml.trim_end_matches("\n  seeding:"),
            &[("CRABBER_QBITTORRENT_SEEDING_RATIO", "NaN")]
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn tmdb_key_is_optional_and_invalid_values_stay_private() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("config.yaml");
    fs::write(&path, "tmdb:\n  key: fixture")?;
    let empty = || Environment::default().source(Some(config::Map::new()));
    assert!(
        Deployment::from_sources(None, empty())?
            .resolve(vec![])?
            .tmdb
            .key
            .is_none()
    );
    assert!(
        Deployment::from_sources(Some(&path), empty())?
            .resolve(vec![])?
            .tmdb
            .key
            .is_some()
    );

    let mut vars = config::Map::new();
    vars.insert("CRABBER_TMDB_KEY".into(), "bad secret".into());
    let result = Deployment::from_sources(Some(&path), Environment::default().source(Some(vars)));
    let Err(error) = result else {
        anyhow::bail!("invalid override accepted")
    };
    assert!(!format!("{error:#}").contains("bad secret"));
    Ok(())
}

#[tokio::test]
async fn setup_survives_restart_without_saving_deployment_values_or_plaintext_keys() -> Result<()> {
    use crate::{Database, rpc::setup::State};
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let db = Database::open(&path).await?;
    let key = db.key_path();
    let saved = serde_json::json!({
        "retention":"balanced",
        "indexers":{"media":"saved","sources":{"local":{"kind":"newznab","key":"secret-fixture","url":"https://test.invalid"}}}
    });
    db.save_installation(&key, &saved).await?;
    db.close().await;

    let db = Database::open(&path).await?;
    let metrics = crabber_http::Metrics::register(&mut crate::metrics::registry());
    let mut vars = config::Map::new();
    vars.insert("CRABBER_INDEXERS_MEDIA".into(), "deployment".into());
    let deployment = Deployment::from_sources(None, Environment::default().source(Some(vars)))?;
    assert!(deployment.locked("indexers.media"));
    let (state, settings) = State::load(&db, deployment, metrics).await?;
    assert!(state.complete());
    assert_eq!(settings.indexers.media.as_deref(), Some("deployment"));
    assert!(matches!(settings.retention, Retention::Balanced));
    assert_eq!(db.installation(&key).await?, Some(saved));
    assert!(db.installation(&dir.path().join("missing")).await.is_err());
    db.close().await;

    let conn = rusqlite::Connection::open(path)?;
    let blob: Vec<u8> =
        conn.query_row("SELECT settings FROM installation", [], |row| row.get(0))?;
    assert!(
        !blob
            .windows(b"secret-fixture".len())
            .any(|s| s == b"secret-fixture")
    );
    Ok(())
}
