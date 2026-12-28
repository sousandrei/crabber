mod connections;
mod settings;
use buffa::MessageView as _;
mod validate;
use super::{
    access::{administrator, database, identity},
    messages::crabber::v1 as api,
    services::crabber::v1::SetupService,
};
use crate::{
    Database,
    acquisition::Manager,
    configuration::{Deployment, Settings},
};
use connectrpc::{
    ConnectError, Encodable, RequestContext, Response, ServiceRequest, ServiceResult,
};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::sync::{Mutex, Notify};

pub(super) struct Service;

pub(crate) struct State {
    deployment: Deployment,
    metrics: crabber_http::Metrics,
    key: PathBuf,
    details: api::GetSettingsResponse,
    status: api::GetSetupResponse,
    complete: AtomicBool,
    reloading: AtomicBool,
    changing: Mutex<()>,
    pub(crate) reload: Notify,
}

impl State {
    pub(crate) async fn load(
        db: &Database,
        deployment: Deployment,
        metrics: crabber_http::Metrics,
    ) -> anyhow::Result<(Arc<Self>, Settings)> {
        let defaults = deployment.resolve(db.shared_settings().await?)?;
        let key = defaults.indexers.keyfile.unwrap_or_else(|| db.key_path());
        let saved = db.installation(&key).await?;
        let complete = saved.is_some();
        let saved = saved.unwrap_or_else(|| serde_json::json!({}));
        let settings = deployment.effective(db.shared_settings().await?, &saved)?;
        let retention = api::RetentionPolicy::from(settings.retention);
        let status = api::GetSetupResponse {
            jellyfin_configured: settings.jellyfin.is_some(),
            adult_enabled: settings.adult,
            torrents: settings.qbittorrent.is_some(),
            usenet: settings.sabnzbd.is_some(),
            retention: retention.into(),
            requester_only: matches!(settings.history, crate::configuration::History::Requester),
            ..Default::default()
        };
        let state = Self {
            details: connections::details(&deployment, &settings, &saved),
            deployment,
            metrics,
            key,
            status,
            complete: AtomicBool::new(complete),
            reloading: AtomicBool::new(false),
            changing: Mutex::default(),
            reload: Notify::default(),
        };
        Ok((Arc::new(state), settings))
    }

    pub(crate) fn log_configuration(&self, reload: bool, sources: usize) {
        tracing::info!(
            reload,
            configured = self.complete(),
            jellyfin = self.status.jellyfin_configured,
            qbittorrent = self.status.torrents,
            sabnzbd = self.status.usenet,
            sources,
            "service configuration loaded"
        );
    }

    pub(crate) fn complete(&self) -> bool {
        self.complete.load(Ordering::Acquire)
    }

    fn change(&self) -> Result<tokio::sync::MutexGuard<'_, ()>, ConnectError> {
        if self.reloading.load(Ordering::Acquire) {
            return Err(ConnectError::unavailable("Configuration is reloading"));
        }
        self.changing
            .try_lock()
            .map_err(|_| ConnectError::aborted("Setup is already in progress"))
    }
}
fn state(ctx: &RequestContext) -> Result<&State, ConnectError> {
    ctx.extensions()
        .get::<Arc<State>>()
        .map(Arc::as_ref)
        .ok_or_else(|| ConnectError::unavailable("Setup unavailable"))
}

fn storage<E>(_: E) -> ConnectError {
    ConnectError::internal("Check the database and credential key")
}

async fn check(
    ctx: &RequestContext,
    login: &jellyfin::Login,
    mut input: api::SetupSettings,
    save: bool,
) -> Result<api::ValidateSetupResponse, ConnectError> {
    if !login.administrator {
        return Err(ConnectError::permission_denied("Administrator required"));
    }
    let state = state(ctx)?;
    let _change = state.change()?;
    let local = state.complete() && settings::policy_only(&input);
    let live = local
        && input.adult_enabled.is_some()
        && input.requester_only.is_none()
        && input.retention.as_known() == Some(api::RetentionPolicy::Unspecified);
    let started = std::time::Instant::now();
    tracing::info!(save, local, "checking settings");
    let db = database(ctx)?;
    let active = ctx
        .extensions()
        .get::<Arc<Manager>>()
        .ok_or_else(|| ConnectError::unavailable("Acquisition unavailable"))?;
    let saved = db
        .installation(&state.key)
        .await
        .map_err(storage)?
        .unwrap_or_else(|| serde_json::json!({}));
    if input.remove_sabnzbd && input.sabnzbd.is_set() {
        return Err(ConnectError::invalid_argument(
            "Cannot replace and disconnect SABnzbd together",
        ));
    }
    let usenet_complete = if let Some(client) = input.sabnzbd.as_option_mut() {
        let folder = validate::completed_folder(client, &state.metrics).await?;
        client.complete = Some(folder.clone());
        Some(folder)
    } else {
        None
    };
    let proposed = settings::merge(
        &state.deployment,
        saved,
        &input,
        state.details.media.as_deref(),
    )?;
    let effective = state
        .deployment
        .effective(db.shared_settings().await.map_err(storage)?, &proposed)
        .map_err(|_| ConnectError::invalid_argument("Check client and indexer settings"))?;
    if let Some(key) = input.tmdb_key.as_deref().filter(|key| !key.is_empty()) {
        connections::check_tmdb(key, &state.metrics).await?;
    }
    let discovery = live.then(|| super::discovery::discovery(ctx)).transpose()?;
    let adult = effective.adult;
    let (torrents, usenet) = if local {
        (effective.qbittorrent.is_some(), effective.sabnzbd.is_some())
    } else {
        validate::validate(db, login, effective, &active.indexers, &state.metrics).await?
    };

    if input.remove_sabnzbd && !db.nzb_ids().await.map_err(storage)?.is_empty() {
        return Err(ConnectError::failed_precondition(
            "Crabber still manages SABnzbd downloads. Remove them before disconnecting.",
        ));
    }
    if save {
        db.save_installation(&state.key, &proposed)
            .await
            .map_err(storage)?;
        if let Some(discovery) = discovery {
            discovery.set_adult_enabled(adult);
        } else if !state.complete()
            && proposed == serde_json::json!({})
            && state.status.jellyfin_configured
        {
            state.complete.store(true, Ordering::Release);
        } else {
            state.reloading.store(true, Ordering::Release);
            state.reload.notify_one();
        }
    }
    tracing::info!(
        save,
        local,
        reloading = state.reloading.load(Ordering::Acquire),
        elapsed_ms = started.elapsed().as_millis(),
        "settings processed"
    );
    Ok(api::ValidateSetupResponse {
        torrents,
        usenet,
        usenet_complete,
        ..Default::default()
    })
}

pub(super) async fn preconfigured(ctx: &RequestContext, login: &jellyfin::Login) {
    let Ok(state) = state(ctx) else {
        return;
    };
    if !login.administrator
        || state.complete()
        || !state.status.jellyfin_configured
        || state.details.media.is_none()
    {
        return;
    }

    // Clients are optional. Let the same checks as the wizard decide whether
    // the deployment is ready, without preventing sign-in on partial setups.
    if check(ctx, login, api::SetupSettings::default(), true)
        .await
        .is_err()
    {
        tracing::info!("deployment validation incomplete, continuing with setup wizard");
    }
}

async fn status(ctx: &RequestContext) -> Result<api::GetSetupResponse, ConnectError> {
    let state = state(ctx)?;
    let mut status = state.status.clone();
    status.complete = state.complete();
    if let Some(discovery) = ctx.extensions().get::<crate::discovery::Discovery>() {
        status.adult_enabled = discovery.adult_enabled();
    }
    let db = database(ctx)?;
    status.jellyfin_configured = db.library.get().is_some();
    let (database, storage_ready) = db.health().await;
    status.database_unavailable = !database;
    status.storage_unavailable = !storage_ready;
    if !database {
        return Ok(status);
    }
    status.service_account_ready = db
        .jellyfin_connection()
        .await
        .map_err(storage)?
        .is_some_and(|c| c.encrypted_account.is_some());
    Ok(status)
}

impl SetupService for Service {
    async fn get_setup<'a>(
        &'a self,
        ctx: RequestContext,
        _: ServiceRequest<'_, api::GetSetupRequest>,
    ) -> ServiceResult<impl Encodable<api::GetSetupResponse> + Send + use<'a>> {
        Response::ok(status(&ctx).await?)
    }

    async fn get_settings<'a>(
        &'a self,
        ctx: RequestContext,
        _: ServiceRequest<'_, api::GetSettingsRequest>,
    ) -> ServiceResult<impl Encodable<api::GetSettingsResponse> + Send + use<'a>> {
        if !identity(&ctx)?.administrator {
            return Err(ConnectError::permission_denied("Administrator required"));
        }
        let state = state(&ctx)?;
        Response::ok(api::GetSettingsResponse {
            setup: status(&ctx).await?.into(),
            ..state.details.clone()
        })
    }

    async fn test_indexer<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::TestIndexerRequest>,
    ) -> ServiceResult<impl Encodable<api::TestIndexerResponse> + Send + use<'a>> {
        administrator(&ctx)?;
        let state = state(&ctx)?;
        let db = database(&ctx)?;
        let manager = ctx
            .extensions()
            .get::<Arc<Manager>>()
            .ok_or_else(|| ConnectError::unavailable("Acquisition unavailable"))?;
        let source = request
            .source
            .to_owned_message()
            .map_err(|_| ConnectError::invalid_argument("Invalid indexer"))?;
        let id = source.id.to_ascii_lowercase();
        let input = api::SetupSettings {
            sources: vec![source],
            flaresolverr_url: request.flaresolverr_url.map(str::to_owned),
            ..Default::default()
        };
        let saved = db
            .installation(&state.key)
            .await
            .map_err(storage)?
            .unwrap_or_else(|| serde_json::json!({}));
        let proposed = settings::merge(
            &state.deployment,
            saved,
            &input,
            state.details.media.as_deref(),
        )?;
        let mut settings = state
            .deployment
            .effective(db.shared_settings().await.map_err(storage)?, &proposed)
            .map_err(|_| ConnectError::invalid_argument("Check indexer settings"))?
            .indexers;
        settings.sources.retain(|key, _| key == &id);
        if settings.sources.is_empty() {
            return Err(ConnectError::invalid_argument("Choose an indexer"));
        }
        if input.sources[0].flaresolverr && settings.flaresolverr.is_none() {
            return Err(ConnectError::failed_precondition(
                "Connect FlareSolverr first or turn it off for this site.",
            ));
        }
        validate::check_sources(&manager.indexers, settings).await?;
        Response::ok(api::TestIndexerResponse::default())
    }

    async fn list_indexers<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::ListIndexersRequest>,
    ) -> ServiceResult<impl Encodable<api::ListIndexersResponse> + Send + use<'a>> {
        if !identity(&ctx)?.administrator {
            return Err(ConnectError::permission_denied("Administrator required"));
        }
        let indexers = &ctx
            .extensions()
            .get::<Arc<Manager>>()
            .ok_or_else(|| ConnectError::unavailable("Acquisition unavailable"))?
            .indexers;
        let refresh_failed = request.refresh && indexers.refresh().await.is_err();
        let definitions = indexers
            .catalog(request.language, request.category, request.supported)
            .await
            .into_iter()
            .map(|d| api::CommunityIndexer {
                supported: d.supported(),
                blocker: d.blocker().map(|b| format!("{b:?}")),
                id: d.id,
                name: d.name,
                language: d.language,
                categories: d.categories,
                access: d.access,
                login_method: d.login_method,
                modes: d.modes,
                ..Default::default()
            })
            .collect();
        let (configured_ids, flaresolverr_configured) = indexers.configured().await;
        Response::ok(api::ListIndexersResponse {
            definitions,
            configured_ids,
            refresh_failed,
            flaresolverr_configured,
            ..Default::default()
        })
    }

    async fn connect_jellyfin<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::ConnectJellyfinRequest>,
    ) -> ServiceResult<impl Encodable<api::ConnectJellyfinResponse> + Send + use<'a>> {
        let state = state(&ctx)?;
        let _change = state.change()?;
        let db = database(&ctx)?;
        if db.library.get().is_some() || state.complete() {
            return Err(ConnectError::failed_precondition(
                "Jellyfin already configured",
            ));
        }
        let settings = serde_json::from_value(
            serde_json::json!({"url":request.url,"public_url":request.public_url}),
        )
        .map_err(|_| ConnectError::invalid_argument("Check Jellyfin URL"))?;
        let user = db
            .bootstrap(settings, &state.metrics, request.username, request.password)
            .await
            .map_err(|_| {
                ConnectError::failed_precondition(
                    "Check Jellyfin URL, administrator credentials and libraries",
                )
            })?;
        Ok(crate::library::cookie::reply(
            &ctx,
            user.session,
            |session| api::ConnectJellyfinResponse {
                session,
                ..Default::default()
            },
        ))
    }

    async fn validate_setup<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::ValidateSetupRequest>,
    ) -> ServiceResult<impl Encodable<api::ValidateSetupResponse> + Send + use<'a>> {
        let input = request
            .settings
            .to_owned_message()
            .map_err(|_| ConnectError::invalid_argument("Invalid settings"))?;
        Response::ok(check(&ctx, administrator(&ctx)?, input, false).await?)
    }

    async fn complete_setup<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::CompleteSetupRequest>,
    ) -> ServiceResult<impl Encodable<api::CompleteSetupResponse> + Send + use<'a>> {
        let input = request
            .settings
            .to_owned_message()
            .map_err(|_| ConnectError::invalid_argument("Invalid settings"))?;
        check(&ctx, administrator(&ctx)?, input, true)
            .await
            .inspect_err(|error| {
                tracing::warn!(code=?error.code,"settings save failed");
            })?;
        Response::ok(api::CompleteSetupResponse {
            reloading: state(&ctx)?.reloading.load(Ordering::Acquire),
            ..Default::default()
        })
    }
}
