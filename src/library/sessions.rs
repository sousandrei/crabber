use super::{Database, Library, secret};
use anyhow::{Result, ensure};
use axum::{
    extract::{Request, State},
    http::{StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use ring::rand::SecureRandom as _;
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::{
    sync::{Mutex, watch},
    time::{Instant, sleep},
};

#[derive(Default)]
pub(super) struct Sessions(Mutex<HashMap<String, Session>>);

struct Session {
    login: Arc<jellyfin::Login>,
    stop: watch::Sender<()>,
}

#[derive(Clone)]
pub(crate) struct Identity {
    pub(crate) session: String,
    pub(crate) login: Arc<jellyfin::Login>,
}

impl Database {
    pub(crate) async fn sign_in(
        self: &Arc<Self>,
        username: &str,
        password: &str,
    ) -> Result<Identity> {
        let library = self.library.get().ok_or(jellyfin::Error::Unavailable)?;
        let _guard = library.connecting.lock().await;
        let saved = self.jellyfin_connection().await?;
        let id = if let Some(row) = &saved {
            row.server_id.clone()
        } else {
            library.server.identity().await?
        };
        let login = Arc::new(library.server.login(&id, username, password).await?);
        if library.client.get().is_none()
            && let Err(error) = library
                .setup(self, &id, &login, saved.and_then(|s| s.encrypted_key))
                .await
        {
            let _ = login.client.logout().await;
            return Err(error);
        }
        let mut bytes = [0u8; 32];
        ring::rand::SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| anyhow::anyhow!("session generation failed"))?;
        let session = uuid::Uuid::from_slice(&bytes[..16])?.simple().to_string()
            + &uuid::Uuid::from_slice(&bytes[16..])?.simple().to_string();
        let (stop, mut stopped) = watch::channel(());
        library.sessions.0.lock().await.insert(
            session.clone(),
            Session {
                login: login.clone(),
                stop,
            },
        );
        let db = self.clone();
        let key = session.clone();
        let user = login.clone();
        tokio::spawn(async move {
            let deadline = Instant::now() + Duration::from_hours(24);
            tokio::select! {
                _=stopped.changed()=>{},
                ()=tokio::time::sleep_until(deadline)=>db.sign_out(&key).await,
                ()=listen(&db,&user.client),if user.administrator=>{},
            }
        });
        Ok(Identity { session, login })
    }

    pub(crate) async fn sign_out(&self, key: &str) {
        if let Some(library) = self.library.get() {
            let session = library.sessions.0.lock().await.remove(key);
            if let Some(session) = session {
                let _ = session.stop.send(());
                let _ = session.login.client.logout().await;
            }
        }
    }
}

impl Library {
    async fn setup(
        &self,
        db: &Database,
        id: &str,
        login: &jellyfin::Login,
        saved: Option<Vec<u8>>,
    ) -> Result<()> {
        let aad = format!("jellyfin:{id}");
        let mut encrypted = None;
        let key = if let Some(key) = &self.key {
            key.clone()
        } else if let Some(blob) = saved {
            secret::open::<String>(&self.keyfile, &aad, blob)?
        } else {
            ensure!(login.administrator, jellyfin::Error::Credentials);
            login.client.libraries().await?;
            let key = login.provision().await?;
            encrypted = Some(secret::seal(&self.keyfile, &aad, &key)?);
            key
        };
        let (client, _) = self.server.connect(id, &key).await?;
        db.pin_jellyfin(id, encrypted.as_deref()).await?;
        self.client.get_or_init(|| client);
        Ok(())
    }
}

pub(crate) async fn authorize(
    State(db): State<Arc<Database>>,
    mut req: Request,
    next: Next,
) -> Response {
    let Some(library) = db.library.get() else {
        return next.run(req).await;
    };
    if req.uri().path() == "/crabber.v1.AccessService/SignIn"
        || !req.uri().path().starts_with("/crabber.v1.")
    {
        return next.run(req).await;
    }
    let Some(token) = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let login = library
        .sessions
        .0
        .lock()
        .await
        .get(token)
        .map(|s| s.login.clone());
    let Some(login) = login else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let identity = Identity {
        session: token.into(),
        login,
    };
    req.extensions_mut().insert(identity);
    next.run(req).await
}

async fn listen(db: &Database, client: &jellyfin::Client) {
    let mut delay = 1;
    loop {
        if let Ok(mut events) = client.events().await {
            if let Ok(ids) = db.tracked_items().await {
                for batch in ids.chunks(100) {
                    let _ = recheck(db, client, batch).await;
                }
            }
            while let Ok(changes) = events.next_change().await {
                delay = 1;
                let mut ids = changes.items_added;
                ids.extend(changes.items_updated);
                ids.extend(changes.items_removed);
                for batch in ids.chunks(100) {
                    let _ = recheck(db, client, batch).await;
                }
            }
        }
        sleep(Duration::from_secs(delay)).await;
        delay = (delay * 2).min(60);
    }
}

async fn recheck(db: &Database, client: &jellyfin::Client, ids: &[String]) -> Result<()> {
    let current = client.by_ids(ids).await?;
    for id in ids {
        if current.iter().any(|e| e.id == *id) {
            continue;
        }
        for title in db.affected_titles(id).await? {
            if let Some(job) = db.request_for(title.parse()?).await? {
                db.schedule_job(
                    "acquisition",
                    &job,
                    time::OffsetDateTime::now_utc().unix_timestamp(),
                    None,
                    true,
                )
                .await?;
            }
        }
        db.unmatch_jellyfin(id).await?;
    }
    Ok(())
}
