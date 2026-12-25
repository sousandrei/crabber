use std::{fmt, str::FromStr};

use uuid::{Uuid, Variant, Version};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum InvalidId {
    #[error("expected a UUIDv7")]
    Uuid,
    #[error("external identifier system and value must be nonempty")]
    Empty,
}

pub(crate) fn parse_uuid(value: &str) -> Result<Uuid, InvalidId> {
    let id = Uuid::parse_str(value).map_err(|_| InvalidId::Uuid)?;
    if id.get_version() != Some(Version::SortRand) || id.get_variant() != Variant::RFC4122 {
        return Err(InvalidId::Uuid);
    }
    Ok(id)
}

macro_rules! title_id {
    ($name:ident) => {
        #[derive(
            Clone,
            Copy,
            Debug,
            PartialEq,
            Eq,
            Hash,
            PartialOrd,
            Ord,
            serde::Serialize,
            serde::Deserialize,
        )]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(Uuid);

        impl TryFrom<String> for $name {
            type Error = InvalidId;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                value.parse()
            }
        }

        impl From<$name> for String {
            fn from(id: $name) -> Self {
                id.to_string()
            }
        }

        impl $name {
            #[must_use]
            pub fn generate() -> Self {
                Self(Uuid::now_v7())
            }
        }

        impl FromStr for $name {
            type Err = InvalidId;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                parse_uuid(value).map(Self)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

title_id!(MediaId);
title_id!(CollectionId);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum TitleId {
    Media(MediaId),
    Collection(CollectionId),
}

impl fmt::Display for TitleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Media(id) => id.fmt(f),
            Self::Collection(id) => id.fmt(f),
        }
    }
}

/// A catalog key in its original identifier system, regardless of which client returned it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct ExternalId {
    system: String,
    value: String,
}

impl ExternalId {
    /// # Errors
    /// Rejects empty identifiers. Values are opaque and case-sensitive.
    pub fn new(system: &str, value: &str) -> Result<Self, InvalidId> {
        if system.trim().is_empty() || value.trim().is_empty() {
            return Err(InvalidId::Empty);
        }
        Ok(Self {
            system: system.trim().to_ascii_lowercase(),
            value: value.to_owned(),
        })
    }

    #[must_use]
    pub fn system(&self) -> &str {
        &self.system
    }

    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

#[test]
fn accepts_only_version_seven_ids() {
    let id = MediaId::generate();
    assert_eq!(id.to_string().parse(), Ok(id));
    assert!(
        "92a62b24-a18c-46c8-a439-941ed4fd318b"
            .parse::<CollectionId>()
            .is_err()
    );
    assert!(
        "00000000-0000-7000-0000-000000000000"
            .parse::<MediaId>()
            .is_err()
    );
}
