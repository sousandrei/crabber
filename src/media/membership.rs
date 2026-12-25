use super::{CollectionId, CollectionKind, Item, MediaKind, TitleId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Membership {
    pub parent: CollectionId,
    pub member: TitleId,
    pub position: Option<u32>,
}

#[derive(Debug, thiserror::Error)]
#[error("invalid collection membership")]
pub struct InvalidMembership;

impl Membership {
    /// Only a series can nest a collection, and only terminal groups can be nested.
    /// This keeps the supported relationships acyclic by construction.
    ///
    /// # Errors
    /// Rejects self-membership and unsupported parent or child kinds.
    pub fn new(
        parent: Item,
        child: Item,
        position: Option<u32>,
    ) -> Result<Self, InvalidMembership> {
        let Item::Collection(id, kind) = parent else {
            return Err(InvalidMembership);
        };

        let allowed = match kind {
            CollectionKind::Series => matches!(
                child,
                Item::Media(..)
                    | Item::Collection(_, CollectionKind::Season | CollectionKind::Specials)
            ),
            CollectionKind::Season => matches!(
                child,
                Item::Media(
                    _,
                    MediaKind::Episode | MediaKind::Special | MediaKind::Scene
                )
            ),
            CollectionKind::MovieFranchise => matches!(child, Item::Media(_, MediaKind::Movie)),
            CollectionKind::Specials => matches!(child, Item::Media(..)),
        };
        if !allowed || parent.id() == child.id() {
            return Err(InvalidMembership);
        }

        Ok(Self {
            parent: id,
            member: child.id(),
            position,
        })
    }
}

#[test]
fn supported_hierarchies_cannot_cycle() {
    use super::MediaId;

    let series = Item::Collection(CollectionId::generate(), CollectionKind::Series);
    let season = Item::Collection(CollectionId::generate(), CollectionKind::Season);
    let episode = Item::Media(MediaId::generate(), MediaKind::Episode);
    let franchise = Item::Collection(CollectionId::generate(), CollectionKind::MovieFranchise);
    let movie = Item::Media(MediaId::generate(), MediaKind::Movie);

    for (parent, child) in [
        (series, season),
        (season, episode),
        (series, episode),
        (franchise, movie),
    ] {
        assert!(Membership::new(parent, child, Some(1)).is_ok());
        assert!(Membership::new(child, parent, None).is_err());
    }
    assert!(Membership::new(franchise, episode, None).is_err());
    assert!(Membership::new(series, series, None).is_err());
}
