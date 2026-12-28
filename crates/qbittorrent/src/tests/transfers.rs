use super::*;

const HASH: &str = "0123456789abcdef0123456789abcdef01234567";

#[tokio::test]
async fn tag_changes_target_one_hash_and_one_exact_tag() {
    let app=Router::new()
        .route("/proxy/api/v2/torrents/info", get(|uri:axum::http::Uri|async move{
            assert_eq!(uri.query(),Some("tag=crabber"));
            format!(r#"[{{"hash":"{HASH}","tags":"other, crabber","state":"stoppedDL","save_path":"/data/shows","download_path":"/data/incomplete","auto_tmm":false}}]"#)
        }))
        .route("/proxy/api/v2/torrents/removeTags",post(|body:String|async move{
            assert_eq!(body,format!("hashes={HASH}&tags=crabber"));
            StatusCode::NO_CONTENT
        }));
    let client = serve(app, Credentials::ApiKey("fixture".into())).await;
    assert_eq!(client.tagged("crabber").await.unwrap(), [HASH]);
    client.set_tag(HASH, "crabber", false).await.unwrap();
    assert!(client.set_tag("all", "crabber", false).await.is_err());
    assert!(client.set_tag(HASH, "other,crabber", false).await.is_err());
}

fn destination() -> Destination<'static> {
    Destination {
        incomplete: "/data/incomplete",
        completed: "/data/shows",
    }
}

fn upload() -> Router {
    Router::new().route(
        "/proxy/api/v2/torrents/parseMetadata",
        post(async || {
            format!(
                r#"[{{"hash":"{HASH}","info":{{"length":100,"files":[
            {{"path":"episode.mkv","length":90}},{{"path":"sample.mkv","length":10}}
        ]}}}}]"#
            )
        }),
    )
}

#[tokio::test]
async fn pending_magnet_never_creates_a_selection() {
    let app = Router::new().route(
        "/proxy/api/v2/torrents/fetchMetadata",
        post(|body: String| async move {
            assert!(body.starts_with("source=magnet%3A%3Fxt%3D"));
            (StatusCode::ACCEPTED, format!(r#"{{"hash":"{HASH}"}}"#))
        }),
    );
    let client = serve(app, Credentials::ApiKey("fixture".into())).await;
    let response = client
        .inspect_magnet(&format!("magnet:?xt=urn:btih:{HASH}"))
        .await
        .unwrap();
    assert!(matches!(response,Inspection::Pending { hash } if hash==HASH));
    assert!(matches!(
        client.inspect_magnet("file:///input").await,
        Err(Error::InvalidSource)
    ));
}

#[tokio::test]
async fn uncertain_add_never_returns_a_start_handle_or_replays_the_request() {
    let calls = Arc::new(AtomicUsize::default());
    let counter = calls.clone();
    let app=upload()
        .route("/proxy/api/v2/torrents/info",get(async || "[]"))
        .route("/proxy/api/v2/torrents/add",post(move ||async move{
            counter.fetch_add(1,Ordering::Relaxed);
            (StatusCode::ACCEPTED,r#"{"success_count":0,"pending_count":1,"failure_count":0,"added_torrent_ids":[]}"#)
        }));
    let client = serve(app, Credentials::ApiKey("fixture".into())).await;
    let selection = client
        .inspect_file(vec![1])
        .await
        .unwrap()
        .select(&[0])
        .unwrap();
    assert!(matches!(
        client.submit_stopped(selection, destination()).await,
        Err(Error::Unconfirmed)
    ));
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn invalid_indices_never_default_to_all_files() {
    let client = serve(upload(), Credentials::ApiKey("fixture".into())).await;
    for indices in [&[][..], &[0, 0], &[2]] {
        let metadata = client.inspect_file(vec![1]).await.unwrap();
        assert!(matches!(
            metadata.select(indices),
            Err(Error::InvalidSelection)
        ));
    }
}

#[tokio::test]
async fn sparse_limit_overrides_do_not_leak_into_other_submissions() {
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    let app = upload()
        .route("/proxy/api/v2/torrents/info", get(async || "[]"))
        .route("/proxy/api/v2/torrents/add", post(move |body: String| async move {
            tx.try_send(body).unwrap();
            format!(r#"{{"added_torrent_ids":["{HASH}"],"success_count":1,"pending_count":0,"failure_count":0}}"#)
        }));
    let base = serve(app, Credentials::ApiKey("fixture".into())).await;
    let defaults = base
        .clone()
        .with_seeding(Seeding::new(Some(1.5), Some(120), None).unwrap());
    let source = defaults
        .clone()
        .with_seeding(Seeding::new(Some(0.0), None, Some(30)).unwrap());

    for (client, expected) in [
        (
            source,
            vec![
                "ratioLimit=0",
                "seedingTimeLimit=120",
                "inactiveSeedingTimeLimit=30",
            ],
        ),
        (defaults, vec!["ratioLimit=1.5", "seedingTimeLimit=120"]),
        (base, vec![]),
    ] {
        let selection = client
            .inspect_file(vec![1])
            .await
            .unwrap()
            .select(&[0])
            .unwrap();
        client
            .submit_stopped(selection, destination())
            .await
            .unwrap();
        let body = rx.try_recv().unwrap();
        let limits = body
            .split('&')
            .filter(|field| field.contains("Limit"))
            .collect::<Vec<_>>();
        assert_eq!(limits, expected);
    }
}

fn routes(starts: Arc<AtomicUsize>, sample_priority: u8) -> Router {
    let calls = Arc::new(AtomicUsize::default());
    upload()
        .route("/proxy/api/v2/torrents/info",get(move |uri:axum::http::Uri|async move{
            assert_eq!(uri.query().unwrap(),format!("hashes={HASH}"));
            let state=match calls.fetch_add(1,Ordering::Relaxed){
                0=>return "[]".to_string(),
                1=>"checkingResumeData",
                _=>"stoppedDL",
            };
            format!(r#"[{{"hash":"{HASH}","state":"{state}","save_path":"/data/shows","download_path":"/data/incomplete","auto_tmm":false}}]"#)
        }))
        .route("/proxy/api/v2/torrents/add",post(|body:String|async move{
            for field in ["stopped=true","autoTMM=false","filePriorities=1%2C0","downloadPath=%2Fdata%2Fincomplete","savepath=%2Fdata%2Fshows"]{
                assert!(body.split('&').any(|value|value==field));
            }
            assert!(body.contains(&format!("urls={HASH}")));
            format!(r#"{{"added_torrent_ids":["{HASH}"],"success_count":1,"pending_count":0,"failure_count":0}}"#)
        }))
        .route("/proxy/api/v2/torrents/files",get(move ||async move{
            format!(r#"[{{"index":0,"name":"episode.mkv","priority":1,"size":90}},
                {{"index":1,"name":"sample.mkv","priority":{sample_priority},"size":10}}]"#)
        }))
        .route("/proxy/api/v2/torrents/start",post(move |body:String|async move{
            assert_eq!(body,format!("hashes={HASH}"));
            starts.fetch_add(1,Ordering::Relaxed);
            StatusCode::NO_CONTENT
        }))
}

#[tokio::test]
async fn starts_only_after_checking_and_only_with_the_confirmed_selection() {
    for priority in [0, 1] {
        let starts = Arc::new(AtomicUsize::default());
        let client = serve(
            routes(starts.clone(), priority),
            Credentials::ApiKey("fixture".into()),
        )
        .await;
        let metadata = client.inspect_file(vec![1]).await.unwrap();
        assert_eq!(metadata.total_bytes(), 100);
        let selection = metadata.select(&[0]).unwrap();
        assert_eq!(selection.selected_bytes(), 90);

        let job = client
            .submit_stopped(selection, destination())
            .await
            .unwrap();
        let Start::Checking(job) = job.start().await.unwrap() else {
            panic!("started during resume check")
        };
        assert_eq!(starts.load(Ordering::Relaxed), 0);
        let result = job.start().await;
        if priority == 0 {
            assert!(matches!(result, Ok(Start::Started)));
            assert_eq!(starts.load(Ordering::Relaxed), 1);
        } else {
            assert!(matches!(result, Err(Error::Changed)));
            assert_eq!(starts.load(Ordering::Relaxed), 0);
        }

        let duplicate = client
            .inspect_file(vec![1])
            .await
            .unwrap()
            .select(&[1])
            .unwrap();
        assert!(matches!(
            client.submit_stopped(duplicate, destination()).await,
            Err(Error::AlreadyPresent)
        ));
    }
}

#[tokio::test]
async fn a_delayed_recovery_cannot_target_changed_or_inactive_transfers() {
    let calls = Arc::new(AtomicUsize::default());
    let counter = calls.clone();
    let app = Router::new()
        .route(
            "/proxy/api/v2/torrents/info",
            get(async || {
                serde_json::json!([{"hash":HASH,"state":"stalledDL","amount_left":40,
                "save_path":"/data/shows","download_path":"/data/incomplete","auto_tmm":false}])
                .to_string()
            }),
        )
        .route(
            "/proxy/api/v2/torrents/reannounce",
            post(move |body: String| async move {
                assert_eq!(body, format!("hashes={HASH}"));
                counter.fetch_add(1, Ordering::Relaxed);
                StatusCode::NO_CONTENT
            }),
        );
    let client = serve(app, Credentials::ApiKey("fixture".into())).await;
    let moved = Destination {
        incomplete: "/other",
        ..destination()
    };
    assert!(
        client
            .reannounce_if_unchanged("all", destination(), 40)
            .await
            .is_err()
    );
    assert!(
        !client
            .reannounce_if_unchanged(HASH, moved, 40)
            .await
            .unwrap()
    );
    assert!(
        !client
            .reannounce_if_unchanged(HASH, destination(), 50)
            .await
            .unwrap()
    );
    assert!(
        client
            .reannounce_if_unchanged(HASH, destination(), 40)
            .await
            .unwrap()
    );
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn removal_checks_the_manifest_and_verifies_absence_before_retrying() {
    let count = Arc::new(AtomicUsize::default());
    let calls = count.clone();
    let deletes = count.clone();
    let app = Router::new()
        .route(
            "/proxy/api/v2/torrents/info",
            get(move || async move {
                if calls.load(Ordering::Relaxed) == 0 {
                    serde_json::json!([{"hash":HASH,"state":"stalledUP","save_path":"/data/shows",
                    "download_path":"/data/incomplete","auto_tmm":false}])
                    .to_string()
                } else {
                    "[]".into()
                }
            }),
        )
        .route(
            "/proxy/api/v2/torrents/files",
            get(async || r#"[{"name":"new.mkv","size":9,"index":0,"priority":1}]"#),
        )
        .route(
            "/proxy/api/v2/torrents/delete",
            post(move |body: String| async move {
                assert_eq!(body, format!("hashes={HASH}&deleteFiles=true"));
                deletes.fetch_add(1, Ordering::Relaxed);
                "<html>proxy error</html>"
            }),
        );
    let client = serve(app, Credentials::ApiKey("fixture".into())).await;
    let old = Metadata::restore(
        HASH.into(),
        vec![File {
            path: "old.mkv".into(),
            length: 9,
        }],
    )
    .unwrap();
    assert!(matches!(
        client.remove(&old, destination()).await,
        Err(Error::Changed)
    ));
    let current = client.manifest(HASH).await.unwrap();
    assert!(client.remove(&current, destination()).await.is_err());
    client.remove(&current, destination()).await.unwrap();
    assert_eq!(count.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn metadata_recheck_accepts_only_the_original_magnet() {
    for same in [true, false] {
        let pending = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let app = Router::new().route(
            "/proxy/api/v2/torrents/fetchMetadata",
            post(move |body: String| {
                let first = pending.swap(false, std::sync::atomic::Ordering::Relaxed);
                async move {
                    assert!(body.contains(HASH));
                    if first {
                        return (StatusCode::ACCEPTED, format!(r#"{{"hash":"{HASH}"}}"#));
                    }
                    let hash = if same { HASH } else { "f123456789abcdef0123456789abcdef01234567" };
                    (StatusCode::OK, format!(r#"{{"hash":"{hash}","info":{{"length":90,"files":[{{"path":"episode.mkv","length":90}}]}}}}"#))
                }
            }),
        );
        let client = serve(app, Credentials::ApiKey("fixture".into())).await;
        let inspected = client
            .await_magnet(&format!("magnet:?xt=urn:btih:{HASH}"))
            .await;
        if same {
            assert!(matches!(inspected, Ok(Inspection::Ready(meta)) if meta.hash()==HASH));
        } else {
            assert!(matches!(inspected, Err(Error::InvalidResponse)));
        }
    }
}
