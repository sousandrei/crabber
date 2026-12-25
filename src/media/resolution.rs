use std::collections::BTreeSet;

use super::{Audience, ExternalId, Item, Title, TitleId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Created(TitleId),
    Matched(TitleId),
    /// The caller keeps the incoming result separate. No mappings were changed.
    Ambiguous,
}

pub(crate) struct Candidate {
    pub item: Item,
    pub audience: Audience,
    pub ids: BTreeSet<ExternalId>,
}

impl Candidate {
    fn compatible(&self, incoming: &Title) -> bool {
        self.audience == incoming.audience
            && match (self.item, incoming.item) {
                (Item::Media(_, a), Item::Media(_, b)) => a == b,
                (Item::Collection(_, a), Item::Collection(_, b)) => a == b,
                _ => false,
            }
    }

    fn conflicts(&self, incoming: &Title) -> bool {
        incoming.external_ids.difference(&self.ids).any(|new| {
            let system = new.system();
            // Skyhook may list several anime links for one series, including
            // related films. Accept additional links only alongside an exact
            // match in that same system. A disjoint set still conflicts.
            if matches!(system, "anilist" | "mal" | "anidb")
                && matches!(
                    incoming.item,
                    Item::Collection(_, super::CollectionKind::Series)
                )
                && self
                    .ids
                    .intersection(&incoming.external_ids)
                    .any(|id| id.system() == system)
            {
                return false;
            }
            self.ids.iter().any(|known| known.system() == system)
        })
    }
}

/// Candidates are distinct catalog records sharing at least one exact mapping.
pub(crate) fn resolve(incoming: &Title, candidates: &[Candidate]) -> Resolution {
    let mut compatible = candidates.iter().filter(|c| c.compatible(incoming));
    let Some(candidate) = compatible.next() else {
        return Resolution::Created(incoming.item.id());
    };

    if compatible.next().is_some() || candidate.conflicts(incoming) {
        return Resolution::Ambiguous;
    }

    Resolution::Matched(candidate.item.id())
}
