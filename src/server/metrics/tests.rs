use axum::{
    body::{Body, to_bytes},
    http::{Method, header},
    routing::get,
};
use prometheus_client::metrics::counter::Counter;
use tower::ServiceExt;

use super::*;

fn test_app(routes: Router) -> Router {
    let mut registry = crate::metrics::registry();
    let http = HttpMetrics::register(registry.sub_registry_with_prefix("http"));

    crate::server::router(routes.merge(crate::metrics::routes(registry)), http)
}

async fn send(app: &Router, method: Method, path: &str, body: Body) -> Response {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .body(body)
        .unwrap();
    app.clone().oneshot(request).await.unwrap()
}

async fn snapshot(app: &Router) -> String {
    let response = send(app, Method::GET, "/metrics", Body::empty()).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        response.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("application/openmetrics-text")
    );

    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(body.ends_with("# EOF\n"));
    body
}

#[tokio::test]
async fn one_scrape_includes_live_handles_from_independent_modules() {
    let mut registry = crate::metrics::registry();
    let http = HttpMetrics::register(registry.sub_registry_with_prefix("http"));
    let jobs: Counter = Counter::default();
    registry
        .sub_registry_with_prefix("worker")
        .register("jobs", "Completed jobs", jobs.clone());

    let app = crate::server::router(crate::metrics::routes(registry), http);
    assert!(snapshot(&app).await.contains("crabber_worker_jobs_total 0"));

    jobs.inc();
    let body = snapshot(&app).await;
    assert!(body.contains("crabber_worker_jobs_total 1"));
    assert!(body.contains(
        r#"crabber_http_requests_total{method="GET",route="/metrics",status_code="200"} 1"#
    ));

    let independent = test_app(Router::new());
    assert!(!snapshot(&independent).await.contains("crabber_worker_jobs"));
}

#[tokio::test]
async fn timeout_counts_start_at_zero_for_healthy_routes() {
    let app = test_app(Router::new().route("/ok", get(|| async { StatusCode::OK })));
    send(&app, Method::GET, "/ok", Body::empty()).await;

    let body = snapshot(&app).await;
    for code in [408, 504] {
        assert!(body.contains(&format!(
            "crabber_http_timeouts_total{{method=\"GET\",route=\"/ok\",status_code=\"{code}\"}} 0"
        )));
    }
}

#[tokio::test]
async fn counts_outcomes_without_exposing_request_values() {
    let app =
        test_app(Router::new().route("/items/{id}", get(|| async { StatusCode::GATEWAY_TIMEOUT })));
    for path in ["/items/private-id", "/items/another-id?key=secret"] {
        let response = send(&app, Method::GET, path, Body::empty()).await;
        assert_eq!(response.status(), StatusCode::GATEWAY_TIMEOUT);
    }

    let custom = Method::from_bytes(b"UNBOUNDED").unwrap();
    let response = send(&app, custom, "/private-path", Body::empty()).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    let body = snapshot(&app).await;
    for metric in ["requests", "timeouts"] {
        assert!(body.contains(&format!(
            "crabber_http_{metric}_total{{method=\"GET\",route=\"/items/{{id}}\",status_code=\"504\"}} 2"
        )), "{body}");
    }
    assert!(body.contains("method=\"OTHER\",route=\"unmatched\",status_code=\"404\""));
    for private in [
        "private-id",
        "another-id",
        "secret",
        "private-path",
        "UNBOUNDED",
    ] {
        assert!(!body.contains(private));
    }
}

#[tokio::test]
async fn measures_streamed_bytes_and_tracks_the_response_until_consumed() {
    let app =
        test_app(Router::new().route("/echo", axum::routing::post(|body: Body| async { body })));
    let input = Body::from_stream(Body::from("hello").into_data_stream());
    let response = send(&app, Method::POST, "/echo", input).await;

    let gauge = r#"crabber_http_requests_in_flight{method="POST",route="/echo"}"#;
    let pending = snapshot(&app).await;
    assert!(pending.contains(&format!("{gauge} 1")));

    let bytes = to_bytes(response.into_body(), 5).await.unwrap();
    assert_eq!(bytes, "hello");

    let completed = snapshot(&app).await;
    assert!(completed.contains(&format!("{gauge} 0")));
    assert!(
        completed.contains(r#"crabber_http_request_size_bytes_sum{method="POST",route="/echo"} 5"#)
    );
    assert!(completed.contains(
        r#"crabber_http_response_size_bytes_sum{method="POST",route="/echo",status_code="200"} 5"#
    ));
    assert!(completed.contains(r#"crabber_http_request_duration_seconds_count{method="POST",route="/echo",status_code="200"} 1"#));
}

#[tokio::test]
async fn cancellation_releases_the_in_flight_gauge() {
    let app = test_app(Router::new().route("/pending", get(std::future::pending::<()>)));

    tokio::select! {
        biased;
        _ = send(&app, Method::GET, "/pending", Body::empty()) => panic!("unexpected response"),
        () = tokio::task::yield_now() => {}
    }

    let body = snapshot(&app).await;
    assert!(body.contains(r#"crabber_http_requests_in_flight{method="GET",route="/pending"} 0"#));
}
