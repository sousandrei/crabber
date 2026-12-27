use super::Database;
use super::cookie;
use anyhow::Result;
use axum::{
    extract::{Request, State},
    http::{StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use ring::rand::SecureRandom as _;
use std::sync::Arc;

#[derive(serde::Serialize, serde::Deserialize)]
struct Saved<T> {
    username: String,
    login: Option<T>,
}

fn digest(token: &str) -> ring::digest::Digest {
    ring::digest::digest(&ring::digest::SHA256, token.as_bytes())
}

use cookie::LIFETIME;

fn deadline() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp() + LIFETIME
}

#[derive(Clone)]
pub(crate) struct Identity {
    pub(crate) session: String,
    pub(crate) username: String,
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
        self.session(username, username.to_owned(), username == "admin", None)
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
        self.session(
            username,
            login.user_id.clone(),
            login.administrator,
            Some(login),
        )
        .await
    }

    async fn session(
        self: &Arc<Self>,
        username: &str,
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
        let saved = Saved {
            username: username.to_owned(),
            login: login.as_ref().map(|l| &l.session),
        };
        let key = self.session_key();
        let blob = crate::secret::seal(&key, &session, &saved)?;
        self.save_session(digest(&session).as_ref(), &blob, deadline())
            .await?;

        Ok(Identity {
            session,
            username: saved.username,
            user_id,
            administrator,
            login,
        })
    }

    fn session_key(&self) -> std::path::PathBuf {
        self.library
            .get()
            .map_or_else(|| self.credential_file(), |l| l.keyfile.clone())
    }

    pub(super) async fn restore(&self, token: &str) -> Result<Option<(Identity, bool)>> {
        let hash = digest(token);
        let Some((blob, expires)) = self.load_session(hash.as_ref()).await? else {
            return Ok(None);
        };
        let saved: Saved<jellyfin::Session> =
            crate::secret::open(&self.session_key(), token, blob)?;
        let username = saved.username;

        let (user_id, administrator, login) = match saved.login {
            Some(data) if !cfg!(feature = "dev-auth") => {
                let Some(library) = self.library.get() else {
                    return Ok(None);
                };
                let Some(server) = self.jellyfin_connection().await? else {
                    return Ok(None);
                };
                let login = library.server.resume(&server.server_id, data)?;
                (
                    login.user_id.clone(),
                    login.administrator,
                    Some(Arc::new(login)),
                )
            }
            #[cfg(feature = "dev-auth")]
            None => (username.clone(), username == "admin", None),
            _ => return Ok(None),
        };

        // Coalesce writes from the activity feed and concurrent page queries.
        let until = deadline();
        let renew = until - expires >= 3600;
        let identity = Identity {
            session: token.into(),
            username,
            user_id,
            administrator,
            login,
        };
        if renew {
            if let Some(active) = &identity.login {
                match active.verify().await {
                    Ok(()) => {}
                    // An outage must neither lock out existing users nor extend unverified sessions.
                    Err(jellyfin::Error::Unavailable) => return Ok(Some((identity, false))),
                    Err(_) => {
                        self.revoke_session(hash.as_ref()).await?;
                        return Ok(None);
                    }
                }
            }
            self.extend_session(hash.as_ref(), until).await?;
        }
        Ok(Some((identity, renew)))
    }

    pub(crate) async fn sign_out(&self, user: &Identity) -> Result<()> {
        self.revoke_session(digest(&user.session).as_ref()).await?;
        if let Some(login) = &user.login {
            let client = login.client.clone();
            tokio::spawn(async move {
                let _ = client.logout().await;
            });
        }
        Ok(())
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
        self.session(
            username,
            login.user_id.clone(),
            login.administrator,
            Some(login),
        )
        .await
    }
}

pub(crate) async fn authorize(
    State(db): State<Arc<Database>>,
    mut req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path();
    let browser = cookie::mode(req.headers());
    if browser.is_some()
        && req
            .headers()
            .get("sec-fetch-site")
            .is_some_and(|s| s != "same-origin" && s != "none")
    {
        return StatusCode::FORBIDDEN.into_response();
    }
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
    let token = if browser.is_some() {
        cookie::read(req.headers())
    } else {
        req.headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
    };
    let Some(token) = token else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let (identity, renew) = match db.restore(token).await {
        Ok(Some(session)) => session,
        Ok(None) => return StatusCode::UNAUTHORIZED.into_response(),
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    let refresh = browser
        .filter(|_| renew && path != "/crabber.v1.AccessService/SignOut")
        .map(|secure| cookie::value(token, secure));
    if !path.starts_with("/crabber.v1.AccessService/")
        && !path.starts_with("/crabber.v1.SystemService/")
        && !path.starts_with("/crabber.v1.SetupService/")
        && !db.available().await
    {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    req.extensions_mut().insert(identity);
    let mut response = next.run(req).await;
    if let Some(value) = refresh {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
    response
}
