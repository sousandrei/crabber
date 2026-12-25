use std::{
    pin::Pin,
    task::{Context, Poll},
};

use axum::body::{Body, Bytes};
use http_body::{Body as HttpBody, Frame, SizeHint};
use prometheus_client::metrics::{gauge::Gauge, histogram::Histogram};

// Keep the guard across the handler and response body, including cancellation.
pub(super) struct InFlight(Gauge);

impl InFlight {
    pub(super) fn start(gauge: Gauge) -> Self {
        gauge.inc();
        Self(gauge)
    }
}

impl Drop for InFlight {
    fn drop(&mut self) {
        self.0.dec();
    }
}

pub(super) fn measure(body: Body, size: Histogram, active: Option<InFlight>) -> Body {
    if body.is_end_stream() {
        size.observe(0.0);
        return body;
    }

    Body::new(MeasuredBody {
        inner: body,
        bytes: 0,
        size,
        _active: active,
    })
}

struct MeasuredBody {
    inner: Body,
    bytes: u64,
    size: Histogram,
    _active: Option<InFlight>,
}

impl HttpBody for MeasuredBody {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
        let frame = Pin::new(&mut self.inner).poll_frame(cx);

        if let Poll::Ready(Some(Ok(frame))) = &frame
            && let Some(data) = frame.data_ref()
        {
            self.bytes += data.len() as u64;
        }

        frame
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }
}

impl Drop for MeasuredBody {
    #[expect(
        clippy::cast_precision_loss,
        reason = "histograms store approximate byte counts as f64"
    )]
    fn drop(&mut self) {
        self.size.observe(self.bytes as f64);
    }
}
