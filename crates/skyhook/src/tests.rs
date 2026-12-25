use std::{num::NonZeroU16, time::Duration};

use axum::{Router, routing::get};
use prometheus_client::registry::Registry;
use tokio::net::TcpListener;

use super::*;

async fn client() -> Client {
    let app = Router::new()
        .route("/v2/tvdb/search/", get(|uri: axum::http::Uri| async move {
            match uri.query() {
                Some("language=eng&term=A+%26+B") => r#"[{"tvdbId":2},{"tvdbId":1}]"#,
                Some("language=eng&term=tmdb%3A95396") => r#"[{"tvdbId":371980,"rating":{"value":8.6},"seasons":[{"seasonNumber":0}]}]"#,
                _ => "invalid query",
            }
        }))
        .route("/v2/tvdb/shows/eng/371980/official", get(|| async {
            r#"{"tvdbId":371980,"rating":{"count":12,"value":"8.6"},"episodes":[{"tvdbId":10872740,"tvdbShowId":371980,"seasonNumber":0,"episodeNumber":11}]}"#
        }))
        .route("/v2/tvdb/shows/eng/1/official", get(|| async { r#"{"tvdbId":2}"# }))
        .route("/v2/tvdb/shows/eng/2/official", get(|| async {
            r#"{"tvdbId":2,"episodes":[{"tvdbId":3,"tvdbShowId":1,"seasonNumber":1,"episodeNumber":1}]}"#
        }));

    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v2/tvdb/", socket.local_addr().unwrap());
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
async fn search_encodes_terms_and_details_supply_episodes() {
    let client = client().await;
    assert!(client.search(" ").await.unwrap().is_empty());
    let shows = client.search(" A & B ").await.unwrap();
    assert_eq!(
        shows.iter().map(|s| s.tvdb_id.get()).collect::<Vec<_>>(),
        [2, 1]
    );

    let results = client.search("tmdb:95396").await.unwrap();
    let show = &results[0];
    assert!(show.episodes.is_empty());
    let detail = client.details(show.tvdb_id).await.unwrap();
    assert_eq!(
        detail.rating.unwrap().value,
        show.rating.as_ref().unwrap().value
    );
    assert_eq!(
        detail.episodes[0].season_number,
        show.seasons[0].season_number
    );
    assert_eq!(detail.episodes[0].episode_number, 11);
}

#[tokio::test]
async fn rejects_unrelated_series_and_episodes() {
    let client = client().await;
    for id in [1, 2] {
        assert!(matches!(
            client.details(NonZeroU32::new(id).unwrap()).await,
            Err(Error::MismatchedSeries)
        ));
    }
}
