use super::{Database, Library};
use crate::secret;
use anyhow::{Context, Result, ensure};
use jellyfin::{Client, Login};
use ring::rand::{SecureRandom, SystemRandom};
use std::{sync::Arc, time::Duration};
use tokio::{sync::Mutex, time::Instant};

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Account {
    #[serde(default)]
    pub administrator: bool,
    pub id: String,
    pub name: String,
    pub password: String,
}

pub(super) struct Session {
    pub client: Client,
    pub id: String,
}

#[derive(Default)]
struct State {
    current: Option<Arc<Session>>,
    retry: Option<Instant>,
}

#[derive(Default)]
pub(super) struct Service {
    state: Mutex<State>,
    // Serialize only setup and new logins. Library reads use the shared session.
    connecting: Mutex<()>,
}

fn password() -> Result<String> {
    use std::fmt::Write as _;
    let mut random = [0; 32];
    SystemRandom::new()
        .fill(&mut random)
        .map_err(|_| anyhow::anyhow!("could not generate Jellyfin credentials"))?;
    let mut text = String::with_capacity(64);
    for byte in random {
        write!(text, "{byte:02x}")?;
    }
    Ok(text)
}

impl Library {
    pub(super) async fn setup(
        &self,
        db: &Database,
        server: &str,
        admin: &Login,
        urls: Option<(&str, Option<&str>)>,
    ) -> Result<()> {
        ensure!(admin.administrator, jellyfin::Error::Credentials);
        let _setup = self.service.connecting.lock().await;
        if let Some(saved) = db.jellyfin_connection().await? {
            ensure!(saved.server_id == server, jellyfin::Error::Identity);
            if let Some(blob) = saved.encrypted_account {
                let context = format!("jellyfin-account:{server}");
                let mut account = secret::open::<Account>(&self.keyfile, &context, blob)?;
                if account.administrator {
                    return Ok(());
                }
                admin
                    .upgrade_service(server, &account.id, &account.name, &account.password)
                    .await?;
                let session = self.authenticate(server, &account).await?;
                account.administrator = true;
                let blob = secret::seal(&self.keyfile, &context, &account)?;
                db.upgrade_jellyfin(server, &blob).await?;
                self.service.state.lock().await.current = Some(session);
                self.reconnect.notify_one();
                return Ok(());
            }
        }

        let name = format!("crabber-{}", uuid::Uuid::now_v7().simple());
        let password = password()?;
        let id = admin.create_account(&name, &password).await?;
        let account = Account {
            administrator: true,
            id,
            name,
            password,
        };
        let session = self.authenticate(server, &account).await?;
        let blob = secret::seal(
            &self.keyfile,
            &format!("jellyfin-account:{server}"),
            &account,
        )?;
        db.pin_jellyfin(server, &blob, urls).await?;

        self.service.state.lock().await.current = Some(session);
        self.reconnect.notify_one();
        Ok(())
    }

    async fn authenticate(&self, server: &str, account: &Account) -> Result<Arc<Session>> {
        let client = self
            .server
            .service_login(server, &account.id, &account.name, &account.password)
            .await?;
        Ok(Arc::new(Session {
            client,
            id: account.id.clone(),
        }))
    }

    pub(super) async fn background(&self, db: &Database) -> Result<Arc<Session>> {
        if let Some(cached) = self.service.state.lock().await.current.clone() {
            return Ok(cached);
        }
        let _connecting = self.service.connecting.lock().await;
        {
            let state = self.service.state.lock().await;
            if let Some(cached) = &state.current {
                return Ok(cached.clone());
            }
            ensure!(
                state.retry.is_none_or(|at| Instant::now() >= at),
                "Jellyfin sign-in is backing off"
            );
        }

        let saved = db
            .jellyfin_connection()
            .await?
            .context("Jellyfin needs setup")?;
        let blob = saved
            .encrypted_account
            .context("Jellyfin needs administrator sign-in")?;
        let account = secret::open::<Account>(
            &self.keyfile,
            &format!("jellyfin-account:{}", saved.server_id),
            blob,
        )?;
        let result = self.authenticate(&saved.server_id, &account).await;
        let mut state = self.service.state.lock().await;
        match &result {
            Ok(session) => {
                state.current = Some(session.clone());
                state.retry = None;
            }
            Err(error) => {
                let delay = if matches!(
                    error.downcast_ref::<jellyfin::Error>(),
                    Some(jellyfin::Error::Credentials | jellyfin::Error::Identity)
                ) {
                    tracing::warn!("Jellyfin service account requires administrator attention");
                    Duration::from_mins(5)
                } else {
                    Duration::from_secs(5)
                };
                state.retry = Some(Instant::now() + delay);
            }
        }
        result
    }

    pub(super) async fn invalidate(&self, failed: &Arc<Session>) {
        let mut state = self.service.state.lock().await;
        if state
            .current
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(active, failed))
        {
            state.current = None;
            self.reconnect.notify_one();
        }
    }

    /// Replay once only on explicit authentication rejection, never on a lost response.
    pub(super) async fn request<T, E: Into<anyhow::Error>, F: Future<Output = Result<T, E>>>(
        &self,
        db: &Database,
        operation: impl Fn(Client) -> F,
    ) -> Result<T> {
        let session = self.background(db).await?;
        let result = operation(session.client.clone()).await.map_err(Into::into);
        if matches!(
            result
                .as_ref()
                .err()
                .and_then(|e| e.downcast_ref::<jellyfin::Error>()),
            Some(jellyfin::Error::Credentials)
        ) {
            self.invalidate(&session).await;
            let fresh = self.background(db).await?;
            return operation(fresh.client.clone()).await.map_err(Into::into);
        }
        result
    }
}
