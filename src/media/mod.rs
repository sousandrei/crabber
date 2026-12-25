//! Provider-independent catalog types. Membership and selection are separate.
mod identity;
mod membership;
mod metadata;
mod resolution;
mod series;

pub use resolution::Resolution;
pub(crate) use resolution::{Candidate, resolve};

use std::collections::BTreeSet;

pub(crate) use identity::parse_uuid;
pub use identity::{CollectionId, ExternalId, InvalidId, MediaId, TitleId};
pub use membership::{InvalidMembership, Membership};
pub use metadata::{Audience, Metadata, ReleaseDates};
pub use series::{Season, Series};

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum MediaKind {
    Movie,
    Episode,
    Special,
    Scene,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CollectionKind {
    Series,
    Season,
    MovieFranchise,
    Specials,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Item {
    Media(MediaId, MediaKind),
    Collection(CollectionId, CollectionKind),
}

impl Item {
    #[must_use]
    pub fn id(self) -> TitleId {
        match self {
            Self::Media(id, _) => TitleId::Media(id),
            Self::Collection(id, _) => TitleId::Collection(id),
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Title {
    pub item: Item,
    pub audience: Audience,
    pub anime: bool,
    pub metadata: Metadata,
    pub external_ids: BTreeSet<ExternalId>,
}
