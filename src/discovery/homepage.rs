use futures_util::future::try_join_all;
use tmdb::Feed;

use super::{Action, Discovery, Error, Page, Request, Source};
use crate::providers::Mode;

pub(crate) enum Row {
    General(Feed),
    TrendingAnime,
    UpcomingAnime,
}

impl Discovery {
    pub(crate) async fn homepage(&self, mode: Mode) -> Result<Vec<(Row, Page)>, Error> {
        self.cache.authorize(mode)?;
        if mode == Mode::Adult {
            return try_join_all([false, true].map(|upcoming| async move {
                let request = Request {
                    mode,
                    source: Source::AniList,
                    action: Action::AnimeFeed { upcoming },
                };
                let row = if upcoming {
                    Row::UpcomingAnime
                } else {
                    Row::TrendingAnime
                };
                Ok((row, self.load(mode, vec![request]).await?))
            }))
            .await;
        }
        if !self.tmdb_enabled {
            return Ok(vec![(
                Row::General(Feed::TrendingMovies),
                self.trending_movies(mode).await?,
            )]);
        }

        let feeds = [
            Feed::TrendingMovies,
            Feed::TrendingSeries,
            Feed::UpcomingMovies,
            Feed::UpcomingSeries,
        ];
        try_join_all(feeds.into_iter().map(|feed| async move {
            let request = Request {
                mode,
                source: Source::Tmdb,
                action: Action::Homepage(feed),
            };
            let mut page = self.load(mode, vec![request]).await?;
            if feed == Feed::TrendingMovies && !page.unavailable.is_empty() {
                page = self.trending_movies(mode).await?;
                page.unavailable.push(Source::Tmdb);
            }
            Ok((Row::General(feed), page))
        }))
        .await
    }
}
