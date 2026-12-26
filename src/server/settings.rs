use std::{net::IpAddr, num::NonZeroU16};

use serde::{Deserialize, Deserializer, de};

use crate::configuration::text;

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Server {
    #[serde(deserialize_with = "host")]
    pub(crate) host: String,
    #[serde(deserialize_with = "port")]
    pub(crate) port: u16,
}

impl Default for Server {
    fn default() -> Self {
        Self {
            host: if cfg!(feature = "dev-auth") {
                "127.0.0.1"
            } else {
                "0.0.0.0"
            }
            .into(),
            port: 2722,
        }
    }
}

fn host<'de, D: Deserializer<'de>>(input: D) -> Result<String, D::Error> {
    let host = text(input)?;

    if !valid_host(&host) {
        return Err(de::Error::custom("expected an IP address or hostname"));
    }

    if cfg!(feature = "dev-auth")
        && host != "localhost"
        && !host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
    {
        return Err(de::Error::custom("dev-auth requires a loopback address"));
    }
    Ok(host)
}

fn port<'de, D: Deserializer<'de>>(input: D) -> Result<u16, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Port {
        Number(NonZeroU16),
        Text(String),
    }

    let invalid = || de::Error::custom("server.port must be an integer from 1 to 65535");
    let value = match Port::deserialize(input).map_err(|_| invalid())? {
        Port::Number(value) => value,
        Port::Text(value) => value.parse().map_err(|_| invalid())?,
    };

    Ok(value.get())
}

fn valid_host(host: &str) -> bool {
    if host.parse::<IpAddr>().is_ok() {
        return true;
    }

    let name = host.strip_suffix('.').unwrap_or(host);
    name.len() <= 253
        && name.bytes().any(|b| b.is_ascii_alphabetic())
        && name.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}
