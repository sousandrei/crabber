use std::sync::atomic::{AtomicUsize, Ordering};

use axum::{
    Router,
    http::StatusCode,
    routing::{get, post},
};
use prometheus_client::{encoding::text::encode, registry::Registry};
use tokio::{
    net::TcpListener,
    time::{advance, timeout},
};

use super::*;

fn limits() -> Limits {
    Limits::metadata(NonZeroU16::new(3).unwrap(), Duration::ZERO)
}

async fn serve(routes: Router) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1/", listener.local_addr().unwrap());
    tokio::spawn(axum::serve(listener, routes).into_future());
    base
}

#[tokio::test]
async fn sources_are_isolated_and_never_replay_posts() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let base = serve(
        Router::new()
            .route(
                "/v1/query",
                post(move || async move {
                    counter.fetch_add(1, Ordering::Relaxed);
                    (StatusCode::TOO_MANY_REQUESTS, [("retry-after", "60")])
                }),
            )
            .route("/v1/search", get(async || "42")),
    )
    .await;
    let mut registry = Registry::with_prefix("crabber");
    let metrics = Metrics::register(&mut registry);
    let first = Client::new("one", &base, limits(), &metrics).unwrap();
    let second = Client::new("two", &base, limits(), &metrics).unwrap();

    let result = first.post_json::<u32>("query", &"private").await;
    assert!(
        matches!(result,Err(Error::Status{ status: StatusCode::TOO_MANY_REQUESTS, retry_after: Some(delay) }) if delay == Duration::from_secs(60))
    );
    assert_eq!(calls.load(Ordering::Relaxed), 1);

    let clone = first.clone();
    assert!(
        timeout(
            Duration::from_millis(30),
            clone.get_json::<u32>("search", &())
        )
        .await
        .is_err()
    );
    let value: u32 = second
        .get_json("search", &[("q", "private")])
        .await
        .unwrap();
    assert_eq!(value, 42);

    let mut output = String::new();
    encode(&mut output, &registry).unwrap();
    assert!(output.contains(r#"crabber_outbound_failures_total{source="one"} 1"#));
    assert!(output.contains(r#"crabber_outbound_requests_total{source="two"} 1"#));
    assert!(!output.contains("private"));
}

#[tokio::test]
async fn invalid_destinations_and_permanent_failures_do_not_retry() {
    let base = serve(
        Router::new()
            .route("/v1/denied", get(async || StatusCode::FORBIDDEN))
            .route("/v1/bad", get(async || "invalid JSON")),
    )
    .await;
    let metrics = Metrics::register(&mut Registry::default());
    let client = Client::new("test", &base, limits(), &metrics).unwrap();

    for path in ["../other", "https://example.com/v1/", "//example.com/v1/"] {
        assert!(matches!(
            client.get_json::<u32>(path, &()).await,
            Err(Error::InvalidUrl)
        ));
    }

    let denied = client.get_json::<u32>("denied", &()).await.unwrap_err();
    assert!(matches!(
        denied,
        Error::Status {
            status: StatusCode::FORBIDDEN,
            ..
        }
    ));
    assert!(!denied.is_transient());

    let error = client
        .get_json::<u32>("bad", &[("token", "redacted-value")])
        .await
        .unwrap_err();
    assert!(!error.is_transient());
    assert!(!format!("{error:?}").contains("redacted-value"));
}

#[tokio::test(start_paused = true)]
async fn pacing_and_concurrency_are_shared_and_cancellation_safe() {
    let gate = Gate::new(Limits {
        concurrency: NonZeroU16::new(1).unwrap(),
        spacing: Duration::from_secs(2),
        ..limits()
    });
    let first = gate.enter().await;
    assert!(timeout(Duration::from_secs(1), gate.enter()).await.is_err());
    drop(first);

    let started = Instant::now();
    let _next = gate.enter().await;
    assert_eq!(started.elapsed(), Duration::from_secs(1));
}

#[tokio::test(start_paused = true)]
async fn one_recovery_probe_serves_all_waiters() {
    let gate = Gate::new(limits());
    let first = gate.enter().await;
    let old = gate.enter().await;
    let error = Error::Status {
        status: StatusCode::TOO_MANY_REQUESTS,
        retry_after: Some(Duration::from_secs(20)),
    };
    first.finish(Some(&error));
    old.finish(None);
    assert!(!gate.can_retry_before(Instant::now() + Duration::from_secs(19)));

    advance(Duration::from_secs(20)).await;
    let probe = gate.enter().await;
    assert!(timeout(Duration::from_secs(1), gate.enter()).await.is_err());
    drop(probe);

    let next = gate.enter().await;
    next.finish(None);
    let _one = gate.enter().await;
    let _two = timeout(Duration::from_secs(1), gate.enter()).await.unwrap();
}

#[tokio::test]
async fn transient_get_retries_once_and_restores_availability() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let base = serve(Router::new().route(
        "/v1/search",
        get(move || async move {
            if counter.fetch_add(1, Ordering::Relaxed) == 0 {
                (StatusCode::SERVICE_UNAVAILABLE, "busy")
            } else {
                (StatusCode::OK, "42")
            }
        }),
    ))
    .await;
    let metrics = Metrics::register(&mut Registry::default());
    let client = Client::new("test", &base, limits(), &metrics).unwrap();

    // Let real socket I/O complete, then advance only the backoff timer.
    let request = client.get_json::<u32>("search", &());
    let skip_backoff = async {
        while client
            .0
            .gate
            .can_retry_before(Instant::now() + Duration::from_secs(1))
        {
            tokio::task::yield_now().await;
        }
        tokio::time::pause();
        advance(Duration::from_secs(6)).await;
        tokio::time::resume();
    };
    let (result, ()) = timeout(Duration::from_secs(10), async {
        tokio::join!(request, skip_backoff)
    })
    .await
    .unwrap();

    assert_eq!(result.unwrap(), 42);
    assert_eq!(calls.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn byte_limit_applies_to_streams_without_a_content_length() {
    let base = serve(Router::new().route(
        "/v1/file",
        get(async || {
            axum::body::Body::from_stream(futures_util::stream::iter([
                Ok::<_, std::io::Error>("abc"),
                Ok("def"),
            ]))
        }),
    ))
    .await;
    let metrics = Metrics::register(&mut Registry::default());
    let client = Client::new("bytes", &base, limits(), &metrics).unwrap();

    assert_eq!(client.get_bytes("file", 6).await.unwrap(), b"abcdef");
    assert!(matches!(
        client.get_bytes("file", 5).await,
        Err(Error::TooLarge)
    ));
}

#[tokio::test]
async fn authenticated_submissions_keep_status_and_bound_responses() {
    let base = serve(
        Router::new()
            .route(
                "/v1/add",
                post(|headers: header::HeaderMap, body: String| async move {
                    assert_eq!(headers[header::AUTHORIZATION], "Bearer test");
                    assert_eq!(body, "field=a%26b");
                    (StatusCode::ACCEPTED, "pending")
                }),
            )
            .route(
                "/v1/file",
                post(|body: String| async move {
                    assert!(body.contains("filename=\"file.bin\""));
                    assert!(body.contains("payload"));
                    "oversize"
                }),
            ),
    )
    .await;
    let metrics = Metrics::register(&mut Registry::default());
    let client = Client::new("test", &base, limits(), &metrics).unwrap();
    let mut headers = header::HeaderMap::new();
    headers.insert(
        header::AUTHORIZATION,
        header::HeaderValue::from_static("Bearer test"),
    );

    let reply = client
        .post_form("add", &[("field", "a&b")], headers.clone(), 7)
        .await
        .unwrap();
    assert_eq!(reply.status, 202);
    assert_eq!(reply.body, b"pending");
    let upload = client
        .upload("file", "data", "file.bin", b"payload".to_vec(), headers, 4)
        .await;
    assert!(matches!(upload, Err(Error::TooLarge)));
}

#[tokio::test]
async fn login_form_encodes_fields_and_headers_stay_on_origin() {
    let base = serve(
        Router::new()
            .route(
                "/v1/login",
                post(|headers: header::HeaderMap, body: String| async move {
                    assert_eq!(
                        headers[header::ORIGIN],
                        format!("http://{}", headers[header::HOST].to_str().unwrap())
                    );
                    assert_eq!(body, "field=a%26b+%2B");
                    [(header::SET_COOKIE, "session=test")]
                }),
            )
            .route(
                "/v1/check",
                get(|headers: header::HeaderMap| async move {
                    assert_eq!(headers[header::COOKIE], "session=test");
                    "ok"
                }),
            ),
    )
    .await;
    let metrics = Metrics::register(&mut Registry::default());
    let client = Client::new("test", &base, limits(), &metrics).unwrap();
    let response = client
        .login_form("login", &[("field", "a&b +")])
        .await
        .unwrap();
    let mut headers = header::HeaderMap::new();
    headers.insert(header::COOKIE, response[header::SET_COOKIE].clone());

    assert!(matches!(
        client
            .get_with_headers("https://example.org/", &(), headers.clone(), 10)
            .await,
        Err(Error::InvalidUrl)
    ));
    assert_eq!(
        client
            .get_with_headers("check", &(), headers, 10)
            .await
            .unwrap(),
        b"ok"
    );
}
