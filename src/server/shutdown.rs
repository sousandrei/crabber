use std::{io, time::Duration};

use anyhow::{Context, Result};
use tokio::{sync::oneshot, time};

use super::health::Readiness;

const GRACE_PERIOD: Duration = Duration::from_secs(10);

#[cfg(unix)]
pub(super) fn signal() -> io::Result<impl Future<Output = ()>> {
    use tokio::signal::unix::{SignalKind, signal};

    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;

    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
    })
}

#[cfg(windows)]
pub(super) fn signal() -> io::Result<impl Future<Output = ()>> {
    use tokio::signal::windows;

    let mut interrupt = windows::ctrl_c()?;
    let mut break_signal = windows::ctrl_break()?;
    let mut close = windows::ctrl_close()?;
    let mut shutdown = windows::ctrl_shutdown()?;
    let mut logoff = windows::ctrl_logoff()?;

    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = break_signal.recv() => {}
            _ = close.recv() => {}
            _ = shutdown.recv() => {}
            _ = logoff.recv() => {}
        }
    })
}

pub(super) async fn drain(
    readiness: &Readiness,
    stop: oneshot::Sender<()>,
    server: impl Future<Output = io::Result<()>>,
) -> Result<()> {
    readiness.set(false);
    let _ = stop.send(());

    tracing::info!("shutdown requested, draining HTTP connections");
    time::timeout(GRACE_PERIOD, server)
        .await
        .context("HTTP shutdown exceeded the 10-second deadline")?
        .context("HTTP server failed during shutdown")?;

    tracing::info!("HTTP shutdown complete");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn finishes_when_in_flight_work_completes() -> Result<()> {
        let readiness = Readiness::default();
        readiness.set(true);
        let (stop, stopping) = oneshot::channel();

        let server = async {
            stopping.await.unwrap();
            assert_eq!(
                readiness.status(),
                axum::http::StatusCode::SERVICE_UNAVAILABLE
            );
            time::sleep(Duration::from_secs(2)).await;
            Ok(())
        };

        let start = time::Instant::now();
        drain(&readiness, stop, server).await?;
        assert_eq!(start.elapsed(), Duration::from_secs(2));
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn stuck_work_cannot_extend_the_shutdown_deadline() {
        let readiness = Readiness::default();
        let (stop, _stopping) = oneshot::channel();
        let start = time::Instant::now();

        let error = drain(&readiness, stop, std::future::pending())
            .await
            .unwrap_err();

        assert!(error.is::<time::error::Elapsed>());
        assert_eq!(start.elapsed(), Duration::from_secs(10));
    }
}
