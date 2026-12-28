use std::num::NonZeroU16;

use axum::{Json, Router, routing::post};
use prometheus_client::registry::Registry;
use serde_json::{Value, json};
use tokio::net::TcpListener;

use super::*;

async fn respond(Json(request): Json<Value>) -> Json<Value> {
    let vars = &request["variables"];
    let query = request["query"].as_str().unwrap();
    assert!(query.contains("isAdult: $adult"));
    assert!(!query.contains("Bebop"));
    assert!(vars["adult"].is_boolean());

    let result = match query.split_whitespace().nth(1).unwrap() {
        op if op.starts_with("Search(") && vars["term"] == "Bebop & +" => {
            json!({"data":{"page":{"media":[
                {"id":1, "title":{}, "isAdult":false},
                {"id":2, "title":{}, "isAdult":true},
                {"id":3, "title":{}}
            ]}}})
        }
        op if op.starts_with("Details(") => {
            json!({"data":{"media":{"id":1,"title":{},"isAdult":false}}})
        }
        _ => json!({"data":{"page":{"media":[]}}, "errors":[{"message":"partial"}]}),
    };
    Json(result)
}

async fn client() -> Client {
    let app = Router::new().route("/", post(respond));
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/", socket.local_addr().unwrap());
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
async fn rejects_unclassified_and_wrong_audience_results() {
    let client = client().await;
    for (adult, id) in [(false, 1), (true, 2)] {
        let results = client.search(" Bebop & + ", adult).await.unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id.get(), id);
    }

    assert!(
        client
            .details(NonZeroU32::MIN, true)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .details(NonZeroU32::MIN, false)
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn rejects_partial_results_and_wrong_ids() {
    let client = client().await;
    assert!(matches!(
        client.search("partial", false).await,
        Err(Error::GraphQl)
    ));
    assert!(matches!(
        client.details(NonZeroU32::new(2).unwrap(), false).await,
        Err(Error::MismatchedId)
    ));
}

#[test]
fn missing_voice_actors_preserve_other_credits_and_hide_spoilers() {
    let details: Credits = serde_json::from_value(json!({
        "id":1, "isAdult":true, "genres":[],
        "studios":{"nodes":[{"name":"Example"}]}, "staff":{"edges":[]},
        "tags":[{"name":"Hidden","isMediaSpoiler":true},{"name":"Visible"}],
        "characters":{"edges":[
            {"voiceActors":null},
            {"voiceActors":[{"name":{"full":"Casey"}}]}
        ]}
    }))
    .unwrap();
    assert_eq!(details.studios().next(), Some("Example"));
    assert_eq!(details.cast().collect::<Vec<_>>(), ["Casey"]);
    assert_eq!(details.tags().collect::<Vec<_>>(), ["Visible"]);
}
