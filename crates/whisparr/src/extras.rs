use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Extras {
    pub genres: Option<Vec<String>>,
    pub directors: Option<Vec<String>>,
    studio: Option<Studio>,
    tags: Option<Vec<Named>>,
    credits: Option<Vec<Credit>>,
    ratings: Option<BTreeMap<String, Option<Rating>>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Studio {
    title: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Named {
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Credit {
    person_name: Option<String>,
    character: Option<String>,
    performer: Option<Named>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Rating {
    value: Option<f64>,
    count: Option<u32>,
}

fn present(value: &str) -> bool {
    !value.trim().is_empty()
}

impl Extras {
    #[must_use]
    pub fn studio(&self) -> Option<&str> {
        self.studio
            .as_ref()?
            .title
            .as_deref()
            .filter(|s| present(s))
    }

    pub fn tags(&self) -> impl Iterator<Item = &str> {
        self.tags
            .iter()
            .flatten()
            .filter_map(|t| t.name.as_deref())
            .filter(|s| present(s))
    }

    pub fn cast(&self) -> impl Iterator<Item = (&str, Option<&str>)> {
        self.credits.iter().flatten().filter_map(|c| {
            let name = c
                .person_name
                .as_deref()
                .filter(|s| present(s))
                .or_else(|| c.performer.as_ref()?.name.as_deref().filter(|s| present(s)))?;
            Some((name, c.character.as_deref().filter(|s| present(s))))
        })
    }

    pub fn scores(&self) -> impl Iterator<Item = (&'static str, f64, Option<u32>)> {
        [
            ("Imdb", "IMDb", 10.0),
            ("Tmdb", "TMDB", 10.0),
            ("Metacritic", "Metacritic", 100.0),
            ("RottenTomatoes", "Rotten Tomatoes", 100.0),
        ]
        .into_iter()
        .filter_map(|(key, label, max)| {
            let rating = self.ratings.as_ref()?.get(key)?.as_ref()?;
            let value = rating.value?;
            (value > 0.0 && value <= max && rating.count != Some(0)).then_some((
                label,
                value,
                rating.count,
            ))
        })
    }
}
