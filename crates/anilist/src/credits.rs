use super::{Client, Error};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Credits {
    id: NonZeroU32,
    is_adult: Option<bool>,
    pub average_score: Option<u8>,
    pub genres: Vec<String>,
    tags: Vec<Tag>,
    studios: Studios,
    staff: Edges<Staff>,
    characters: Edges<Character>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tag {
    name: String,
    is_media_spoiler: Option<bool>,
}

#[derive(Deserialize)]
struct Studios {
    nodes: Vec<Studio>,
}

#[derive(Deserialize)]
struct Studio {
    name: String,
}

#[derive(Deserialize)]
struct Edges<T> {
    edges: Vec<T>,
}

#[derive(Deserialize)]
struct Staff {
    role: String,
    node: Person,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Character {
    voice_actors: Option<Vec<Person>>,
}

#[derive(Deserialize)]
struct Person {
    name: Name,
}

#[derive(Deserialize)]
struct Name {
    full: Option<String>,
}

impl Credits {
    pub fn studios(&self) -> impl Iterator<Item = &str> {
        self.studios.nodes.iter().map(|s| s.name.as_str())
    }

    pub fn directors(&self) -> impl Iterator<Item = &str> {
        self.staff
            .edges
            .iter()
            .filter(|s| s.role == "Director")
            .filter_map(|s| s.node.name.full.as_deref())
    }

    pub fn cast(&self) -> impl Iterator<Item = &str> {
        self.characters
            .edges
            .iter()
            .filter_map(|c| c.voice_actors.as_ref())
            .flatten()
            .filter_map(|p| p.name.full.as_deref())
    }

    pub fn tags(&self) -> impl Iterator<Item = &str> {
        self.tags
            .iter()
            .filter(|t| t.is_media_spoiler != Some(true))
            .map(|t| t.name.as_str())
    }
}

impl Client {
    /// # Errors
    /// Returns transport, GraphQL or identity errors.
    pub async fn adult_credits(&self, id: NonZeroU32) -> Result<Credits, Error> {
        #[derive(Serialize)]
        struct Variables {
            id: NonZeroU32,
        }
        #[derive(Deserialize)]
        struct ResultData {
            media: Option<Credits>,
        }
        let result: ResultData = self
            .execute(include_str!("credits.graphql"), Variables { id })
            .await?;
        result
            .media
            .filter(|m| m.id == id && m.is_adult == Some(true))
            .ok_or(Error::MismatchedId)
    }
}
