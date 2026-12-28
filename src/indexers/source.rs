use super::{Kind, Source};
use crabber_http::{Budget, Limits, Metrics};
use std::{collections::HashMap, num::NonZeroU16, sync::Arc, time::Duration};
use tokio::{
    sync::{Mutex, OnceCell},
    time::Instant,
};
use znab::{Capabilities, Error, Protocol, Query, Release};

enum Backend {
    Api(znab::Client),
    Community(Box<cardigann::Client>),
}

type Answer = Result<Arc<Vec<Release>>, Error>;
type Entry = Arc<OnceCell<(Instant, Answer)>>;

pub(super) struct Provider {
    pub id: String,
    pub config: Source,
    pub protocol: Protocol,
    backend: Backend,
    cache: Mutex<HashMap<Query, Entry>>,
    caps: Mutex<Option<(Instant, Arc<Capabilities>)>>,
}

impl Provider {
    pub fn new(
        id: String,
        config: Source,
        catalog: &cardigann::Catalog,
        budget: Budget,
        metrics: &Metrics,
        shared_solver: Option<&str>,
    ) -> Result<Self, Error> {
        let timeout = config.timeout.unwrap_or(10);
        let rate = config.rate.unwrap_or(10);
        if timeout == 0 || rate == 0 || config.key.as_deref().is_some_and(|s| s.trim().is_empty()) {
            return Err(Error::Invalid);
        }
        let limits = Limits {
            timeout: Duration::from_secs(timeout),
            concurrency: const { NonZeroU16::new(2).unwrap() },
            spacing: Duration::from_secs(1).div_f64(f64::from(rate)),
        };
        let endpoint = config.url.as_deref();
        let (protocol, backend) = match config.kind {
            Kind::Cardigann => {
                let def = catalog.get(&id).ok_or(Error::Unsupported)?;
                let limits = Limits {
                    spacing: limits.spacing.max(def.delay),
                    ..limits
                };
                let solver_url = if config.flaresolverr {
                    Some(shared_solver.ok_or(Error::Invalid)?)
                } else {
                    config.solver.as_deref()
                };
                let solver = solver_url
                    .map(|base| {
                        crabber_http::Client::with_budget(
                            "flaresolverr",
                            &format!("{}/", base.trim_end_matches('/')),
                            Limits {
                                timeout: config
                                    .timeout
                                    .map_or(super::search::SOLVER_TIMEOUT, Duration::from_secs),
                                ..limits
                            },
                            metrics,
                            Some(budget.clone()),
                        )
                    })
                    .transpose()?;
                let credentials = cardigann::Credentials {
                    key: config.key.clone(),
                    cookie: config.cookie.clone(),
                    username: config.username.clone(),
                    password: config.password.clone(),
                };
                if endpoint.is_none() && def.login_method.is_some() {
                    return Err(Error::Invalid);
                }
                let client = cardigann::Client::new(
                    def,
                    endpoint.unwrap_or(&def.homepage),
                    limits,
                    metrics,
                    budget,
                    credentials,
                    solver,
                )
                .map_err(community_error)?;
                (Protocol::Torrent, Backend::Community(Box::new(client)))
            }
            kind => {
                let url = if kind == Kind::Nzbgeek {
                    if config.key.is_none() {
                        return Err(Error::Credentials);
                    }
                    endpoint.unwrap_or(znab::NZBGEEK)
                } else {
                    endpoint.ok_or(Error::Invalid)?
                };
                let protocol = if kind == Kind::Torznab {
                    Protocol::Torrent
                } else {
                    Protocol::Usenet
                };
                (
                    protocol,
                    Backend::Api(znab::Client::new(
                        url,
                        config.key.clone(),
                        limits,
                        metrics,
                        budget,
                    )?),
                )
            }
        };
        Ok(Self {
            id,
            config,
            protocol,
            backend,
            cache: Mutex::default(),
            caps: Mutex::default(),
        })
    }

    async fn capabilities(&self, client: &znab::Client) -> Result<Arc<Capabilities>, Error> {
        let mut cache = self.caps.lock().await;
        if let Some((at, caps)) = &*cache
            && at.elapsed() < Duration::from_hours(24)
        {
            return Ok(caps.clone());
        }
        let caps = Arc::new(client.capabilities().await?);
        *cache = Some((Instant::now(), caps.clone()));
        Ok(caps)
    }

    pub async fn test(&self) -> Result<Vec<u32>, Error> {
        match &self.backend {
            Backend::Api(client) => Ok(self.capabilities(client).await?.categories().collect()),
            Backend::Community(..) => {
                self.fetch(&Query {
                    title: "test".into(),
                    ..Query::default()
                })
                .await?;
                Ok(vec![])
            }
        }
    }

    async fn fetch(&self, query: &Query) -> Result<Vec<Release>, Error> {
        match &self.backend {
            Backend::Api(client) => {
                let caps = self.capabilities(client).await?;
                client.search(&caps, query).await
            }
            Backend::Community(client) => {
                let hits = client
                    .search_query(&cardigann::Query {
                        keywords: &query.keywords(),
                        category: query.category,
                        season: query.season,
                        episode: query.episode,
                        imdb: query.imdb.as_deref(),
                        tmdb: query.tmdb,
                        tvdb: query.tvdb,
                        year: query.year,
                    })
                    .await
                    .map_err(community_error)?;
                Ok(hits
                    .into_iter()
                    .map(|h| Release {
                        title: h.title,
                        link: h.link,
                        size: h.size,
                        seeders: h.seeders,
                        ids: vec![],
                    })
                    .collect())
            }
        }
    }

    pub(super) fn uses_solver(&self) -> bool {
        self.config.kind == Kind::Cardigann
            && (self.config.flaresolverr || self.config.solver.is_some())
    }

    pub(super) async fn invalidate(&self, query: &Query) {
        // Never evict an in-flight search shared with another request.
        let mut cache = self.cache.lock().await;
        if cache.get(query).is_some_and(|entry| entry.get().is_some()) {
            cache.remove(query);
        }
    }

    pub async fn search(&self, query: Query) -> Answer {
        let entry = {
            let mut cache = self.cache.lock().await;
            cache.retain(|_, entry| entry.get().is_none_or(|(until, _)| *until > Instant::now()));
            cache.entry(query.clone()).or_default().clone()
        };
        let (_, answer) = entry
            .get_or_init(|| async {
                let answer = self.fetch(&query).await.map(Arc::new);
                let seconds = match &answer {
                    Ok(list) if list.is_empty() => 60,
                    Ok(_) => 300,
                    Err(_) => 0,
                };
                (Instant::now() + Duration::from_secs(seconds), answer)
            })
            .await;
        answer.clone()
    }

    pub async fn resolve(&self, link: &str) -> Result<String, Error> {
        match &self.backend {
            Backend::Community(c) => c.resolve(link).await.map_err(community_error),
            Backend::Api(_) => Ok(link.to_owned()),
        }
    }

    pub async fn download(&self, link: &str) -> Result<Vec<u8>, Error> {
        match &self.backend {
            Backend::Api(c) => c.download(link).await,
            Backend::Community(c) => c.download(link).await.map_err(community_error),
        }
    }
}

fn community_error(error: cardigann::Error) -> Error {
    match error {
        cardigann::Error::Credentials => Error::Credentials,
        cardigann::Error::Unsupported => Error::Unsupported,
        cardigann::Error::Invalid => Error::Invalid,
        cardigann::Error::Unavailable => Error::Unavailable,
    }
}
