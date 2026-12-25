use std::{sync::Mutex, time::Duration};

use tokio::{
    sync::{Semaphore, SemaphorePermit},
    time::{Instant, sleep},
};

use crate::{Error, Limits};

pub(super) struct Gate {
    slots: Semaphore,
    admission: Semaphore,
    spacing: Duration,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    last_start: Option<Instant>,
    outage: Option<Outage>,
}

struct Outage {
    since: Instant,
    delay: Duration,
    failures: u32,
}

impl Outage {
    fn remaining(&self) -> Duration {
        self.delay.saturating_sub(self.since.elapsed())
    }
}

pub(super) struct Permit<'a> {
    gate: &'a Gate,
    _slot: SemaphorePermit<'a>,
    probe: Option<SemaphorePermit<'a>>,
}

impl Gate {
    pub(super) fn new(limits: Limits) -> Self {
        Self {
            slots: Semaphore::new(usize::from(limits.concurrency.get())),
            admission: Semaphore::new(1),
            spacing: limits.spacing,
            state: Mutex::default(),
        }
    }

    pub(super) fn can_retry_before(&self, deadline: Instant) -> bool {
        let state = self.state.lock().unwrap();
        state.wait(self.spacing) < deadline.saturating_duration_since(Instant::now())
    }

    pub(super) async fn enter(&self) -> Permit<'_> {
        let slot = self.slots.acquire().await.unwrap();
        let turn = self.admission.acquire().await.unwrap();

        loop {
            let wait = {
                let mut state = self.state.lock().unwrap();
                let wait = state.wait(self.spacing);
                if wait.is_zero() {
                    state.last_start = Some(Instant::now());
                    // Only the first request after a failure holds admission until it
                    // finishes. Cancellation drops both permits and lets another probe run.
                    return Permit {
                        gate: self,
                        _slot: slot,
                        probe: state.outage.is_some().then_some(turn),
                    };
                }
                wait
            };
            sleep(wait).await;
        }
    }
}

impl State {
    fn wait(&self, spacing: Duration) -> Duration {
        let pace = self.last_start.map_or(Duration::ZERO, |start| {
            spacing.saturating_sub(start.elapsed())
        });
        pace.max(
            self.outage
                .as_ref()
                .map_or(Duration::ZERO, Outage::remaining),
        )
    }
}

impl Permit<'_> {
    pub(super) fn finish(self, error: Option<&Error>) {
        let mut state = self.gate.state.lock().unwrap();
        let Some(error) = error.filter(|err| err.is_transient()) else {
            if self.probe.is_some() {
                state.outage = None;
            }
            return;
        };

        let delay = match error {
            Error::Status {
                retry_after: Some(delay),
                ..
            } => *delay,
            _ => Duration::ZERO,
        };

        // Concurrent failures from the same wave count once. An older response
        // can extend a Retry-After window, but cannot shorten or reset it.
        if self.probe.is_none()
            && let Some(outage) = &mut state.outage
        {
            if delay > outage.remaining() {
                outage.since = Instant::now();
                outage.delay = delay;
            }
            return;
        }

        let failures = state
            .outage
            .as_ref()
            .map_or(1, |outage| outage.failures.saturating_add(1));
        state.outage = Some(Outage {
            since: Instant::now(),
            delay: backoff(failures).max(delay),
            failures,
        });
    }
}

fn backoff(failures: u32) -> Duration {
    let base = 5_000_u64 << (failures - 1).min(6);
    Duration::from_millis((base + fastrand::u64(0..=base / 5)).min(300_000))
}
