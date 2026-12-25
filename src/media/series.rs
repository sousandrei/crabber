use std::collections::BTreeMap;

use super::Title;

/// Official numbering belongs to the relationships, not the titles.
#[derive(Debug)]
pub struct Series {
    pub title: Title,
    pub seasons: BTreeMap<u32, Season>,
}

#[derive(Debug)]
pub struct Season {
    pub title: Title,
    pub episodes: Vec<(u32, Title)>,
}
