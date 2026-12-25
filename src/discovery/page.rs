use std::collections::BTreeSet;

use futures_util::future::join_all;

use super::{
    Discovery, Error, Source,
    cache::Hit,
    request::{Request, audience},
};
use crate::{
    media::Title,
    providers::{Mode, ProviderResult},
};

#[derive(Debug, Default)]
pub struct Page {
    pub items: Vec<ProviderResult<Title>>,
    pub refreshing: Vec<Source>,
    pub unavailable: Vec<Source>,
}

impl Discovery {
    pub(super) async fn load(&self, mode: Mode, requests: Vec<Request>) -> Result<Page, Error> {
        let snapshots = join_all(requests.into_iter().map(|req| async move {
            let scope = serde_json::to_string(&req)?;
            let cached = self.cache.read(&req, &scope).await?;
            Ok::<_, Error>((req, scope, cached))
        }))
        .await
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
        let warm = snapshots.iter().any(|(_, _, cached)| cached.is_some());

        // Preserve provider order even if the responses finish in a different order.
        let batches = join_all(
            snapshots
                .into_iter()
                .map(|(req, scope, cached)| async move {
                    let source = req.source;
                    if warm {
                        let refreshing = cached.as_ref().is_none_or(|snapshot| !snapshot.fresh);
                        if refreshing {
                            self.jobs.enqueue(&scope).await?;
                        }
                        let hits = cached.map_or_else(Vec::new, |snapshot| snapshot.hits);
                        Ok((source, refreshing, Some(hits)))
                    } else {
                        match self.cache.refresh(req, &scope).await {
                            Ok(hits) => Ok((source, false, Some(hits))),
                            Err(Error::Provider(_) | Error::Unavailable) => {
                                Ok((source, false, None))
                            }
                            Err(error) => Err(error),
                        }
                    }
                }),
        )
        .await;

        self.cache.authorize(mode)?;
        let mut page = Page::default();
        let mut ordered = Vec::new();
        let mut ids = BTreeSet::new();
        for batch in batches {
            let (source, refreshing, hits) = batch?;
            if refreshing {
                page.refreshing.push(source);
            }
            let Some(hits) = hits else {
                page.unavailable.push(source);
                continue;
            };
            for hit in hits {
                if let Hit::Stored(id) = hit
                    && !ids.insert(id)
                {
                    continue;
                }
                ordered.push(hit);
            }
        }

        let mut titles = self.cache.db.discovery_titles(&ids).await?;
        for hit in ordered {
            match hit {
                Hit::Stored(id) => {
                    if let Some(title) = titles.remove(&id)
                        && title.audience == audience(mode)
                    {
                        page.items.push(ProviderResult::Stored(title));
                    }
                }
                Hit::Ambiguous(title) if title.audience == audience(mode) => {
                    page.items.push(ProviderResult::Ambiguous(title));
                }
                Hit::Ambiguous(_) => {}
            }
        }
        Ok(page)
    }
}
