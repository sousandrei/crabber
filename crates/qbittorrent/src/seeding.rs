use crate::{Client, Error};

/// Omitted fields inherit the lower layer, ultimately qBittorrent's own policy.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Seeding {
    ratio: Option<f64>,
    minutes: Option<i32>,
    inactive: Option<i32>,
}

impl Seeding {
    /// Both time limits are in minutes. Zero is an explicit limit.
    ///
    /// # Errors
    /// Rejects negative limits and non-finite ratios.
    pub fn new(
        ratio: Option<f64>,
        minutes: Option<i32>,
        inactive: Option<i32>,
    ) -> Result<Self, Error> {
        if ratio.is_some_and(|r| !r.is_finite() || r < 0.0)
            || minutes.is_some_and(|m| m < 0)
            || inactive.is_some_and(|m| m < 0)
        {
            return Err(Error::InvalidSeeding);
        }
        Ok(Self {
            ratio,
            minutes,
            inactive,
        })
    }

    pub(super) fn fields(self) -> [(&'static str, Option<String>); 3] {
        [
            ("ratioLimit", self.ratio.map(|r| r.to_string())),
            ("seedingTimeLimit", self.minutes.map(|m| m.to_string())),
            (
                "inactiveSeedingTimeLimit",
                self.inactive.map(|m| m.to_string()),
            ),
        ]
    }
}

impl Client {
    /// Overlay only specified limits for subsequent adds through this client.
    /// Clones share authentication, never changes to the seeding policy.
    #[must_use]
    pub fn with_seeding(mut self, limits: Seeding) -> Self {
        self.seeding = Seeding {
            ratio: limits.ratio.or(self.seeding.ratio),
            minutes: limits.minutes.or(self.seeding.minutes),
            inactive: limits.inactive.or(self.seeding.inactive),
        };
        self
    }
}
