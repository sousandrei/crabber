mod transfers;

#[tokio::test]
async fn incremental_sync_retains_unchanged_fields_until_removed_or_reset() {
    let app = Router::new().route(
        "/proxy/api/v2/sync/maindata",
        get(async |uri: axum::http::Uri| match uri.query().unwrap() {
            "rid=0" => {
                r#"{"rid":7,"full_update":true,"torrents":{"a":{
                "state":"downloading","availability":0.8,"num_seeds":0,"num_leechs":5,"size":100,"amount_left":80,"progress":0.2,
                "save_path":"/done","download_path":"/tmp","auto_tmm":false,
                "tags":"crabber","eta":20,"dlspeed":4}}}"#
            }
            "rid=7" => r#"{"rid":8,"torrents":{"a":{"progress":0.5,"num_leechs":3,"amount_left":50}}}"#,
            "rid=8" => r#"{"rid":9,"torrents_removed":["a"]}"#,
            "rid=9" => r#"{"rid":10,"full_update":true}"#,
            _ => unreachable!(),
        }),
    );
    let client = serve(app, Credentials::ApiKey("fixture".into())).await;
    let first = client.sync(0).await.unwrap();
    let before = first.resolve("a", None).unwrap().unwrap();
    let delta = client.sync(first.rid).await.unwrap();
    assert!(delta.resolve("a", None).is_err());
    let after = delta.resolve("a", Some(&before)).unwrap().unwrap();
    assert_eq!(after.torrent, before.torrent);
    assert_eq!(after.amount_left, 50);
    assert_eq!(
        (after.availability, after.seeds, after.peers),
        (Some(0.8), Some(0), Some(3))
    );

    for rid in [8, 9] {
        assert_eq!(
            client
                .sync(rid)
                .await
                .unwrap()
                .resolve("a", Some(&after))
                .unwrap(),
            None
        );
    }
}

use super::*;
use axum::{
    Router,
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use prometheus_client::registry::Registry;
use std::sync::atomic::{AtomicUsize, Ordering};

async fn serve(routes: Router, credentials: Credentials) -> Client {
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/proxy", socket.local_addr().unwrap());
    tokio::spawn(axum::serve(socket, routes).into_future());
    Client::new(
        &base,
        credentials,
        &Metrics::register(&mut Registry::default()),
    )
    .unwrap()
}

fn setup_routes(action: i32, ratio: bool, inactive: bool) -> Router {
    let preferences = serde_json::json!({
        "max_ratio_act": action,
        "max_ratio_enabled": ratio,
        "max_seeding_time_enabled": false,
        "max_inactive_seeding_time_enabled": inactive,
    });
    Router::new()
        .route("/proxy/api/v2/app/version", get(async || "v5.3.1"))
        .route("/proxy/api/v2/app/webapiVersion", get(async || "2.16.2"))
        .route(
            "/proxy/api/v2/app/preferences",
            get(async move || preferences.to_string()),
        )
}

#[tokio::test]
async fn effective_limits_warn_only_when_the_client_can_delete_wanted_files() {
    // Removing only the torrent (1) leaves the library intact. Action 3 removes files too.
    for (action, ratio, inactive, warn) in [
        (1, true, false, false),
        (3, false, false, false),
        (3, false, true, true),
        (3, true, false, true),
    ] {
        let client = serve(
            setup_routes(action, ratio, inactive),
            Credentials::ApiKey("fixture".into()),
        )
        .await;
        assert_eq!(
            client.capabilities().await.unwrap().removes_files_at_limit,
            warn
        );
        let explicit = client.with_seeding(Seeding::new(None, Some(0), None).unwrap());
        assert_eq!(
            explicit.removes_files_at_limit().await.unwrap(),
            action == 3
        );
    }
}

#[tokio::test]
async fn validation_checks_the_remote_root_and_encodes_it_as_one_parameter() {
    let app = setup_routes(1, false, false).route(
        "/proxy/api/v2/app/getDirectoryContent",
        get(|uri: axum::http::Uri| async move {
            match uri.query().unwrap() {
                "dirPath=%2FMedia+%26+TV%23&mode=dirs" => (StatusCode::OK, "[]"),
                "dirPath=%2Fmissing&mode=dirs" => (StatusCode::NOT_FOUND, ""),
                "dirPath=relative&mode=dirs" => (StatusCode::BAD_REQUEST, ""),
                "dirPath=%2Fproxy&mode=dirs" => (StatusCode::OK, "<html>login</html>"),
                _ => panic!("unexpected directory query"),
            }
        }),
    );
    let client = serve(app, Credentials::ApiKey("fixture".into())).await;
    client.validate("/Media & TV#").await.unwrap();
    assert!(matches!(
        client.validate("/missing").await,
        Err(Error::MissingDestination)
    ));
    assert!(matches!(
        client.validate("/proxy").await,
        Err(Error::InvalidResponse)
    ));
    for path in [
        "",
        "relative",
        "/data/../elsewhere",
        r"C:\data\..\elsewhere",
    ] {
        assert!(matches!(
            client.validate(path).await,
            Err(Error::InvalidDestination)
        ));
    }
}

#[tokio::test]
async fn bearer_authentication_checks_versions_and_never_uses_login() {
    let app = Router::new().route(
        "/proxy/api/v2/app/version",
        get(|headers: HeaderMap| async move {
            assert!(!headers.contains_key(header::COOKIE));
            match headers[header::AUTHORIZATION].to_str().unwrap() {
                "Bearer current" => (StatusCode::OK, "v5.2.0"),
                "Bearer old" => (StatusCode::OK, "v5.1.4"),
                "Bearer proxy" => (StatusCode::OK, "<html>login</html>"),
                _ => (StatusCode::UNAUTHORIZED, ""),
            }
        }),
    );
    let check = |key: &str| serve(app.clone(), Credentials::ApiKey(key.into()));
    assert_eq!(
        check("current").await.check().await.unwrap(),
        Version::new(5, 2, 0)
    );
    assert!(matches!(
        check("old").await.check().await,
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        check("proxy").await.check().await,
        Err(Error::InvalidResponse)
    ));
    assert!(matches!(
        check("invalid").await.check().await,
        Err(Error::Unauthorized)
    ));
}

#[tokio::test]
async fn concurrent_checks_share_login_and_renew_an_expired_session_once() {
    for status in [StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN] {
        check_renewal(status).await;
    }
}

async fn check_renewal(status: StatusCode) {
    let calls = Arc::new(AtomicUsize::default());
    let counter = calls.clone();
    let app = Router::new()
        .route(
            "/proxy/api/v2/auth/login",
            post(move |body: String| async move {
                assert_eq!(body, "username=test&password=a%26b");
                let n = counter.fetch_add(1, Ordering::Relaxed);
                (
                    StatusCode::NO_CONTENT,
                    [(
                        header::SET_COOKIE,
                        format!("QBT_SID_8080={n}; HttpOnly; Path=/"),
                    )],
                )
            }),
        )
        .route(
            "/proxy/api/v2/app/version",
            get(move |headers: HeaderMap| async move {
                match headers[header::COOKIE].to_str().unwrap() {
                    "QBT_SID_8080=0" => (status, ""),
                    "QBT_SID_8080=1" => (StatusCode::OK, "v5.3.1"),
                    _ => panic!("unexpected cookie"),
                }
            }),
        );
    let client = serve(
        app,
        Credentials::Password {
            username: "test".into(),
            password: "a&b".into(),
        },
    )
    .await;
    let other = client.clone();
    let (a, b) = tokio::join!(client.check(), other.check());
    assert_eq!(a.unwrap(), b.unwrap());
    assert_eq!(calls.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn a_ban_is_not_retried() {
    let calls = Arc::new(AtomicUsize::default());
    let counter = calls.clone();
    let app = Router::new().route(
        "/proxy/api/v2/auth/login",
        post(move || async move {
            counter.fetch_add(1, Ordering::Relaxed);
            StatusCode::FORBIDDEN
        }),
    );
    let client = serve(
        app,
        Credentials::Password {
            username: "test".into(),
            password: "test".into(),
        },
    )
    .await;
    assert!(matches!(client.check().await, Err(Error::Forbidden)));
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn forbidden_api_key_is_not_retried() {
    let calls = Arc::new(AtomicUsize::default());
    let counter = calls.clone();
    let app = Router::new().route(
        "/proxy/api/v2/app/version",
        get(move || async move {
            counter.fetch_add(1, Ordering::Relaxed);
            StatusCode::FORBIDDEN
        }),
    );
    let client = serve(app, Credentials::ApiKey("invalid".into())).await;
    assert!(matches!(client.check().await, Err(Error::Forbidden)));
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}
