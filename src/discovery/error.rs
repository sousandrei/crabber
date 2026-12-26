use crate::{
    CatalogError,
    providers::{anilist, radarr, skyhook, tmdb, whisparr},
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("expected a Crabber UUIDv7")]
    InvalidId,
    #[error("artwork cache IO failed")]
    Artwork(#[from] std::io::Error),
    #[error("artwork cache worker failed")]
    Worker(#[from] tokio::task::JoinError),
    #[error("artwork download failed")]
    Download(#[from] crabber_http::Error),
    #[error("adult browsing is disabled")]
    AdultDisabled,
    #[error("metadata unavailable for this source or identity")]
    Unavailable,
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error("cannot schedule metadata refresh")]
    Schedule(#[from] sqlx::Error),
    #[error("invalid cache record")]
    Encoding(#[from] serde_json::Error),
    #[error("invalid numeric provider ID")]
    Numeric(#[from] std::num::ParseIntError),
    #[error("invalid provider UUID")]
    Uuid(#[from] uuid::Error),
    #[error("metadata provider failed")]
    Provider(#[source] Box<dyn std::error::Error + Send + Sync>),
}

// A provider outage can yield partial results. A catalog failure must surface.
macro_rules! provider_error {
    ($source:ident) => {
        impl From<$source::Error> for Error {
            fn from(error: $source::Error) -> Self {
                match error {
                    $source::Error::Catalog(error) => Self::Catalog(error),
                    other => Self::Provider(Box::new(other)),
                }
            }
        }
    };
}

provider_error!(radarr);
provider_error!(skyhook);
provider_error!(tmdb);
provider_error!(anilist);
provider_error!(whisparr);
