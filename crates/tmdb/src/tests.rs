use super::*;
use axum::{Router, http::Uri};
use prometheus_client::registry::Registry;
use std::{num::NonZeroU16, time::Duration};

#[tokio::test]
async fn requests_each_list_and_filters_unclassified_and_adult_titles() {
    let app=Router::new().fallback(|uri:Uri| async move {
        let query=uri.query().unwrap().strip_prefix("api_key=fixture").unwrap();
        let discover="&include_adult=false&sort_by=popularity.desc&";
        let id=match uri.path(){
            "/3/trending/movie/day" if query.is_empty()=>1,
            "/3/trending/tv/day" if query.is_empty()=>2,
            "/3/discover/movie" if query==format!("{discover}primary_release_date.gte=2030-01-01")=>3,
            "/3/discover/tv" if query==format!("{discover}first_air_date.gte=2030-01-01")=>4,
            _=>panic!("unexpected request")
        };
        format!(r#"{{"results":[{{"id":{id},"adult":false,"name":"Example"}},{{"id":5,"adult":true}},{{"id":6}}]}}"#)
    });
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/3/", socket.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });

    let metrics = Metrics::register(&mut Registry::default());
    let client = Client::at(
        &base,
        ApiKey("fixture".into()),
        Limits::metadata(NonZeroU16::MIN, Duration::ZERO),
        &metrics,
    )
    .unwrap();
    let from = Date::from_ordinal_date(2030, 1).unwrap();
    for (id, feed) in (1..).zip([
        Feed::TrendingMovies,
        Feed::TrendingSeries,
        Feed::UpcomingMovies,
        Feed::UpcomingSeries,
    ]) {
        let entries = client.list(feed, from).await.unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id.get(), id);
        assert_eq!(entries[0].title.as_deref(), Some("Example"));
    }
}
