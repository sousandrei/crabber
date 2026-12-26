use crabber_http::{
    Client,
    header::{AUTHORIZATION, COOKIE, HeaderMap, HeaderValue, SET_COOKIE},
};
use tokio::sync::Mutex;

use super::Error;

pub enum Credentials {
    ApiKey(String),
    Password { username: String, password: String },
}

pub(super) enum Auth {
    Bearer(HeaderValue),
    Session {
        username: String,
        password: String,
        cookie: Mutex<Option<HeaderValue>>,
    },
}

impl Auth {
    pub fn new(credentials: Credentials) -> Result<Self, Error> {
        match credentials {
            Credentials::ApiKey(key)
                if !key.is_empty() && key.bytes().all(|b| b.is_ascii_graphic()) =>
            {
                let mut value = HeaderValue::from_str(&format!("Bearer {key}"))
                    .map_err(|_| Error::Credentials)?;
                value.set_sensitive(true);
                Ok(Self::Bearer(value))
            }
            Credentials::Password { username, password }
                if !username.trim().is_empty() && !password.is_empty() =>
            {
                Ok(Self::Session {
                    username,
                    password,
                    cookie: Mutex::default(),
                })
            }
            _ => Err(Error::Credentials),
        }
    }

    pub async fn headers(
        &self,
        http: &Client,
        rejected: Option<&HeaderValue>,
    ) -> Result<HeaderMap, Error> {
        let mut headers = HeaderMap::new();
        match self {
            Self::Bearer(value) => {
                headers.insert(AUTHORIZATION, value.clone());
            }
            Self::Session {
                username,
                password,
                cookie,
            } => {
                // Concurrent callers reuse a session renewed by the first waiter.
                let mut current = cookie.lock().await;
                if current.is_none() || current.as_ref() == rejected {
                    let form = [("username", username), ("password", password)];
                    let response = http.login_form("api/v2/auth/login", &form).await?;
                    *current = Some(session_cookie(&response)?);
                }
                headers.insert(COOKIE, current.as_ref().ok_or(Error::Unauthorized)?.clone());
            }
        }
        Ok(headers)
    }
}

// qBittorrent may use its internal port in the name, even behind a reverse proxy.
fn session_cookie(headers: &HeaderMap) -> Result<HeaderValue, Error> {
    let candidates: Vec<_> = headers
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|header| {
            let pair = header.to_str().ok()?.split(';').next()?.trim();
            let (name, value) = pair.split_once('=')?;
            if name.is_empty() || value.is_empty() {
                return None;
            }
            Some((name, pair))
        })
        .collect();
    let pair = match candidates.as_slice() {
        [] => return Err(Error::Unauthorized),
        [(_, pair)] => pair,
        many => {
            many.iter()
                .find(|(name, _)| *name == "SID" || name.starts_with("QBT_SID_"))
                .ok_or(Error::InvalidResponse)?
                .1
        }
    };
    let mut cookie = HeaderValue::from_str(pair).map_err(|_| Error::InvalidResponse)?;
    cookie.set_sensitive(true);
    Ok(cookie)
}
