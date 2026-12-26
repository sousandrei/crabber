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
            get(|headers: HeaderMap| async move {
                match headers[header::COOKIE].to_str().unwrap() {
                    "QBT_SID_8080=0" => (StatusCode::UNAUTHORIZED, ""),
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
    let app = Router::new().route(
        "/proxy/api/v2/auth/login",
        post(async || StatusCode::FORBIDDEN),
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
}
