use super::Client;
use serde::Deserialize;
use std::num::NonZeroU32;

#[derive(Deserialize)]
pub struct Series {
    pub id: NonZeroU32,
    pub adult: bool,
    pub created_by: Vec<Creator>,
    pub videos: Option<Videos>,
    pub vote_average: Option<f64>,
    pub vote_count: Option<u32>,
}

#[derive(Deserialize)]
pub struct Creator {
    pub name: String,
}

#[derive(Deserialize)]
pub struct Videos {
    pub results: Vec<Video>,
}

#[derive(Deserialize)]
pub struct Video {
    pub key: String,
    pub site: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub official: bool,
}

impl Client {
    /// # Errors
    /// Returns transport or response decoding errors.
    pub async fn series(&self, id: NonZeroU32) -> Result<Option<Series>, crabber_http::Error> {
        let result: Series = self
            .http
            .get_json(
                &format!("tv/{id}"),
                &[
                    ("api_key", self.key.0.as_str()),
                    ("append_to_response", "videos"),
                ],
            )
            .await?;
        Ok((result.id == id && !result.adult).then_some(result))
    }
}
