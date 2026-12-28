use serde::{Deserialize, Serialize};

use crate::{
    media::{Audience, TitleId},
    providers::Mode,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Source {
    Tmdb,
    Radarr,
    Skyhook,
    AniList,
    WhisparrMovies,
    WhisparrScenes,
}

impl Source {
    pub(super) fn available(mode: Mode) -> &'static [Self] {
        match mode {
            Mode::General => &[Self::Radarr, Self::Skyhook, Self::AniList],
            Mode::Adult => &[Self::WhisparrMovies, Self::WhisparrScenes, Self::AniList],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) enum Action {
    Search(String),
    Trending,
    Homepage(tmdb::Feed),
    AnimeFeed { upcoming: bool },
    Details(TitleId, String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Request {
    pub mode: Mode,
    pub source: Source,
    pub action: Action,
}

impl Request {
    pub fn fresh(&self, saved: i64, now: i64) -> bool {
        let seconds = match self.action {
            Action::Search(_) => 30 * 60,
            Action::AnimeFeed { .. } | Action::Trending | Action::Homepage(_) => 6 * 3600,
            Action::Details(..) => 24 * 3600,
        };
        (0..seconds).contains(&now.saturating_sub(saved))
    }
}

pub(super) fn audience(mode: Mode) -> Audience {
    match mode {
        Mode::General => Audience::General,
        Mode::Adult => Audience::Adult,
    }
}
