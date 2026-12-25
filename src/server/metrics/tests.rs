use axum::{
    body::{Body, to_bytes},
    http::Method,
};
use tower::ServiceExt;

use super::*;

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
async fn counts_outcomes_without_exposing_request_values() {
    let app = instrument(
        Router::new().route("/items/{id}", get(|| async { StatusCode::GATEWAY_TIMEOUT })),
    );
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
