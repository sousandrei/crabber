//! Jellyfin transport. The application owns credentials, matching and file ownership.
mod account;
mod events;
mod library;
pub use events::{Changes, Events};
pub use library::{Item, Library, Update};

use crabber_http::{
    Client as Http, Limits, Metrics,
    header::{self, HeaderMap, HeaderValue},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::json;
use std::{fmt::Write, num::NonZeroU16, time::Duration};
use url::Url;
use uuid::Uuid;

const TIMEOUT: Duration = Duration::from_secs(5);
const LIMIT: usize = 8 << 20;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid Jellyfin address or response")]
    Invalid,
    #[error("Jellyfin server identity changed")]
    Identity,
    #[error("Jellyfin credentials rejected or insufficient permissions")]
    Credentials,
    #[error("Jellyfin connection unavailable")]
    Unavailable,
}

impl From<crabber_http::Error> for Error {
    fn from(value: crabber_http::Error) -> Self {
        match value {
            crabber_http::Error::Status { status, .. } if matches!(status.as_u16(), 401 | 403) => {
                Self::Credentials
            }
            crabber_http::Error::InvalidUrl => Self::Invalid,
            _ => Self::Unavailable,
        }
    }
}

#[derive(Clone)]
pub struct Server {
    http: Http,
    base: Url,
    public: Url,
}

#[derive(Clone)]
pub struct Client {
    server: Server,
    id: String,
    headers: HeaderMap,
}

pub struct Login {
    pub client: Client,
    pub user_id: String,
    pub administrator: bool,
}

fn address(raw: &str) -> Result<Url, Error> {
    let url = Url::parse(&format!("{}/", raw.trim_end_matches('/'))).map_err(|_| Error::Invalid)?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(Error::Invalid);
    }
    Ok(url)
}

fn auth(device: &str, token: Option<&str>) -> Result<HeaderMap, Error> {
    let mut value = format!(
        r#"MediaBrowser Client="Crabber", Device="Crabber", DeviceId="{device}", Version="{}""#,
        env!("CARGO_PKG_VERSION")
    );
    if let Some(token) = token {
        if token.is_empty() || token.contains(['"', ',', '\\']) {
            return Err(Error::Credentials);
        }
        write!(value, r#", Token="{token}""#).map_err(|_| Error::Invalid)?;
    }
    let mut header = HeaderValue::from_str(&value).map_err(|_| Error::Credentials)?;
    header.set_sensitive(true);
    let mut headers = HeaderMap::new();
    headers.insert(header::AUTHORIZATION, header);
    Ok(headers)
}

#[derive(Deserialize)]
struct Identity {
    #[serde(rename = "Id")]
    id: String,
}

impl Server {
    /// # Errors
    /// Invalid server or browser address.
    pub fn new(url: &str, public: Option<&str>, metrics: &Metrics) -> Result<Self, Error> {
        let base = address(url)?;
        let public = address(public.unwrap_or(url))?
            .join("web/index.html")
            .map_err(|_| Error::Invalid)?;
        let limits = Limits {
            timeout: TIMEOUT,
            concurrency: const { NonZeroU16::new(4).unwrap() },
            spacing: Duration::ZERO,
        };
        let http = Http::new("jellyfin", base.as_str(), limits, metrics)?;
        Ok(Self { http, base, public })
    }

    /// # Errors
    /// Verify the public identity before sending any stored token.
    pub async fn identity(&self) -> Result<String, Error> {
        let info: Identity = self.http.get_json("System/Info/Public", &()).await?;
        if info.id.is_empty() {
            return Err(Error::Invalid);
        }
        Ok(info.id)
    }

    /// # Errors
    /// Rejects a changed server, an invalid key or insufficient library access.
    pub async fn connect(
        &self,
        expected: &str,
        key: &str,
    ) -> Result<(Client, Vec<Library>), Error> {
        if self.identity().await? != expected {
            return Err(Error::Identity);
        }
        let client = Client {
            server: self.clone(),
            id: expected.into(),
            headers: auth("crabber-background", Some(key))?,
        };
        let info: Identity = client.get("System/Info", &()).await?;
        if info.id != expected {
            return Err(Error::Identity);
        }
        let libraries = client.libraries().await?;
        Ok((client, libraries))
    }

    /// # Errors
    /// Rejects changed server identities and failed authentication.
    pub async fn login(&self, expected: &str, user: &str, password: &str) -> Result<Login, Error> {
        self.authenticate(expected, user, password, &Uuid::now_v7().to_string())
            .await
    }

    async fn authenticate(
        &self,
        expected: &str,
        user: &str,
        password: &str,
        device: &str,
    ) -> Result<Login, Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct SignIn {
            user: User,
            access_token: String,
            server_id: String,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct User {
            id: String,
            policy: Policy,
        }
        #[derive(Deserialize)]
        struct Policy {
            #[serde(rename = "IsAdministrator")]
            admin: bool,
        }

        if self.identity().await? != expected {
            return Err(Error::Identity);
        }
        let reply = self
            .http
            .post_document(
                "Users/AuthenticateByName",
                &json!({"Username":user,"Pw":password}),
                auth(device, None)?,
                LIMIT,
            )
            .await?;
        let data: SignIn = serde_json::from_slice(&reply.body).map_err(|_| Error::Invalid)?;
        if data.server_id != expected {
            return Err(Error::Identity);
        }

        let client = Client {
            server: self.clone(),
            id: expected.into(),
            headers: auth(device, Some(&data.access_token))?,
        };
        Ok(Login {
            client,
            user_id: data.user.id,
            administrator: data.user.policy.admin,
        })
    }
}

impl Client {
    async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        params: &impl serde::Serialize,
    ) -> Result<T, Error> {
        let bytes = self
            .server
            .http
            .get_with_headers(path, params, self.headers.clone(), LIMIT)
            .await?;
        serde_json::from_slice(&bytes).map_err(|_| Error::Invalid)
    }

    async fn post(&self, path: &str, body: &serde_json::Value) -> Result<(), Error> {
        self.server
            .http
            .post_document(path, body, self.headers.clone(), LIMIT)
            .await?;
        Ok(())
    }

    /// # Errors
    /// Fails if the server cannot end this session.
    pub async fn logout(&self) -> Result<(), Error> {
        self.post("Sessions/Logout", &json!({})).await
    }
}

impl Login {
    /// Create a uniquely named background credential. Never reuse another application's key.
    /// # Errors
    /// Requires an administrator and a successful key lookup.
    pub async fn provision(&self) -> Result<String, Error> {
        #[derive(Deserialize)]
        struct Keys {
            #[serde(rename = "Items")]
            items: Vec<Key>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Key {
            app_name: String,
            access_token: String,
        }
        if !self.administrator {
            return Err(Error::Credentials);
        }
        let name = format!("Crabber-{}", Uuid::now_v7());
        self.client
            .post(&format!("Auth/Keys?app={name}"), &json!({}))
            .await?;
        let keys: Keys = self.client.get("Auth/Keys", &()).await?;
        keys.items
            .into_iter()
            .find(|k| k.app_name == name)
            .map(|k| k.access_token)
            .ok_or(Error::Credentials)
    }
}
