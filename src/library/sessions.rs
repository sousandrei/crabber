use super::Database;
use anyhow::Result;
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
    time::Instant,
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
        let saved = self.jellyfin_connection().await?;
        let id = if let Some(row) = &saved {
            row.server_id.clone()
        } else {
            library.server.identity().await?
        };
        let login = Arc::new(library.server.login(&id, username, password).await?);
        if (login.administrator || saved.is_none_or(|s| s.encrypted_account.is_none()))
            && let Err(error) = library.setup(self, &id, &login, None).await
        {
            let _ = login.client.logout().await;
            return Err(error);
        }
        self.session(login).await
    }

    async fn session(self: &Arc<Self>, login: Arc<jellyfin::Login>) -> Result<Identity> {
        let library = self.library.get().ok_or(jellyfin::Error::Unavailable)?;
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
        tokio::spawn(async move {
            let deadline = Instant::now() + Duration::from_hours(24);
            tokio::select! {
                _=stopped.changed()=>{},
                ()=tokio::time::sleep_until(deadline)=>db.sign_out(&key).await,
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

impl Database {
    pub(crate) async fn bootstrap(
        self: &Arc<Self>,
        settings: super::Settings,
        metrics: &crabber_http::Metrics,
        username: &str,
        password: &str,
    ) -> Result<Identity> {
        anyhow::ensure!(
            self.library.get().is_none() && self.jellyfin_connection().await?.is_none(),
            "Jellyfin already configured"
        );
        let url = settings.url.clone();
        let public = settings.public_url.clone();
        let library = super::Library::build(self, settings, None, metrics, Arc::default())?;
        let server = library.server.identity().await?;
        let login = Arc::new(library.server.login(&server, username, password).await?);
        if let Err(error) = library
            .setup(self, &server, &login, Some((&url, public.as_deref())))
            .await
        {
            let _ = login.client.logout().await;
            return Err(error);
        }
        self.library
            .set(library)
            .map_err(|_| anyhow::anyhow!("already configured"))?;
        self.session(login).await
    }
}

pub(crate) async fn authorize(
    State(db): State<Arc<Database>>,
    mut req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path();
    if !path.starts_with("/crabber.v1.")
        || matches!(
            path,
            "/crabber.v1.AccessService/SignIn"
                | "/crabber.v1.SetupService/GetSetup"
                | "/crabber.v1.SetupService/ConnectJellyfin"
        )
    {
        return next.run(req).await;
    }
    let Some(library) = db.library.get() else {
        return StatusCode::PRECONDITION_FAILED.into_response();
    };
    if !path.starts_with("/crabber.v1.AccessService/")
        && !path.starts_with("/crabber.v1.SetupService/")
        && req
            .extensions()
            .get::<Arc<crate::rpc::setup::State>>()
            .is_some_and(|s| !s.complete())
    {
        return StatusCode::PRECONDITION_FAILED.into_response();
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
