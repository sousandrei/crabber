//! Source registry and shared searches for interactive and scheduled requests.
use crate::secret;
mod search;
mod source;
#[cfg(test)]
mod tests;
use crate::{Database, scheduler::Scheduler};
use crabber_http::{Budget, Limits, Metrics};
use serde::{Deserialize, Serialize};
use source::Provider;
use std::{
    collections::BTreeMap,
    num::{NonZeroU16, NonZeroU32},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};
use tokio::sync::{Mutex, RwLock};
use znab::{Protocol, Release};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Nzbgeek,
    Newznab,
    Torznab,
    Cardigann,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub kind: Kind,
    pub key: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub cookie: Option<String>,
    #[serde(default)]
    pub flaresolverr: bool,
    pub url: Option<String>,
    pub priority: Option<i32>,
    pub rate: Option<u32>,
    pub timeout: Option<u64>,
    pub solver: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Settings {
    pub sources: BTreeMap<String, Source>,
    pub keyfile: Option<PathBuf>,
    pub community: bool,
    pub flaresolverr: Option<String>,
    pub media: Option<String>,
    pub codecs: Vec<String>,
    pub audio: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid indexer settings or encryption key")]
    Key,
    #[error(transparent)]
    Source(#[from] znab::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("community catalog refresh failed")]
    Catalog,
}

#[derive(Clone)]
pub struct Candidate {
    provider: Arc<Provider>,
    release: Release,
}
impl Candidate {
    #[must_use]
    pub fn title(&self) -> &str {
        &self.release.title
    }
    #[must_use]
    pub fn protocol(&self) -> Protocol {
        self.provider.protocol
    }
    #[must_use]
    pub fn source(&self) -> &str {
        &self.provider.id
    }
    #[must_use]
    pub fn size(&self) -> u64 {
        self.release.size
    }
    pub(crate) fn details(&self) -> &Release {
        &self.release
    }
    pub(crate) fn settings(&self) -> &Source {
        &self.provider.config
    }
    pub(crate) async fn resolve(&self) -> Result<String, znab::Error> {
        self.provider.resolve(&self.release.link).await
    }

    pub(crate) async fn download(&self, link: &str) -> Result<Vec<u8>, znab::Error> {
        self.provider.download(link).await
    }
}

#[derive(Default)]
pub struct Results {
    pub releases: Vec<Candidate>,
    pub errors: BTreeMap<String, znab::Error>,
    pub timed_out: bool,
}

struct Registry {
    definitions: cardigann::Catalog,
    active: BTreeMap<String, Arc<Provider>>,
    configs: BTreeMap<String, Source>,
}

pub struct Indexers {
    db: Arc<Database>,
    key: PathBuf,
    budget: Budget,
    metrics: Metrics,
    registry: RwLock<Registry>,
    changes: Mutex<()>,
    jobs: crate::scheduler::Jobs,
    archive: crabber_http::Client,
    flaresolverr: Option<String>,
}

impl Indexers {
    pub(crate) async fn validate_sources(
        &self,
        settings: Settings,
    ) -> Result<Vec<Protocol>, (String, znab::Error)> {
        let mut providers = Vec::new();
        {
            let registry = self.registry.read().await;
            for (id, source) in settings.sources {
                let name = match source.kind {
                    Kind::Cardigann => registry
                        .definitions
                        .get(&id)
                        .map_or_else(|| id.clone(), |d| d.name.clone()),
                    Kind::Nzbgeek => "NZBGeek".to_owned(),
                    _ => id.clone(),
                };
                let provider = Provider::new(
                    id,
                    source,
                    &registry.definitions,
                    self.budget.clone(),
                    &self.metrics,
                    settings.flaresolverr.as_deref(),
                )
                .map_err(|error| (name.clone(), error))?;
                providers.push((name, provider));
            }
        }
        let mut protocols = Vec::new();
        for (name, provider) in providers {
            let started = std::time::Instant::now();
            let indexer = provider.id.as_str();
            tracing::info!(indexer, "testing indexer");
            provider.test().await.map_err(|error| {
                tracing::warn!(
                    indexer,
                    ?error,
                    elapsed_ms = started.elapsed().as_millis(),
                    "indexer check failed"
                );
                (name, error)
            })?;
            tracing::info!(
                indexer,
                elapsed_ms = started.elapsed().as_millis(),
                "indexer check passed"
            );
            protocols.push(provider.protocol);
        }
        Ok(protocols)
    }

    pub(crate) async fn register(
        db: Arc<Database>,
        settings: Settings,
        metrics: &Metrics,
        scheduler: &mut Scheduler,
    ) -> Result<Arc<Self>, Error> {
        let key = settings.keyfile.unwrap_or_else(|| db.key_path());
        let mut configs = BTreeMap::new();
        for (id, encrypted) in db.indexers().await? {
            if !settings.sources.contains_key(&id) {
                let mut saved: serde_json::Map<String, serde_json::Value> =
                    secret::open(&key, &id, encrypted).map_err(|_| Error::Key)?;
                // Legacy records included these fields even when no limit was set.
                for field in ["ratio", "minutes", "inactive"] {
                    saved.remove(field);
                }
                let source = serde_json::from_value(serde_json::Value::Object(saved))
                    .map_err(|_| Error::Key)?;
                configs.insert(id, source);
            }
        }
        configs.extend(settings.sources);
        let budget = Budget::new(
            const { NonZeroU16::new(5).unwrap() },
            Duration::from_millis(100),
        );
        let definitions = if let Some(bytes) = db.definitions().await? {
            parse(bytes).await?.0
        } else {
            BTreeMap::new()
        };
        let mut active = BTreeMap::new();
        let mut community = settings.community;
        for (id, config) in &configs {
            if config.kind == Kind::Cardigann {
                community = true;
                if !definitions.contains_key(id) {
                    continue;
                }
            }
            let provider = Provider::new(
                id.clone(),
                config.clone(),
                &definitions,
                budget.clone(),
                metrics,
                settings.flaresolverr.as_deref(),
            )?;
            active.insert(id.clone(), Arc::new(provider));
        }

        let archive = crabber_http::Client::with_budget(
            "catalog",
            "https://codeload.github.com/",
            Limits::metadata(const { NonZeroU16::MIN }, Duration::ZERO),
            metrics,
            Some(budget.clone()),
        )
        .map_err(|_| Error::Catalog)?;
        let service = Arc::new(Self {
            db,
            key,
            budget,
            metrics: metrics.clone(),
            registry: RwLock::new(Registry {
                definitions,
                active,
                configs,
            }),
            changes: Mutex::default(),
            jobs: scheduler.jobs("indexer_catalog"),
            archive,
            flaresolverr: settings.flaresolverr,
        });
        let worker = service.clone();
        let jobs = scheduler.register("indexer_catalog", move |_| {
            let service = worker.clone();
            async move {
                if community
                    || service
                        .registry
                        .read()
                        .await
                        .configs
                        .values()
                        .any(|c| c.kind == Kind::Cardigann)
                {
                    service.refresh().await?;
                }
                Ok(())
            }
        });
        if community {
            jobs.ensure_recurring(
                "",
                time::OffsetDateTime::now_utc(),
                const { NonZeroU32::new(86400).unwrap() },
            )
            .await?;
        }
        Ok(service)
    }

    /// # Errors
    /// Retains the previous archive if retrieval, parsing or activation fails.
    pub async fn refresh(&self) -> Result<(), Error> {
        let _guard = self.changes.lock().await;
        let bytes = self
            .archive
            .get_bytes("Prowlarr/Indexers/zip/refs/heads/master", 16 << 20)
            .await
            .map_err(|_| Error::Catalog)?;
        let (definitions, data) = parse(bytes).await?;
        let mut changed = BTreeMap::new();
        for (id, config) in &self.registry.read().await.configs {
            if config.kind == Kind::Cardigann {
                let provider = Provider::new(
                    id.clone(),
                    config.clone(),
                    &definitions,
                    self.budget.clone(),
                    &self.metrics,
                    self.flaresolverr.as_deref(),
                )?;
                changed.insert(id.clone(), Arc::new(provider));
            }
        }
        self.db.save_definitions(&data).await?;
        let mut registry = self.registry.write().await;
        registry.definitions = definitions;
        registry.active.extend(changed);
        Ok(())
    }

    pub(crate) async fn configured(&self) -> (Vec<String>, bool) {
        (
            self.registry.read().await.configs.keys().cloned().collect(),
            self.flaresolverr.is_some(),
        )
    }

    pub async fn catalog(
        &self,
        language: &str,
        category: &str,
        supported: Option<bool>,
    ) -> Vec<cardigann::Definition> {
        self.registry
            .read()
            .await
            .definitions
            .values()
            .filter(|d| {
                d.language.starts_with(language)
                    && (category.is_empty() || d.categories.iter().any(|c| c.starts_with(category)))
                    && supported.is_none_or(|s| d.supported() == s)
            })
            .cloned()
            .collect()
    }

    /// # Errors
    /// Validate before saving. Unsuccessful edits leave the previous source active.
    pub async fn save(&self, id: &str, mut config: Source) -> Result<Vec<u32>, Error> {
        let _guard = self.changes.lock().await;
        // Preserve the approved origin if a later archive changes its homepage.
        if config.kind == Kind::Cardigann && config.url.is_none() {
            config.url = self
                .registry
                .read()
                .await
                .definitions
                .get(id)
                .map(|d| d.homepage.clone());
        }
        let provider = Provider::new(
            id.into(),
            config.clone(),
            &self.registry.read().await.definitions,
            self.budget.clone(),
            &self.metrics,
            self.flaresolverr.as_deref(),
        )?;
        let categories = provider.test().await?;
        if config.kind == Kind::Cardigann {
            self.jobs
                .ensure_recurring(
                    "",
                    time::OffsetDateTime::now_utc(),
                    const { NonZeroU32::new(86400).unwrap() },
                )
                .await?;
        }
        let sealed = secret::seal(&self.key, id, &config).map_err(|_| Error::Key)?;
        self.db.save_indexer(id, &sealed).await?;
        let mut registry = self.registry.write().await;
        registry.configs.insert(id.into(), config);
        registry.active.insert(id.into(), Arc::new(provider));
        Ok(categories)
    }
}

async fn parse(data: Vec<u8>) -> Result<(cardigann::Catalog, Vec<u8>), Error> {
    tokio::task::spawn_blocking(move || {
        Ok((cardigann::catalog(&data).map_err(|_| Error::Catalog)?, data))
    })
    .await
    .map_err(|_| Error::Catalog)?
}
