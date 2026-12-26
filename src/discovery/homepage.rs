use futures_util::future::try_join_all;
use tmdb::Feed;

use super::{Action, Discovery, Error, Page, Request, Source};
use crate::providers::Mode;

impl Discovery {
    pub(crate) async fn homepage(&self, mode: Mode) -> Result<Vec<(Feed, Page)>, Error> {
        self.cache.authorize(mode)?;
        if mode == Mode::Adult {
            return Ok(Vec::new());
        }
        if !self.tmdb_enabled {
            return Ok(vec![(
                Feed::TrendingMovies,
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
            Ok((feed, page))
        }))
        .await
    }
}
