use super::{Client, Error, Image};
use serde::Deserialize;
use std::{collections::BTreeMap, num::NonZeroU32};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Extras {
    pub tmdb_id: NonZeroU32,
    pub imdb_id: Option<String>,
    pub genres: Option<Vec<String>>,
    pub certifications: Option<Vec<Certificate>>,
    pub credits: Option<Credits>,
    pub movie_ratings: Option<BTreeMap<String, Option<Score>>>,
    pub youtube_trailer_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Certificate {
    pub country: String,
    pub certification: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Score {
    pub value: Option<f64>,
    pub count: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Credits {
    pub cast: Option<Vec<Person>>,
    pub crew: Option<Vec<Person>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Person {
    pub name: String,
    pub character: Option<String>,
    pub job: Option<String>,
    pub images: Option<Vec<Image>>,
    pub order: Option<i32>,
}

impl Client {
    /// # Errors
    /// Returns transport, decoding or movie identity errors.
    pub async fn extras(&self, id: NonZeroU32) -> Result<Extras, Error> {
        let data: Extras = self.0.get_json(&format!("movie/{id}"), &()).await?;
        if data.tmdb_id != id {
            return Err(Error::MismatchedMovie);
        }
        Ok(data)
    }
}
