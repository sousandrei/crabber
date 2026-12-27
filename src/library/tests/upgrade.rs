use super::*;

#[tokio::test]
async fn administrator_upgrade_verifies_the_legacy_account_and_persists_once() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let id = "d91ea3078164489f9ee88c8df74ca004";
    let encrypted = crate::secret::seal(
        &db.credential_file(),
        "jellyfin-account:test",
        &json!({"id":id,"name":"crabber-old","password":"old-secret"}),
    )?;
    db.pin_jellyfin("test", &encrypted, None).await?;

    let changes = Arc::new(AtomicUsize::new(0));
    let elevated = changes.clone();
    let policy = move || {
        json!({"IsAdministrator":elevated.load(Ordering::SeqCst)>0,
        "IsHidden":true,"IsDisabled":false,"EnableAllFolders":false,"EnabledFolders":["movies"],"EnableContentDeletion":false})
    };
    let current = policy.clone();
    let posts = changes.clone();
    let routes = Router::new()
        .route("/System/Info/Public", get(|| async { r#"{"Id":"test"}"# }))
        .route(
            "/Users/AuthenticateByName",
            post(move |body: String| {
                let policy = policy.clone();
                async move {
                    let body: serde_json::Value = serde_json::from_str(&body).unwrap();
                    let user = if body["Username"] == "admin" {
                        json!({"Id":"human","Policy":{"IsAdministrator":true}})
                    } else {
                        assert_eq!(body["Pw"], "old-secret");
                        json!({"Id":id,"Policy":policy()})
                    };
                    json!({"User":user,"ServerId":"test","AccessToken":"local"}).to_string()
                }
            }),
        )
        .route(
            "/Users/Me",
            get(move || {
                let policy = current();
                async move { json!({"Id":id,"Policy":policy}).to_string() }
            }),
        )
        .route("/Sessions/Logout", post(|| async {}))
        .route(
            &format!("/Users/{id}/Policy"),
            post(move |body: String| {
                let posts = posts.clone();
                async move {
                    let p: serde_json::Value = serde_json::from_str(&body).unwrap();
                    assert_eq!(p["IsAdministrator"], true);
                    assert_eq!(p["IsHidden"], true);
                    assert_eq!(p["EnableContentDeletion"], false);
                    posts.fetch_add(1, Ordering::SeqCst);
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}", listener.local_addr()?);
    tokio::spawn(axum::serve(listener, routes).into_future());
    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(db.clone(), SchedulerMetrics::register(&mut registry));
    let settings = serde_json::from_value(json!({"url":url}))?;
    Library::register(
        &db,
        Some(settings),
        None,
        &crabber_http::Metrics::register(&mut registry),
        &mut scheduler,
    )
    .await?;
    let library = db.library.get().unwrap();
    assert!(library.verify_account(&db).await.is_err());
    db.sign_in("admin", "login").await?;
    let user = db.sign_in("admin", "login").await?;
    #[cfg(not(feature = "dev-auth"))]
    {
        let (resumed, renewed) = db.restore(&user.session).await?.unwrap();
        assert!(!renewed);
        assert!(resumed.administrator);
        assert_eq!(resumed.username, "admin");
        assert_eq!(resumed.login.unwrap().user_id, "human");
    }
    db.sign_out(&user).await?;
    assert!(db.restore(&user.session).await?.is_none());
    library.verify_account(&db).await?;
    assert_eq!(changes.load(Ordering::SeqCst), 1);
    let saved = db
        .jellyfin_connection()
        .await?
        .unwrap()
        .encrypted_account
        .unwrap();
    let account: crate::library::account::Account =
        crate::secret::open(&db.credential_file(), "jellyfin-account:test", saved)?;
    assert!(account.administrator);
    assert_eq!(account.id, id);
    Ok(())
}
