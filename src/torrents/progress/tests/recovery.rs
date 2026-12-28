use super::{baseline, clock::Clock};

fn progress() -> qbittorrent::Progress {
    let changes: qbittorrent::Changes = serde_json::from_value(baseline()).unwrap();
    changes.resolve("a", None).unwrap().unwrap()
}

#[test]
fn only_active_samples_count_and_real_progress_clears_the_retry() {
    let mut p = progress();
    let mut clock = Clock::default();
    for minute in 0..120 {
        clock.observe(&p, minute * 60);
    }
    assert!(!clock.due(&p));

    for state in [
        "stoppedDL",
        "queuedDL",
        "checkingDL",
        "error",
        "missingFiles",
    ] {
        p.torrent.state = state.into();
        clock.observe(&p, 7200);
        assert!(!clock.due(&p));
    }
    p.torrent.state = "stalledDL".into();
    clock.observe(&p, 8000);
    clock.suspend();
    clock.observe(&p, 8050);
    assert!(!clock.due(&p));

    let mut clock = Clock::restore(clock.checkpoint());
    clock.observe(&p, 9000);
    assert!(!clock.due(&p));
    clock.observe(&p, 9060);
    assert!(clock.due(&p));
    clock.recovered(&p);
    clock.suspend();
    assert!(!clock.expedite());
    clock.observe(&p, 9065);
    assert!(clock.expedite());
    assert!(!clock.expedite());
    assert!(clock.due(&p));
    p.amount_left -= 1;
    clock.observe(&p, 9070);
    assert_eq!(clock.status(&p), (false, None));
    assert!(clock.checkpoint().is_none());
}

#[test]
fn grace_grows_near_completion_and_fallback_retries_are_capped() {
    for (fraction, threshold) in [(0.5, 135), (0.99, 1440)] {
        let mut p = progress();
        p.progress = fraction;
        let mut clock = Clock::default();
        for minute in 0..=threshold {
            clock.observe(&p, minute * 60);
            if minute == 120 {
                assert!(clock.due(&p));
                clock.recovered(&p);
            }
            assert_eq!(clock.status(&p).0, minute == threshold);
        }

        let mut now = threshold * 60;
        for hours in [2, 4, 8, 16, 24, 24] {
            let due = now + hours * 3600;
            assert_eq!(clock.status(&p), (true, Some(due)));
            while now < due {
                assert!(!clock.due(&p));
                now += 60;
                clock.observe(&p, now);
            }
            assert!(clock.due(&p));
            clock.recovered(&p);
        }
    }
}

#[test]
fn unknown_payload_size_during_metadata_fetch_is_not_completion() {
    let mut p = progress();
    p.torrent.state = "metaDL".into();
    p.amount_left = 0;
    let mut clock = Clock::default();
    for minute in 0..=5 {
        clock.observe(&p, minute * 60);
        assert_eq!(clock.due(&p), minute == 5);
    }
    p.torrent.state = "downloading".into();
    p.amount_left = 100;
    clock.observe(&p, 310);
    assert!(!clock.due(&p));
}

#[test]
fn sustained_missing_pieces_accelerate_recovery_until_availability_returns() {
    let mut p = progress();
    p.progress = 0.99;
    p.torrent.state = "stalledDL".into();
    p.availability = Some(0.99);
    p.seeds = Some(0);
    let mut clock = Clock::default();
    for minute in 0..=30 {
        clock.observe(&p, minute * 60);
        if minute == 10 {
            clock = Clock::restore(clock.checkpoint());
            clock.observe(&p, minute * 60);
        }
        assert_eq!(clock.due(&p), minute == 15);
        if minute == 15 {
            clock.recovered(&p);
        }
        assert_eq!(clock.status(&p).0, minute == 30);
    }
    p.availability = Some(1.0);
    clock.observe(&p, 1860);
    assert!(!clock.status(&p).0);
    assert_eq!(clock.replacement_at(&p), Some(86400));
    p.amount_left -= 1;
    clock.observe(&p, 1920);
    assert!(clock.checkpoint().is_none());
}

#[tokio::test]
async fn full_disk_suspends_recovery_until_active_samples_resume() -> anyhow::Result<()> {
    use super::{
        Arc, Database, MediaId, Scheduler, SchedulerMetrics, Tracker, state_with_transfer,
    };

    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let mut scheduler = Scheduler::new(
        db.clone(),
        SchedulerMetrics::register(&mut crate::metrics::registry()),
    );
    let ownership = scheduler.jobs("test");
    let tracker = Tracker::register(db, &mut scheduler, None, ownership);
    let mut state = state_with_transfer(MediaId::generate());
    let mut metadata = progress();
    metadata.torrent.state = "metaDL".into();
    metadata.amount_left = 0;
    state.transfers.get_mut("a").unwrap().progress = Some(metadata);
    tracker.observe_progress(&mut state, 0).await?;
    assert_eq!(state.transfers["a"].last_space, None);

    let mut p = progress();
    p.torrent.state = "stalledDL".into();
    let transfer = state.transfers.get_mut("a").unwrap();
    transfer.progress = Some(p.clone());
    for minute in 0..120 {
        transfer.clock.observe(&p, minute * 60);
    }

    state.disk_full = true;
    tracker.observe_progress(&mut state, 7200).await?;
    assert!(!state.transfers["a"].clock.due(&p));
    state.disk_full = false;
    tracker.observe_progress(&mut state, 7260).await?;
    assert!(!state.transfers["a"].clock.due(&p));
    tracker.observe_progress(&mut state, 7320).await?;
    assert!(state.transfers["a"].clock.due(&p));
    Ok(())
}
