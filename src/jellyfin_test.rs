use crate::metrics;

#[tokio::test]
#[ignore = "requires a disposable Jellyfin instance and creates a test API key"]
async fn jellyfin_lifecycle() -> anyhow::Result<()> {
    let url = std::env::var("JELLYFIN_TEST_URL")?;
    let metrics = crabber_http::Metrics::register(&mut metrics::registry());
    let server = jellyfin::Server::new(&url, Some("https://media.example.test/sub"), &metrics)?;
    let id = server.identity().await?;
    assert!(matches!(
        server.connect("different-server", "unused").await,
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
    let key = login.provision().await?;
    let (client, libraries) = server.connect(&id, &key).await?;
    assert!(libraries.iter().any(|lib| lib.name == "Movies"));
    let mut events = login.client.events().await?;
    let mut background = client.events().await?;
    let path = "/media/test/Fixture.mp4";
    client.updated(path, jellyfin::Update::Created).await?;

    if std::env::var_os("JELLYFIN_TEST_EVENTS").is_some() {
        let wait = std::time::Duration::from_secs(60);
        let (a, b) = tokio::join!(
            tokio::time::timeout(wait, events.next_change()),
            tokio::time::timeout(wait, background.next_change())
        );
        eprintln!(
            "LibraryChanged user={} api={}",
            matches!(a, Ok(Ok(_))),
            matches!(b, Ok(Ok(_)))
        );
        a??;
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
    assert!(!link.contains(&key));
    login.client.logout().await?;
    Ok(())
}
