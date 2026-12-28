use super::api::{CastMember, GetTitleExtrasResponse as Details, SourceRating};
use crate::discovery::Extras;

fn actor(name: String, character: Option<String>, portrait: Option<String>) -> CastMember {
    let portrait = portrait
        .filter(|url| {
            url.starts_with("https://image.tmdb.org/t/p/")
                || url.starts_with("https://artworks.thetvdb.com/")
        })
        .unwrap_or_default();
    CastMember {
        name,
        character: character.unwrap_or_default(),
        portrait,
        ..Default::default()
    }
}

fn score(source: &str, value: f64, votes: Option<u32>) -> SourceRating {
    SourceRating {
        source: source.into(),
        value,
        votes: votes.unwrap_or_default(),
        ..Default::default()
    }
}

pub(super) fn convert(data: Extras) -> Details {
    match data {
        Extras::Whisparr(data) => Details {
            studio: data.studio().unwrap_or_default().into(),
            tags: data.tags().map(str::to_owned).collect(),
            cast: data
                .cast()
                .take(8)
                .map(|(name, role)| actor(name.into(), role.map(str::to_owned), None))
                .collect(),
            ratings: data
                .scores()
                .map(|(source, value, votes)| score(source, value, votes))
                .collect(),
            filmmaker: data.directors.unwrap_or_default().join(", "),
            genres: data.genres.unwrap_or_default(),
            ..Default::default()
        },
        Extras::Anime(data) => {
            let mut names = std::collections::HashSet::new();
            Details {
                studio: data.studios().collect::<Vec<_>>().join(", "),
                filmmaker: data.directors().collect::<Vec<_>>().join(", "),
                tags: data.tags().map(str::to_owned).collect(),
                cast: data
                    .cast()
                    .filter(|name| names.insert(*name))
                    .take(8)
                    .map(|name| actor(name.into(), None, None))
                    .collect(),
                ratings: data
                    .average_score
                    .filter(|v| (1..=100).contains(v))
                    .map(|v| score("AniList", f64::from(v) / 10.0, None))
                    .into_iter()
                    .collect(),
                genres: data.genres,
                ..Default::default()
            }
        }
        Extras::Movie(movie) => film(*movie),
        Extras::Series(show, extra) => series(*show, extra),
    }
}

fn film(movie: radarr::extras::Extras) -> Details {
    let mut details = Details {
        genres: movie.genres.unwrap_or_default(),
        imdb_id: movie.imdb_id.unwrap_or_default(),
        tmdb_id: movie.tmdb_id.get(),
        trailer_id: movie.youtube_trailer_id.unwrap_or_default(),
        certification: movie
            .certifications
            .unwrap_or_default()
            .into_iter()
            .find(|c| c.country == "US")
            .map_or_else(String::new, |c| c.certification),
        ..Default::default()
    };

    if let Some(credits) = movie.credits {
        details.filmmaker = credits
            .crew
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.job.as_deref() == Some("Director"))
            .map(|p| p.name)
            .collect::<Vec<_>>()
            .join(", ");
        let mut cast = credits.cast.unwrap_or_default();
        cast.sort_by_key(|p| p.order.unwrap_or(i32::MAX));
        details.cast = cast
            .into_iter()
            .take(8)
            .map(|p| {
                actor(
                    p.name,
                    p.character,
                    p.images
                        .unwrap_or_default()
                        .into_iter()
                        .next()
                        .map(|img| img.url),
                )
            })
            .collect();
    }

    let ratings = movie.movie_ratings.unwrap_or_default();
    for (key, label) in [
        ("Imdb", "IMDb"),
        ("RottenTomatoes", "Rotten Tomatoes"),
        ("Metacritic", "Metacritic"),
        ("Tmdb", "TMDB"),
        ("Trakt", "Trakt"),
    ] {
        if let Some(Some(r)) = ratings.get(key)
            && let Some(value) = r.value
            && value > 0.0
        {
            details.ratings.push(score(label, value, r.count));
        }
    }
    details
}

fn series(show: skyhook::Show, extra: Option<tmdb::series::Series>) -> Details {
    let mut details = Details {
        genres: show.genres,
        certification: show.content_rating.unwrap_or_default(),
        status: show.status.unwrap_or_default(),
        network: show.original_network.or(show.network).unwrap_or_default(),
        country: show.original_country.unwrap_or_default(),
        imdb_id: show.imdb_id.unwrap_or_default(),
        tmdb_id: show.tmdb_id.unwrap_or_default(),
        cast: show
            .actors
            .unwrap_or_default()
            .into_iter()
            .take(8)
            .map(|p| actor(p.name, p.character, p.image))
            .collect(),
        ..Default::default()
    };

    let today = time::OffsetDateTime::now_utc().date().to_string();
    if let Some((date, episode)) = show
        .episodes
        .iter()
        .filter(|e| e.season_number > 0)
        .filter_map(|e| Some((e.air_date.as_ref()?, e)))
        .filter(|(date, _)| *date >= &today)
        .min_by_key(|(date, _)| *date)
    {
        details.next_episode = format!("S{}E{}", episode.season_number, episode.episode_number);
        details.next_date.clone_from(date);
    }

    if let Some(r) = show.rating
        && r.value > 0.0
    {
        details.ratings.push(score("Skyhook", r.value, r.count));
    }
    if let Some(extra) = extra {
        details.filmmaker = extra
            .created_by
            .into_iter()
            .map(|p| p.name)
            .collect::<Vec<_>>()
            .join(", ");
        if let Some(value) = extra.vote_average
            && value > 0.0
        {
            details.ratings.push(score("TMDB", value, extra.vote_count));
        }
        if let Some(videos) = extra.videos
            && let Some(v) = videos
                .results
                .into_iter()
                .find(|v| v.official && v.site == "YouTube" && v.kind == "Trailer")
        {
            details.trailer_id = v.key;
        }
    }
    details
}
