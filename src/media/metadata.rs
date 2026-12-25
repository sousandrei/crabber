use time::Date;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Audience {
    General,
    Adult,
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ReleaseDates {
    pub theatrical: Option<Date>,
    pub digital: Option<Date>,
    pub physical: Option<Date>,
    pub aired: Option<Date>,
    /// Release date when the source does not identify a distribution channel.
    pub released: Option<Date>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Metadata {
    pub title: String,
    pub original_title: Option<String>,
    pub original_language: Option<String>,
    pub synopsis: Option<String>,
    pub year: Option<i32>,
    pub runtime_seconds: Option<u32>,
    pub rating: Option<f64>,
    pub poster: Option<String>,
    pub background: Option<String>,
    pub releases: ReleaseDates,
}

impl Metadata {
    pub(crate) fn fill_missing(&mut self, other: Self) {
        self.original_title = self.original_title.take().or(other.original_title);
        self.original_language = self.original_language.take().or(other.original_language);
        self.synopsis = self.synopsis.take().or(other.synopsis);
        self.poster = self.poster.take().or(other.poster);
        self.background = self.background.take().or(other.background);
        self.year = self.year.or(other.year);
        self.runtime_seconds = self.runtime_seconds.or(other.runtime_seconds);
        self.rating = self.rating.or(other.rating);

        let dates = &mut self.releases;
        dates.theatrical = dates.theatrical.or(other.releases.theatrical);
        dates.digital = dates.digital.or(other.releases.digital);
        dates.physical = dates.physical.or(other.releases.physical);
        dates.aired = dates.aired.or(other.releases.aired);
        dates.released = dates.released.or(other.releases.released);
    }

    #[must_use]
    pub fn display_title(&self) -> &str {
        self.original_title
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&self.title)
    }
}
