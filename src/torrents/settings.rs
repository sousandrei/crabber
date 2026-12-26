use qbittorrent::{Client, Credentials, Seeding};
use serde::{Deserialize, Deserializer, de};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    #[serde(deserialize_with = "crate::configuration::text")]
    url: String,
    pub(crate) paths: Option<Mapping>,
    #[serde(default, deserialize_with = "optional_text")]
    key: Option<String>,
    #[serde(default, deserialize_with = "optional_text")]
    username: Option<String>,
    #[serde(default, deserialize_with = "optional_text")]
    password: Option<String>,
    #[serde(default, deserialize_with = "seeding")]
    pub(crate) seeding: Seeding,
}

// Keep YAML numbers strict while allowing string values from the environment.
#[derive(Deserialize)]
#[serde(untagged)]
enum Number<T> {
    Numeric(T),
    Text(String),
}

impl<T: std::str::FromStr> Number<T> {
    fn parse<E: de::Error>(self) -> Result<T, E> {
        match self {
            Self::Numeric(value) => Ok(value),
            Self::Text(value) => value
                .parse()
                .map_err(|_| E::custom("invalid seeding limit")),
        }
    }
}

fn seeding<'de, D: Deserializer<'de>>(input: D) -> Result<Seeding, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Limits {
        ratio: Option<Number<f64>>,
        minutes: Option<Number<i32>>,
        inactive: Option<Number<i32>>,
    }

    let limits = Limits::deserialize(input)?;
    Seeding::new(
        limits.ratio.map(Number::parse).transpose()?,
        limits.minutes.map(Number::parse).transpose()?,
        limits.inactive.map(Number::parse).transpose()?,
    )
    .map_err(de::Error::custom)
}

fn optional_text<'de, D: Deserializer<'de>>(input: D) -> Result<Option<String>, D::Error> {
    let value = crate::configuration::text(input)?;
    if value.trim().is_empty() {
        return Err(de::Error::custom("empty qBittorrent credential"));
    }
    Ok(Some(value))
}

impl Settings {
    pub(crate) async fn validate(
        mut self,
        root: &str,
        metrics: &crabber_http::Metrics,
    ) -> Result<(), super::Error> {
        let paths = super::ownership::paths::Roots::new(self.paths.take())?;
        self.client(metrics)?.validate(paths.remote(root)?).await?;
        Ok(())
    }

    pub(crate) fn client(
        self,
        metrics: &crabber_http::Metrics,
    ) -> Result<Client, qbittorrent::Error> {
        let credentials = match (self.key, self.username, self.password) {
            (Some(key), None, None) => Credentials::ApiKey(key),
            (None, Some(username), Some(password)) => Credentials::Password { username, password },
            _ => return Err(qbittorrent::Error::Credentials),
        };
        Ok(Client::new(&self.url, credentials, metrics)?.with_seeding(self.seeding))
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mapping {
    pub local: String,
    pub remote: String,
}
