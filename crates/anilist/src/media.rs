use std::num::NonZeroU32;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Anime {
    pub id: NonZeroU32,
    pub id_mal: Option<NonZeroU32>,
    pub is_adult: Option<bool>,
    pub format: Option<Format>,
    pub title: Titles,
    pub episodes: Option<u32>,
    pub duration: Option<u32>,
    pub start_date: Option<StartDate>,
    pub description: Option<String>,
    pub average_score: Option<u8>,
    pub cover_image: Option<Cover>,
    pub banner_image: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Format {
    Tv,
    TvShort,
    Movie,
    Special,
    Ova,
    Ona,
    Music,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Deserialize)]
pub struct Titles {
    pub native: Option<String>,
    pub romaji: Option<String>,
    pub english: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct StartDate {
    pub year: Option<i32>,
    pub month: Option<u8>,
    pub day: Option<u8>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cover {
    pub extra_large: Option<String>,
    pub large: Option<String>,
}
