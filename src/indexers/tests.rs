mod docker;
use super::*;
use znab::Query;

#[test]
fn encrypted_settings_are_bound_to_the_source() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let key = dir.path().join("key");
    let source: Source = serde_json::from_str(r#"{"kind":"nzbgeek","key":"demo-only"}"#)?;
    let blob = secret::seal(&key, "one", &source)?;
    assert!(!blob.windows(9).any(|s| s == b"demo-only"));
    assert!(secret::open::<Source>(&key, "two", blob.clone()).is_err());
    assert_eq!(secret::open::<Source>(&key, "one", blob)?.key, source.key);
    Ok(())
}

use axum::{
    Router,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};

const PAGE: &str = "<article><a href='/item'>Fixture.S01</a><span>3 GiB</span></article>";

fn fixture(url: &str, login: &str, auth: Value, solver: Option<&str>) -> anyhow::Result<Provider> {
    let def = cardigann::Definition::from_yaml(&format!(
        r"
id: fixture
name: Fixture
type: private
language: en
links: [{url}]
{login}
search:
  paths: [{{path: /search}}]
  inputs: {{q: '{{{{ .Keywords }}}}'}}
  rows: {{selector: article}}
  fields:
    title: {{selector: a}}
    size: {{selector: span}}
    download: {{selector: a, attribute: href}}
"
    ))?;
    let mut config = auth;
    config["kind"] = json!("cardigann");
    config["url"] = json!(url);
    let metrics = Metrics::register(&mut crate::metrics::registry());
    Ok(Provider::new(
        "fixture".into(),
        serde_json::from_value(config)?,
        &BTreeMap::from([("fixture".into(), def)]),
        Budget::new(NonZeroU16::MIN, Duration::ZERO),
        &metrics,
        solver,
    )?)
}

async fn serve(routes: Router) -> anyhow::Result<String> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}/", listener.local_addr()?);
    tokio::spawn(axum::serve(listener, routes).into_future());
    Ok(url)
}

fn query(title: &str) -> Query {
    Query {
        title: title.into(),
        ..Query::default()
    }
}

#[tokio::test]
async fn login_cookie_is_reused_and_refreshed_once_on_expiry() -> anyhow::Result<()> {
    let logins = Arc::new(AtomicUsize::new(0));
    let calls = logins.clone();
    let searches = AtomicUsize::new(0);
    let searches = Arc::new(searches);
    let routes = Router::new()
        .route(
            "/login",
            post(move |body: String| {
                assert!(body.contains("user=demo") && body.contains("pass=fixture"));
                let n = calls.fetch_add(1, Ordering::SeqCst);
                async move {
                    (
                        StatusCode::FOUND,
                        [
                            ("set-cookie", format!("sid={n}; HttpOnly; Path=/")),
                            ("location", "/never-follow".to_owned()),
                        ],
                    )
                }
            }),
        )
        .route(
            "/search",
            get(move |headers: HeaderMap| {
                let n = searches.fetch_add(1, Ordering::SeqCst);
                async move {
                    assert_eq!(headers["cookie"], if n < 3 { "sid=0" } else { "sid=1" });
                    if n == 2 {
                        (StatusCode::UNAUTHORIZED, "")
                    } else {
                        (StatusCode::OK, PAGE)
                    }
                }
            }),
        );
    let url = serve(routes).await?;
    let provider = fixture(
        &url,
        r"
login:
  method: post
  path: login
  inputs: {user: '{{ .Config.username }}', pass: '{{ .Config.password }}'}
",
        json!({"username":"demo","password":"fixture"}),
        None,
    )?;
    for title in ["one", "two", "three"] {
        assert_eq!(provider.search(query(title)).await?.len(), 1);
    }
    assert_eq!(logins.load(Ordering::SeqCst), 2);
    Ok(())
}

#[tokio::test]
async fn shared_solver_preserves_separate_cookies_and_direct_sources_stay_direct()
-> anyhow::Result<()> {
    let solve = |raw: String| async move {
        let body: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(body["cmd"], "request.get");
        let url = url::Url::parse(body["url"].as_str().unwrap()).unwrap();
        let term = url.query_pairs().next().unwrap().1.into_owned();
        let account = term.split('-').next().unwrap();
        let cookies = body["cookies"].as_array().unwrap();
        assert_eq!(cookies[0]["value"], account);
        if term.ends_with("-again") {
            assert_eq!(cookies[1]["value"], account);
        } else {
            assert_eq!(cookies.len(), 1);
        }
        json!({"solution":{"status":200,"response":PAGE,"cookies":[{"name":"session","value":account}]}}).to_string()
    };
    let solver = serve(Router::new().route("/v1", post(solve))).await?;
    let url = serve(Router::new().route(
        "/search",
        get(|headers: HeaderMap| async move {
            assert_eq!(headers["cookie"], "id=direct");
            PAGE
        }),
    ))
    .await?;
    let login = "login: {method: cookie}";
    for name in ["alice", "bob", "direct"] {
        let provider = fixture(
            &url,
            login,
            json!({"cookie":format!("id={name}"),"flaresolverr":name!="direct"}),
            Some(&solver),
        )?;
        for term in [name.to_owned(), format!("{name}-again")] {
            assert_eq!(provider.search(query(&term)).await?.len(), 1);
        }
    }
    Ok(())
}

#[tokio::test]
async fn resolve_details_only_when_selected_and_keep_credentials_on_origin() -> anyhow::Result<()> {
    let visits = Arc::new(AtomicUsize::new(0));
    let pages = visits.clone();
    let routes = Router::new()
        .route("/search", get(|| async { PAGE }))
        .route(
            "/item",
            get(move |headers: HeaderMap| {
                assert_eq!(headers["cookie"], "id=one");
                pages.fetch_add(1, Ordering::SeqCst);
                async {
                    "<a href='//other.test/private'>unsafe</a><a class='real' href='torrent'>ok</a>"
                }
            }),
        )
        .route(
            "/torrent",
            get(|headers: HeaderMap| async move {
                assert_eq!(headers["cookie"], "id=one");
                "payload"
            }),
        )
        .route(
            "/magnet",
            get(|| async { "<a href='magnet:?xt=urn:btih:example'>magnet</a>" }),
        )
        .route(
            "/bad",
            get(|| async { "<a href='//other.test/private'>unsafe</a>" }),
        );
    let url = serve(routes).await?;
    let provider = fixture(
        &url,
        r"
login: {method: cookie}
download:
  selectors:
    - {selector: a, attribute: href}
    - {selector: a.real, attribute: href}
",
        json!({"cookie":"id=one"}),
        None,
    )?;
    let hits = provider.search(query("show")).await?;
    assert_eq!(visits.load(Ordering::SeqCst), 0);
    let link = provider.resolve(&hits[0].link).await?;
    assert_eq!(provider.download(&link).await?, b"payload");
    assert_eq!(visits.load(Ordering::SeqCst), 1);
    assert!(provider.resolve("/magnet").await?.starts_with("magnet:?"));
    assert!(provider.resolve("/bad").await.is_err());
    assert!(provider.resolve("https://other.test/item").await.is_err());
    Ok(())
}

#[tokio::test]
async fn api_key_and_repeated_categories_are_scoped_to_the_search() -> anyhow::Result<()> {
    let search = |headers: HeaderMap, uri: axum::http::Uri| async move {
        assert_eq!(headers["authorization"], "Bearer private");
        let params = url::form_urlencoded::parse(uri.query().unwrap().as_bytes())
            .into_owned()
            .collect::<Vec<_>>();
        let cats = params
            .iter()
            .filter(|(k, _)| k == "categories[]")
            .map(|(_, v)| v.as_str())
            .collect::<Vec<_>>();
        assert_eq!(cats, ["31", "32"]);
        assert!(params.contains(&("season".into(), "2".into())));
        assert!(params.contains(&("name".into(), "Test & categories[]=7 S02".into())));
        json!({"data":[{"attributes":{"display":"Fixture","file":"episode","id":13,"size":123}}]})
            .to_string()
    };
    let url = serve(Router::new().route("/api", get(search)).route(
        "/more",
        get(|| async {
            json!({"data":[
                {"attributes":{"file":"duplicate","id":13,"size":123}},
                {"attributes":{"file":"another","id":14,"size":234}}
            ]})
            .to_string()
        }),
    ))
    .await?;
    let def = cardigann::Definition::from_yaml(
        r#"
id: example
name: Example
type: private
language: en
links: [https://example.test/]
login: {method: get}
caps:
  categorymappings:
    - {id: 7, cat: Movies}
    - {id: 31, cat: TV/HD}
    - {id: 32, cat: TV/SD}
search:
  paths:
    - {path: movies, categories: [7], response: {type: json}}
    - {path: api, categories: [31, 32], response: {type: json}}
    - {path: more, response: {type: json}}
  headers:
    Authorization: ["Bearer {{ .Config.apikey }}"]
  inputs:
    $raw: "{{ range .Categories }}&categories[]={{.}}{{end}}"
    name: "{{ .Keywords }}"
    season: "{{ .Query.Season }}"
  rows: {selector: data, attribute: attributes}
  fields:
    display: {selector: display}
    filename: {selector: file}
    title:
      text: '{{ if and .Result.filename (ne .Result.filename "missing") }}{{ .Result.filename }}{{ else }}{{ .Result.display }}{{ end }}'
    _id: {selector: id}
    download: {text: '/file/{{ .Result._id }}'}
    size: {selector: size}
"#,
    )?;
    let metrics = Metrics::register(&mut crate::metrics::registry());
    let provider = Provider::new(
        "example".into(),
        serde_json::from_value(json!({"kind":"cardigann","key":"private","url":url}))?,
        &BTreeMap::from([("example".into(), def)]),
        Budget::new(NonZeroU16::MIN, Duration::ZERO),
        &metrics,
        None,
    )?;
    let result = provider
        .search(Query {
            category: 5000,
            season: Some(2),
            ..query("Test & categories[]=7")
        })
        .await?;
    assert_eq!(result.len(), 2);
    assert_eq!(result[1].title, "another");
    assert_eq!(result[0].title, "episode");
    assert_eq!(result[0].link, format!("{url}file/13"));
    Ok(())
}
