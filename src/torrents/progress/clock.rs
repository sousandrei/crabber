use qbittorrent::Progress;

use crate::database::recovery::Checkpoint;

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
const GRACE: i64 = 15 * 60;

#[derive(Default)]
pub(super) struct Clock {
    current: Checkpoint,
    saved: Option<Checkpoint>,
    last_active: Option<i64>,
}

impl Clock {
    pub fn restore(saved: Option<Checkpoint>) -> Self {
        Self {
            current: saved.unwrap_or_default(),
            saved,
            ..Self::default()
        }
    }

    pub fn suspend(&mut self) {
        self.last_active = None;
    }

    pub fn observe(&mut self, p: &Progress, now: i64) {
        let remaining = i64::try_from(p.amount_left).unwrap_or(i64::MAX);
        if self.current.remaining != remaining {
            self.current = Checkpoint {
                remaining,
                ..Checkpoint::default()
            };
            self.suspend();
        }

        if !p.torrent.active_download() || (remaining == 0 && !p.torrent.fetching_metadata()) {
            self.suspend();
            return;
        }

        let scarce = p.torrent.state == "stalledDL"
            && p.availability
                .is_some_and(|copies| (0.0..1.0).contains(&copies))
            && p.seeds.unwrap_or(0) == 0;
        if !scarce {
            self.current.scarce_since = None;
        }

        if let Some(last) = self.last_active.replace(now) {
            // A missed poll or wall-clock jump cannot prove inactivity.
            let elapsed = now.saturating_sub(last);
            if (0..=65).contains(&elapsed) {
                self.current.idle_seconds = self.current.idle_seconds.saturating_add(elapsed);
            } else {
                self.current.scarce_since = None;
            }
        }
        if scarce {
            self.current
                .scarce_since
                .get_or_insert(self.current.idle_seconds);
        }
    }

    fn first_attempt(&self, p: &Progress) -> i64 {
        if p.torrent.fetching_metadata() {
            return 300;
        }
        self.current
            .scarce_since
            .map_or(2 * HOUR, |start| (start + GRACE).min(2 * HOUR))
    }

    fn threshold(&self, p: &Progress) -> i64 {
        let first = self
            .current
            .recovered_at
            .unwrap_or_else(|| self.first_attempt(p));
        let normal = replacement_time(
            if p.torrent.fetching_metadata() {
                first
            } else {
                first.max(2 * HOUR)
            },
            p,
        );
        self.current.scarce_since.map_or(normal, |start| {
            normal.min((start + 2 * GRACE).max(first + GRACE))
        })
    }

    pub fn replacement_at(&self, p: &Progress) -> Option<i64> {
        let last = self.last_active?;
        (p.torrent.state == "stalledDL" && !self.status(p).0)
            .then(|| last.saturating_add(self.threshold(p) - self.current.idle_seconds))
    }

    pub fn due(&self, p: &Progress) -> bool {
        self.last_active.is_some()
            && self.current.idle_seconds
                >= self
                    .current
                    .retry_at
                    .unwrap_or_else(|| self.first_attempt(p))
    }

    pub fn expedite(&mut self) -> bool {
        let c = &mut self.current;
        if self.last_active.is_none() || c.retry_at.is_some_and(|retry| retry <= c.idle_seconds) {
            return false;
        }
        c.retry_at = Some(c.idle_seconds);
        true
    }

    pub fn recovered(&mut self, p: &Progress) {
        self.current
            .recovered_at
            .get_or_insert(self.current.idle_seconds);
        let threshold = self.threshold(p);
        let c = &mut self.current;
        let delay = ((2 * HOUR) << c.attempts.min(4)).min(DAY);
        c.retry_at = Some(threshold.max(c.idle_seconds).saturating_add(delay));
        c.attempts = (c.attempts + 1).min(4);
    }

    pub fn status(&self, p: &Progress) -> (bool, Option<i64>) {
        let c = &self.current;
        let (Some(last), Some(_), Some(retry)) = (self.last_active, c.recovered_at, c.retry_at)
        else {
            return (false, None);
        };
        let needs_replacement = c.idle_seconds >= self.threshold(p);
        (
            needs_replacement,
            Some(last.saturating_add(retry - c.idle_seconds)),
        )
    }

    // Only checkpoint sustained inactivity, progress after a stall, and recovery attempts.
    pub fn checkpoint(&self) -> Option<Checkpoint> {
        let c = self.current;
        if c.idle_seconds < 60 && c.recovered_at.is_none() {
            None
        } else {
            Some(c)
        }
    }

    pub fn pending_write(&self) -> bool {
        match (self.saved, self.checkpoint()) {
            (Some(old), Some(new)) => {
                old.remaining != new.remaining
                    || old.scarce_since != new.scarce_since
                    || old.retry_at != new.retry_at
                    || new.idle_seconds - old.idle_seconds >= 60
            }
            (old, new) => old != new,
        }
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.checkpoint();
    }
}

fn replacement_time(first: i64, p: &Progress) -> i64 {
    // Stretch the grace period across the last 10%, reaching the ceiling at 99%.
    let base = first.saturating_add(GRACE).min(DAY);
    if p.progress >= 0.99 {
        return DAY;
    }
    let extra = ((p.progress - 0.90) / 0.09).clamp(0.0, 1.0);
    let window = time::Duration::seconds(DAY - base);
    base + (window * extra).whole_seconds()
}
