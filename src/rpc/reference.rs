use axum::{Router, http::header, response::Html, routing::get};

const SPEC: &str = include_str!("../../generated/openapi/openapi.json");
const INDEX: &str = include_str!("../../generated/scalar/index.html");
const SCRIPT: &[u8] = include_bytes!("../../generated/scalar/scalar.js");

pub(super) fn routes() -> Router {
    let spec = ([(header::CONTENT_TYPE, "application/json")], SPEC);
    let page = (
        [(header::CONTENT_SECURITY_POLICY, "connect-src 'self'")],
        Html(INDEX),
    );
    let script = (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        SCRIPT,
    );

    Router::new()
        .route("/openapi.json", get(spec))
        .route("/docs", get(page))
        .route("/docs/scalar.js", get(script))
}

#[test]
fn openapi_covers_the_registered_connect_methods() {
    let spec: serde_json::Value = serde_json::from_str(SPEC).unwrap();
    let paths = spec["paths"].as_object().unwrap();
    let (_, shutdown) = tokio::sync::watch::channel(());
    let rpc = super::services(shutdown);

    let posts = paths
        .values()
        .filter(|path| path["post"].is_object())
        .count();
    assert_eq!(posts, rpc.methods().count());
    for method in rpc.methods() {
        assert!(paths[&format!("/{method}")]["post"].is_object(), "{method}");
    }

    let watch = &paths["/crabber.v1.SystemService/WatchSystemInfo"]["post"];
    let content = &watch["responses"]["200"]["content"];
    assert!(content["application/connect+json"].is_object());
    assert!(content["application/connect+proto"].is_object());
}

#[test]
fn openapi_describes_the_metrics_scrape() {
    let spec: serde_json::Value = serde_json::from_str(SPEC).unwrap();
    let responses = &spec["paths"]["/metrics"]["get"]["responses"];
    let content = &responses["200"]["content"];
    assert_eq!(
        content["application/openmetrics-text"]["schema"]["type"],
        "string"
    );
    assert!(responses["500"].is_object());
}
