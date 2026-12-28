use std::{num::NonZeroU16, time::Duration};

use axum::{Router, routing::get};
use prometheus_client::registry::Registry;
use tokio::net::TcpListener;

use super::*;

const KEY: &str = "11111111-2222-4333-8444-555555555555";

async fn client() -> Client {
    let app = Router::new()
        .route("/v4/tpdb/movie/search", get(|uri: axum::http::Uri| async move {
            assert_eq!(uri.query(),Some("q=A+%26+B"));
            r#"[
                {"ItemType":"Movie","Title":"One","ForeignIds":{"TpdbId":"11111111-2222-4333-8444-555555555555"}},
                {"ItemType":"Movie","Title":"No ID","ForeignIds":{"TmdbId":123}},
                {"ItemType":"Movie","Title":"Malformed","ForeignIds":{"TpdbId":"invalid"}},
                {"ItemType":"Scene","Title":"Other","ForeignIds":{"StashId":"11111111-2222-4333-8444-555555555555"}},
                {"ItemType":"Movie","Deleted":true,"Title":"Gone","ForeignIds":{"TpdbId":"11111111-2222-4333-8444-555555555555"}}
            ]"#
        }))
        .route("/v4/scene/search", get(|| async {
            r#"[{"ItemType":"Scene","Title":"Two","ForeignIds":{"StashId":"11111111-2222-4333-8444-555555555555"}}]"#
        }))
        .route("/v4/tpdb/movie/{id}", get(|| async {
            r#"{"ItemType":0,"Title":"One","ForeignIds":{"TpdbId":"11111111-2222-4333-8444-555555555555"}}"#
        }))
        .route("/v4/scene/{id}", get(|| async {
            r#"{"ItemType":1,"Title":"Two",
                "Ratings":{"Imdb":null,"Tmdb":{"Count":42,"Value":7.5},"Metacritic":{"Value":110}},
                "Credits":[{"PersonName":"","Performer":{"Name":"Casey"}},{}],
                "Studio":{"Title":"Example"},"Tags":[{"Name":"Test"}],"ForeignIds":{"StashId":"11111111-2222-4333-8444-555555555555"}}"#
        }));

    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v4/", socket.local_addr().unwrap());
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
async fn verifies_both_catalogs_and_both_item_type_encodings() {
    let client = client().await;
    let key = Uuid::parse_str(KEY).unwrap();
    for id in [Id::Movie(key), Id::Scene(key)] {
        let results = client.search(id.catalog(), " A & B ").await.unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, id);

        let details = client.details(id).await.unwrap().unwrap();
        assert_eq!(details.title, results[0].title);
        assert_eq!(details.id, id);
        if matches!(id, Id::Scene(_)) {
            assert_eq!(details.extras.cast().collect::<Vec<_>>(), [("Casey", None)]);
            assert_eq!(
                details.extras.scores().collect::<Vec<_>>(),
                [("TMDB", 7.5, Some(42))]
            );
            assert_eq!(details.extras.studio(), Some("Example"));
            assert_eq!(details.extras.tags().next(), Some("Test"));
        } else {
            assert!(details.extras.scores().next().is_none());
        }
    }
}

#[tokio::test]
async fn rejects_mismatched_response_identity() {
    let client = client().await;
    assert!(matches!(
        client.details(Id::Scene(Uuid::from_u128(42))).await,
        Err(Error::MismatchedId)
    ));
}
