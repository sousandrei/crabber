use std::{num::NonZeroU16, time::Duration};

use axum::{Router, routing::get};
use prometheus_client::registry::Registry;
use tokio::net::TcpListener;

use super::*;

async fn client() -> Client {
    let app = Router::new()
        .route(
            "/v1/search",
            get(|uri: axum::http::Uri| async move {
                match uri.query() {
                    Some("q=Am%C3%A9lie+%26+%2B&year=2001") => r#"[{"TmdbId":194},{"TmdbId":20}]"#,
                    Some("q=none") => "[]",
                    _ => "invalid query",
                }
            }),
        )
        .route(
            "/v1/movie/603",
            get(|| async { r#"{"TmdbId":603,"Title":"The Matrix","Runtime":136,"Extra":true}"# }),
        )
        .route("/v1/movie/1", get(|| async { r#"{"TmdbId":2}"# }))
        .route("/v1/movie/2", get(|| async { r#"{"TmdbId":0}"# }))
        .route(
            "/v1/list/tmdb/trending",
            get(|| async { r#"[{"TmdbId":603,"Images":null}]"# }),
        );

    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1/", socket.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });

    let metrics = Metrics::register(&mut Registry::default());
    Client::at(
        &base,
        Limits::metadata(NonZeroU16::MIN, Duration::ZERO),
        &metrics,
    )
    .unwrap()
}

#[tokio::test]
async fn encoded_query_optional_year_and_order() {
    let client = client().await;
    assert!(client.search("  ", None).await.unwrap().is_empty());
    assert!(client.search("none", None).await.unwrap().is_empty());

    let movies = client.search(" Amélie & + ", Some(2001)).await.unwrap();
    let ids: Vec<_> = movies.iter().map(|m| m.tmdb_id.get()).collect();
    assert_eq!(ids, [194, 20]);
}

#[tokio::test]
async fn feed_and_detail_share_identity() {
    let client = client().await;
    let feed = client.trending().await.unwrap();
    let movie = client.movie(feed[0].tmdb_id).await.unwrap();
    assert_eq!(movie.title.as_deref(), Some("The Matrix"));
    assert_eq!(movie.runtime, Some(136));
}

#[tokio::test]
async fn wrong_missing_and_invalid_records_are_errors() {
    let client = client().await;
    assert!(matches!(
        client.movie(NonZeroU32::MIN).await,
        Err(Error::MismatchedMovie)
    ));
    assert!(matches!(
        client.movie(NonZeroU32::new(2).unwrap()).await,
        Err(Error::Http(_))
    ));
    assert!(
        matches!(client.movie(NonZeroU32::new(3).unwrap()).await, Err(Error::Http(crabber_http::Error::Status{status,..})) if status == 404)
    );
}
