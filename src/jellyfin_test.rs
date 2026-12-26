use crate::metrics;

#[tokio::test]
#[ignore = "requires a disposable Jellyfin instance and creates a restricted test user"]
async fn jellyfin_lifecycle() -> anyhow::Result<()> {
    let url = std::env::var("JELLYFIN_TEST_URL")?;
    let metrics = crabber_http::Metrics::register(&mut metrics::registry());
    let server = jellyfin::Server::new(&url, Some("https://media.example.test/sub"), &metrics)?;
    let id = server.identity().await?;
    assert!(matches!(
        server.login("different-server", "unused", "unused").await,
        Err(jellyfin::Error::Identity)
    ));

    let login = server
        .login(
            &id,
            &std::env::var("JELLYFIN_TEST_USER")?,
            &std::env::var("JELLYFIN_TEST_PASSWORD")?,
        )
        .await?;
    assert!(login.administrator);
    let name = format!("crabber-test-{}", uuid::Uuid::now_v7());
    let password = format!("fixture-{}", uuid::Uuid::now_v7());
    let user = login.create_account(&name, &password).await?;
    login.client.logout().await?;

    let client = server.service_login(&id, &user, &name, &password).await?;
    assert!(matches!(
        client.libraries().await,
        Err(jellyfin::Error::Credentials)
    ));
    let mut events = client.events().await?;
    let path = "/media/test/Fixture.mp4";
    client.updated(path, jellyfin::Update::Created).await?;

    if std::env::var_os("JELLYFIN_TEST_EVENTS").is_some() {
        eprintln!("Waiting for a library change");
        let change = tokio::time::timeout(std::time::Duration::from_secs(90), events.next_change())
            .await??;
        assert!(
            !change.items_added.is_empty()
                || !change.items_updated.is_empty()
                || !change.items_removed.is_empty()
        );
    }
    let hits = client.candidates("Movie", "Fixture").await?;
    let item = hits
        .iter()
        .find(|i| i.path.as_deref() == Some(path))
        .expect("fixture movie");
    let matched = client.by_ids(std::slice::from_ref(&item.id)).await?;
    assert_eq!(matched[0].id, item.id);
    let link = client.watch(&item.id);
    assert!(link.starts_with("https://media.example.test/sub/web/index.html#/details?id="));
    assert!(!link.contains(&password));
    client.logout().await?;
    Ok(())
}
