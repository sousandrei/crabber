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
pub(crate) struct Sessions(Mutex<HashMap<String, Session>>);

struct Session {
    identity: Identity,
    stop: watch::Sender<()>,
}

#[derive(Clone)]
pub(crate) struct Identity {
    pub(crate) session: String,
    pub(crate) user_id: String,
    pub(crate) administrator: bool,
    pub(crate) login: Option<Arc<jellyfin::Login>>,
}

impl Database {
    #[cfg(feature = "dev-auth")]
    pub(crate) async fn development_login(
        self: &Arc<Self>,
        username: &str,
        password: &str,
    ) -> Result<Identity> {
        anyhow::ensure!(
            matches!(username, "admin" | "viewer") && password == "pass",
            jellyfin::Error::Credentials
        );
        self.session(username.to_owned(), username == "admin", None)
            .await
    }

    #[cfg(any(not(feature = "dev-auth"), test))]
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
        self.session(login.user_id.clone(), login.administrator, Some(login))
            .await
    }

    async fn session(
        self: &Arc<Self>,
        user_id: String,
        administrator: bool,
        login: Option<Arc<jellyfin::Login>>,
    ) -> Result<Identity> {
        let mut bytes = [0u8; 32];
        ring::rand::SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| anyhow::anyhow!("session generation failed"))?;
        let session = uuid::Uuid::from_slice(&bytes[..16])?.simple().to_string()
            + &uuid::Uuid::from_slice(&bytes[16..])?.simple().to_string();
        let (stop, mut stopped) = watch::channel(());
        let identity = Identity {
            session: session.clone(),
            user_id,
            administrator,
            login,
        };
        self.sessions.0.lock().await.insert(
            session.clone(),
            Session {
                identity: identity.clone(),
                stop,
            },
        );
        let db = Arc::downgrade(self);
        let key = session.clone();
        tokio::spawn(async move {
            let deadline = Instant::now() + Duration::from_hours(24);
            tokio::select! {
                _=stopped.changed()=>{},
                ()=tokio::time::sleep_until(deadline)=>if let Some(db)=db.upgrade(){db.sign_out(&key).await;},
            }
        });
        Ok(identity)
    }

    pub(crate) async fn sign_out(&self, key: &str) {
        let session = self.sessions.0.lock().await.remove(key);
        if let Some(session) = session {
            let _ = session.stop.send(());
            if let Some(login) = session.identity.login {
                let _ = login.client.logout().await;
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
        self.session(login.user_id.clone(), login.administrator, Some(login))
            .await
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
    if !cfg!(feature = "dev-auth") && db.library.get().is_none() {
        return StatusCode::PRECONDITION_FAILED.into_response();
    }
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
    let login = db
        .sessions
        .0
        .lock()
        .await
        .get(token)
        .map(|s| s.identity.clone());
    let Some(identity) = login else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if !path.starts_with("/crabber.v1.AccessService/")
        && !path.starts_with("/crabber.v1.SystemService/")
        && !path.starts_with("/crabber.v1.SetupService/")
        && !db.available().await
    {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    req.extensions_mut().insert(identity);
    next.run(req).await
}
