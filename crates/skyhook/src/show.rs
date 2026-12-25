use std::num::NonZeroU32;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Show {
    pub tvdb_id: NonZeroU32,
    pub tmdb_id: Option<u32>,
    pub tv_maze_id: Option<u32>,
    pub imdb_id: Option<String>,
    #[serde(default)]
    pub ani_list_ids: Vec<u32>,
    #[serde(default)]
    pub mal_ids: Vec<u32>,
    #[serde(default)]
    pub anidb_ids: Vec<u32>,
    pub title: Option<String>,
    pub original_title: Option<String>,
    pub original_language: Option<String>,
    pub overview: Option<String>,
    pub first_aired: Option<String>,
    pub runtime: Option<u32>,
    pub rating: Option<Rating>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub images: Vec<Image>,
    #[serde(default)]
    pub seasons: Vec<Season>,
    #[serde(default)]
    pub episodes: Vec<Episode>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Season {
    pub season_number: u32,
    pub year: Option<i32>,
    #[serde(default)]
    pub images: Vec<Image>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Episode {
    pub tvdb_id: NonZeroU32,
    pub tvdb_show_id: Option<NonZeroU32>,
    pub season_number: u32,
    pub episode_number: u32,
    pub title: Option<String>,
    pub overview: Option<String>,
    pub air_date: Option<String>,
    pub runtime: Option<u32>,
    pub rating: Option<Rating>,
    pub image: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    pub cover_type: String,
    pub url: String,
}

#[derive(Debug, Deserialize)]
pub struct Rating {
    pub count: Option<u32>,
    pub value: f64,
}
