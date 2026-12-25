use serde::Deserialize;
use std::num::NonZeroU32;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Movie {
    pub tmdb_id: NonZeroU32,
    pub imdb_id: Option<String>,
    pub title: Option<String>,
    pub original_title: Option<String>,
    pub original_language: Option<String>,
    pub overview: Option<String>,
    pub year: Option<i32>,
    /// Runtime in minutes.
    pub runtime: Option<u32>,
    pub softcore: Option<bool>,
    pub in_cinema: Option<String>,
    pub digital_release: Option<String>,
    pub physical_release: Option<String>,
    pub images: Option<Vec<Image>>,
    pub ratings: Option<Vec<Rating>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Image {
    pub cover_type: String,
    pub url: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Rating {
    pub origin: String,
    pub value: f64,
    pub count: Option<u32>,
}
