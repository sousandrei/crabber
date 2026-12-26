mod docker;
mod recovery;
mod removal;
mod stream;

use std::{collections::BTreeMap, sync::Mutex};

use axum::{
    Router,
    routing::{get, post},
};
use qbittorrent::Credentials;
use serde_json::json;

use super::*;
use crate::{
    media::{Audience, Item, MediaId, MediaKind, Title},
    scheduler::SchedulerMetrics,
    torrents::{Episode, Wanted},
};

const HASH: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER: &str = "abcdef0123456789abcdef0123456789abcdef01";

fn scheduler(db: &Arc<Database>) -> Scheduler {
    Scheduler::new(
        db.clone(),
        SchedulerMetrics::register(&mut crate::metrics::registry()),
    )
}

#[tokio::test]
async fn lost_add_response_is_recovered_by_the_scheduler_without_a_second_add() -> anyhow::Result<()>
{
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let db = Arc::new(Database::open(&path).await?);
    let plan = plan(episode(&db).await?, episode(&db).await?)?;
    let observed = db.clone();
    let (sender, mut receiver) = tokio::sync::mpsc::channel(1);
    let add = post(move |body: String| async move {
        let job = observed.torrent(HASH).await.unwrap().unwrap();
        assert!(body.contains(&job.id));
        sender.try_send(job).unwrap();
        axum::http::StatusCode::BAD_GATEWAY
    });
    let app = Router::new()
        .route("/api/v2/torrents/info", get(async || "[]"))
        .route("/api/v2/torrents/add", add);
    let mut runner = scheduler(&db);
    let manager = Manager::register(db.clone(), Some(serve(app).await?), &mut runner, None)
        .await?
        .unwrap();
    assert!(manager.submit(plan, "/data").await.is_err());
    let pending = receiver.try_recv()?;
    assert_eq!(pending.stage, Stage::Pending);
    drop(manager);
    drop(runner);
    db.close().await;

    let db = Arc::new(Database::open(&path).await?);
    let (client, log) = fixture(pending.incomplete).await?;
    let mut runner = scheduler(&db);
    Manager::register(db.clone(), Some(client), &mut runner, None).await?;
    let (stop, rx) = tokio::sync::oneshot::channel();
    let worker = tokio::spawn(runner.run(rx));
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while db
            .upcoming_jobs(1)
            .await
            .unwrap()
            .iter()
            .any(|job| job.scope != AUDIT)
        {
            tokio::task::yield_now().await;
        }
    })
    .await?;
    stop.send(()).unwrap();
    worker.await?;

    assert_eq!(db.torrent(HASH).await?.unwrap().stage, Stage::Managed);
    let writes = log.lock().unwrap().clone();
    assert_eq!(
        writes
            .iter()
            .filter(|command| command.starts_with("start "))
            .count(),
        1
    );
    assert!(!writes.iter().any(|command| command.starts_with("add ")));
    db.close().await;
    Ok(())
}

async fn episode(db: &Database) -> anyhow::Result<MediaId> {
    let id = MediaId::generate();
    db.resolve_or_insert(&Title {
        item: Item::Media(id, MediaKind::Episode),
        audience: Audience::General,
        anime: false,
        metadata: crate::media::Metadata {
            title: "Episode".into(),
            ..Default::default()
        },
        external_ids: std::collections::BTreeSet::new(),
    })
    .await?;
    Ok(id)
}

fn plan(first: MediaId, second: MediaId) -> anyhow::Result<Plan> {
    let files = ["S01E02.mkv", "sample.mkv", "S01E01.mkv"].map(|name| qbittorrent::File {
        path: name.to_owned(),
        length: 10,
    });
    let titles = BTreeMap::from([
        (
            Episode {
                season: 1,
                number: 1,
            },
            first,
        ),
        (
            Episode {
                season: 1,
                number: 2,
            },
            second,
        ),
    ]);
    Ok(Plan::prepare(
        Metadata::restore(HASH.into(), files.into())?,
        &Wanted::Episodes(&titles),
    )?)
}

#[tokio::test]
async fn reservation_is_atomic_and_maps_titles_by_file_index() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("db")).await?;
    let first = episode(&db).await?;
    let second = episode(&db).await?;
    let (job, mut files) = plan(first, second)?.record("/data")?;

    files[2].title = Some(MediaId::generate());
    assert!(db.reserve_torrent(&job, &files).await.is_err());
    assert!(db.torrent(HASH).await?.is_none());
    files[2].title = Some(first);
    assert!(db.reserve_torrent(&job, &files).await?);
    assert!(!db.reserve_torrent(&job, &files).await?);

    let stored = db.torrent_files(&job.id).await?;
    assert_eq!(
        stored.iter().map(|file| file.title).collect::<Vec<_>>(),
        [Some(second), None, Some(first)]
    );
    assert_eq!(restore(&db, &job).await?.selected_bytes(), 20);
    db.cancel_pending_torrent(&job.id).await?;
    assert!(db.reserve_torrent(&job, &files).await?);
    db.close().await;
    Ok(())
}

type Writes = Arc<Mutex<Vec<String>>>;

async fn fixture(incomplete: String) -> anyhow::Result<(Client, Writes)> {
    let completed = json!({"rid": 1, "full_update": true, "torrents": {
        (HASH): {"state":"stalledUP", "tags":"crabber", "auto_tmm":false,
            "download_path":incomplete,"save_path":"/data/shows","size":20,
            "amount_left":0,"progress":1,"dlspeed":0,"eta":0}
    }})
    .to_string();
    let writes = Writes::default();
    let log = writes.clone();
    let info = get(move |uri: axum::http::Uri| async move {
        let mut torrent = json!({
            "hash": HASH, "state": "stoppedDL", "tags": "user", "auto_tmm": false,
            "save_path": "/data/shows", "download_path": incomplete
        });
        if uri.query() == Some("tag=crabber") {
            torrent["tags"] = json!("crabber, user");
            let mut foreign = torrent.clone();
            foreign["hash"] = json!(OTHER);
            return json!([torrent, foreign]).to_string();
        }
        json!([torrent]).to_string()
    });
    let files = get(async || {
        json!([
            {"index":0,"name":"S01E02.mkv","priority":1,"size":10},
            {"index":1,"name":"sample.mkv","priority":0,"size":10},
            {"index":2,"name":"S01E01.mkv","priority":1,"size":10}
        ])
        .to_string()
    });
    let action = post(move |uri: axum::http::Uri, body: String| async move {
        let action = uri.path().rsplit('/').next().unwrap();
        log.lock().unwrap().push(format!("{action} {body}"));
    });
    let routes = Router::new()
        .route("/api/v2/sync/maindata", get(async move || completed))
        .route("/api/v2/torrents/info", info)
        .route("/api/v2/torrents/files", files)
        .route("/api/v2/torrents/{action}", action);
    Ok((serve(routes).await?, writes))
}

async fn serve(routes: Router) -> anyhow::Result<Client> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}", listener.local_addr()?);
    tokio::spawn(axum::serve(listener, routes).into_future());
    let metrics = crabber_http::Metrics::register(&mut crate::metrics::registry());
    Ok(Client::new(
        &url,
        Credentials::ApiKey("fixture".into()),
        &metrics,
    )?)
}

#[tokio::test]
async fn recovery_requires_the_reserved_paths_and_does_not_resume_a_manual_pause()
-> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let db = Database::open(&path).await?;
    let (job, files) = plan(episode(&db).await?, episode(&db).await?)?.record("/data")?;
    db.reserve_torrent(&job, &files).await?;
    db.close().await;

    let db = Database::open(&path).await?;
    let (different, log) = fixture("/elsewhere".into()).await?;
    assert!(
        reconcile(&db, &different, HASH, &Roots::default())
            .await
            .is_err()
    );
    assert_eq!(db.torrent(HASH).await?.unwrap().stage, Stage::Pending);
    assert_eq!(log.lock().unwrap().len(), 0);

    let (client, log) = fixture(job.incomplete).await?;
    clean_tags(&db, &client).await?;
    assert!(db.torrent(OTHER).await?.is_none());
    reconcile(&db, &client, HASH, &Roots::default()).await?;
    assert_eq!(db.torrent(HASH).await?.unwrap().stage, Stage::Managed);
    // The client now reports the same stopped state but the start has already happened.
    reconcile(&db, &client, HASH, &Roots::default()).await?;
    assert_eq!(
        *log.lock().unwrap(),
        [
            format!("removeTags hashes={OTHER}&tags=crabber"),
            format!("addTags hashes={HASH}&tags=crabber"),
            format!("start hashes={HASH}"),
            format!("addTags hashes={HASH}&tags=crabber"),
        ]
    );
    db.close().await;
    Ok(())
}
