use time::Date;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Audience {
    General,
    Adult,
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReleaseDates {
    pub theatrical: Option<Date>,
    pub digital: Option<Date>,
    pub physical: Option<Date>,
    pub aired: Option<Date>,
}

#[derive(Clone, Debug, Default, PartialEq)]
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
    #[must_use]
    pub fn display_title(&self) -> &str {
        self.original_title
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&self.title)
    }
}
