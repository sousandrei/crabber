use serde::Deserialize;
use uuid::Uuid;

use super::{Catalog, Id};

#[derive(Debug)]
pub struct Entry {
    pub id: Id,
    pub extras: super::Extras,
    pub title: String,
    pub overview: Option<String>,
    pub year: Option<i32>,
    pub release_date: Option<String>,
    pub release_date_utc: Option<String>,
    pub duration_minutes: Option<u32>,
    pub images: Vec<Image>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Image {
    pub cover_type: String,
    pub url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Record {
    item_type: Option<ItemType>,
    #[serde(flatten)]
    extras: super::Extras,
    foreign_ids: Option<ForeignIds>,
    deleted: Option<bool>,
    title: Option<String>,
    overview: Option<String>,
    year: Option<i32>,
    release_date: Option<String>,
    release_date_utc: Option<String>,
    duration: Option<u32>,
    images: Option<Vec<Image>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ForeignIds {
    tpdb_id: Option<String>,
    stash_id: Option<String>,
}

// Search uses names, while detail responses can use the numeric enum.
#[derive(Deserialize)]
#[serde(untagged)]
enum ItemType {
    Name(String),
    Number(u32),
}

impl Record {
    pub(super) fn identity(&self) -> Option<Id> {
        let ids = self.foreign_ids.as_ref()?;
        let parse = |value: &Option<String>| {
            Uuid::parse_str(value.as_deref()?)
                .ok()
                .filter(|id| !id.is_nil())
        };
        match self.item_type.as_ref()? {
            ItemType::Number(0) => parse(&ids.tpdb_id).map(Id::Movie),
            ItemType::Number(1) => parse(&ids.stash_id).map(Id::Scene),
            ItemType::Name(name) if name == "Movie" => parse(&ids.tpdb_id).map(Id::Movie),
            ItemType::Name(name) if name == "Scene" => parse(&ids.stash_id).map(Id::Scene),
            _ => None,
        }
    }

    pub(super) fn entry(self, catalog: Catalog) -> Option<Entry> {
        let id = self.identity()?;
        if id.catalog() != catalog || self.deleted == Some(true) {
            return None;
        }

        Some(Entry {
            extras: self.extras,
            id,
            title: self.title.filter(|title| !title.trim().is_empty())?,
            overview: self.overview,
            year: self.year,
            release_date: self.release_date,
            release_date_utc: self.release_date_utc,
            duration_minutes: self.duration,
            images: self.images.unwrap_or_default(),
        })
    }
}
