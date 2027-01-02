//! Time limits on the two halves of a request that hyper does not time: a body that stops
//! arriving, and a response the client stops reading.
//!
//! hyper's header timer covers a request until its headers are in, and no further. After
//! that a client could send `Content-Length: 1000` and then nothing, or ask for a large
//! result and never read it, and hold its connection — one of the 512 — for ever, with one
//! valid token. The M10 review found both.
//!
//! Each limit is on *progress*: a body is cut off when no frame arrives within the idle
//! limit, and a slow reader is fine as long as it reads. A request body also has a total
//! deadline (#297): a client sending one byte just inside the idle limit would otherwise
//! hold its connection for as long as the whole body takes, and a few hundred of them hold
//! every slot. The deadline covers the arrival of the request body only; a tool call that
//! runs for minutes is unaffected, because the server works after the body is in.

use std::future::Future as _;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use hyper::body::{Body, Frame, SizeHint};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::time::{Instant, Sleep};

/// A request body that fails when no frame arrives within `limit` of the last, or when it
/// has not arrived whole within `total` of the start.
pub(crate) struct TimedBody<B> {
    inner: B,
    limit: Duration,
    deadline: Pin<Box<Sleep>>,
    total: Duration,
    total_deadline: Pin<Box<Sleep>>,
}

impl<B> TimedBody<B> {
    /// Wrap `inner`; the first frame must arrive within `limit` from now, and the whole
    /// body within `total`.
    pub(crate) fn new(inner: B, limit: Duration, total: Duration) -> Self {
        Self {
            inner,
            limit,
            deadline: Box::pin(tokio::time::sleep(limit)),
            total,
            total_deadline: Box::pin(tokio::time::sleep(total)),
        }
    }
}

/// Why a [`TimedBody`] gave up.
#[derive(Debug, thiserror::Error)]
pub(crate) enum BodyError {
    /// No frame within the limit.
    #[error("the request body stopped arriving: nothing for {0:?}")]
    Stalled(Duration),
    /// The body did not arrive whole within the total deadline.
    #[error("the request body did not arrive within {0:?}")]
    TooSlow(Duration),
    /// The body itself failed.
    #[error("the request body could not be read: {0}")]
    Inner(String),
}

impl<B> Body for TimedBody<B>
where
    B: Body + Unpin,
    B::Error: std::fmt::Display,
{
    type Data = B::Data;
    type Error = BodyError;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        let this = self.get_mut();
        match Pin::new(&mut this.inner).poll_frame(cx) {
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Ready(Some(result)) => {
                // Progress: the next frame gets the whole idle limit again, but never
                // more than the total deadline allows.
                this.deadline.as_mut().reset(Instant::now() + this.limit);
                if this.total_deadline.is_elapsed() {
                    return Poll::Ready(Some(Err(BodyError::TooSlow(this.total))));
                }
                Poll::Ready(Some(result.map_err(|e| BodyError::Inner(e.to_string()))))
            }
            Poll::Pending => {
                if this.total_deadline.as_mut().poll(cx).is_ready() {
                    return Poll::Ready(Some(Err(BodyError::TooSlow(this.total))));
                }
                match this.deadline.as_mut().poll(cx) {
                    Poll::Ready(()) => Poll::Ready(Some(Err(BodyError::Stalled(this.limit)))),
                    Poll::Pending => Poll::Pending,
                }
            }
        }
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }
}

/// A connection whose writes fail when one makes no progress for `limit`: a client that
/// has stopped reading is let go rather than held.
#[derive(Debug)]
pub struct WriteDeadline<T> {
    inner: T,
    limit: Duration,
    /// Started when a write first had to wait, cleared when one makes progress.
    stalled: Option<Pin<Box<Sleep>>>,
}

impl<T> WriteDeadline<T> {
    /// Wrap `inner`.
    pub fn new(inner: T, limit: Duration) -> Self {
        Self {
            inner,
            limit,
            stalled: None,
        }
    }

    /// `pending` came back from a write: wait, unless it has waited `limit` already.
    fn waited(&mut self, cx: &mut Context<'_>) -> Poll<std::io::Error> {
        let limit = self.limit;
        let stalled = self
            .stalled
            .get_or_insert_with(|| Box::pin(tokio::time::sleep(limit)));
        match stalled.as_mut().poll(cx) {
            Poll::Ready(()) => Poll::Ready(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                format!("the client read nothing for {limit:?}"),
            )),
            Poll::Pending => Poll::Pending,
        }
    }

    /// The outcome of a write that made progress, or gave up waiting.
    fn written<R>(
        &mut self,
        cx: &mut Context<'_>,
        poll: Poll<std::io::Result<R>>,
    ) -> Poll<std::io::Result<R>> {
        match poll {
            Poll::Ready(result) => {
                self.stalled = None;
                Poll::Ready(result)
            }
            Poll::Pending => self.waited(cx).map(Err),
        }
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for WriteDeadline<T> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_read(cx, buf)
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for WriteDeadline<T> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let this = self.get_mut();
        let poll = Pin::new(&mut this.inner).poll_write(cx, buf);
        this.written(cx, poll)
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[std::io::IoSlice<'_>],
    ) -> Poll<std::io::Result<usize>> {
        let this = self.get_mut();
        let poll = Pin::new(&mut this.inner).poll_write_vectored(cx, bufs);
        this.written(cx, poll)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        let this = self.get_mut();
        let poll = Pin::new(&mut this.inner).poll_flush(cx);
        this.written(cx, poll)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        let this = self.get_mut();
        let poll = Pin::new(&mut this.inner).poll_shutdown(cx);
        this.written(cx, poll)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;
    use bytes::Bytes;
    use http_body_util::BodyExt as _;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    /// A body that never yields a frame: the client sent its headers and stopped.
    struct Silent;

    impl Body for Silent {
        type Data = Bytes;
        type Error = std::convert::Infallible;

        fn poll_frame(
            self: Pin<&mut Self>,
            _: &mut Context<'_>,
        ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
            Poll::Pending
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_body_that_stops_arriving_fails_after_the_limit() {
        let mut body = TimedBody::new(Silent, Duration::from_secs(10), Duration::from_secs(60));
        let started = Instant::now();
        let failed = body
            .frame()
            .await
            .expect("an outcome")
            .expect_err("it fails");
        assert!(matches!(failed, BodyError::Stalled(_)));
        assert_eq!(started.elapsed(), Duration::from_secs(10));
    }

    /// The control: a body that arrives is read whole, however long the limit.
    #[tokio::test(start_paused = true)]
    async fn a_body_that_arrives_is_read_whole() {
        let body = TimedBody::new(
            http_body_util::Full::new(Bytes::from_static(b"{\"jsonrpc\":\"2.0\"}")),
            Duration::from_secs(10),
            Duration::from_secs(60),
        );
        let bytes = body.collect().await.expect("read").to_bytes();
        assert_eq!(bytes.as_ref(), b"{\"jsonrpc\":\"2.0\"}");
    }

    /// A body of ten frames, one every nine seconds: within the idle limit each time.
    struct Trickle {
        left: u32,
        gap: Pin<Box<Sleep>>,
    }

    impl Body for Trickle {
        type Data = Bytes;
        type Error = std::convert::Infallible;

        fn poll_frame(
            mut self: Pin<&mut Self>,
            cx: &mut Context<'_>,
        ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
            if self.left == 0 {
                return Poll::Ready(None);
            }
            match self.gap.as_mut().poll(cx) {
                Poll::Pending => Poll::Pending,
                Poll::Ready(()) => {
                    self.left -= 1;
                    self.gap
                        .as_mut()
                        .reset(Instant::now() + Duration::from_secs(9));
                    Poll::Ready(Some(Ok(Frame::data(Bytes::from_static(b"x")))))
                }
            }
        }
    }

    fn trickle() -> Trickle {
        Trickle {
            left: 10,
            gap: Box::pin(tokio::time::sleep(Duration::from_secs(9))),
        }
    }

    /// #297: frames that each beat the idle limit still run out the total deadline.
    #[tokio::test(start_paused = true)]
    async fn a_body_that_trickles_is_cut_off_at_the_total_deadline() {
        let body = TimedBody::new(trickle(), Duration::from_secs(10), Duration::from_secs(30));
        let started = Instant::now();
        let failed = body.collect().await.expect_err("it fails");
        assert!(matches!(failed, BodyError::TooSlow(_)), "{failed}");
        assert!(
            started.elapsed() <= Duration::from_secs(36),
            "{:?}",
            started.elapsed()
        );
    }

    /// The control: the same trickle within a generous total deadline is read whole.
    #[tokio::test(start_paused = true)]
    async fn a_slow_body_within_the_total_deadline_is_read_whole() {
        let body = TimedBody::new(trickle(), Duration::from_secs(10), Duration::from_secs(120));
        let bytes = body.collect().await.expect("read").to_bytes();
        assert_eq!(bytes.len(), 10);
    }

    /// The largest value `TN_MCP_BODY_SECONDS` can hold must not overflow the timer.
    #[tokio::test(start_paused = true)]
    async fn the_largest_body_deadline_does_not_overflow() {
        let body = TimedBody::new(
            http_body_util::Full::new(Bytes::from_static(b"{}")),
            Duration::from_secs(10),
            Duration::from_secs(u64::from(u32::MAX)),
        );
        assert_eq!(body.collect().await.expect("read").to_bytes().len(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn a_client_that_stops_reading_is_let_go() {
        // A pipe holding 64 bytes, whose far end never reads.
        let (near, _far) = tokio::io::duplex(64);
        let mut connection = WriteDeadline::new(near, Duration::from_secs(10));
        let started = Instant::now();
        let failed = connection
            .write_all(&[0_u8; 4096])
            .await
            .expect_err("the write gives up");
        assert_eq!(failed.kind(), std::io::ErrorKind::TimedOut);
        assert_eq!(started.elapsed(), Duration::from_secs(10));
    }

    /// The control: a reader that keeps reading, however slowly, is served in full.
    #[tokio::test(start_paused = true)]
    async fn a_slow_reader_that_reads_is_served() {
        let (near, mut far) = tokio::io::duplex(64);
        let reader = tokio::spawn(async move {
            let mut got = Vec::new();
            let mut chunk = [0_u8; 32];
            loop {
                // Nine seconds between reads: slow, but within the limit each time.
                tokio::time::sleep(Duration::from_secs(9)).await;
                match far.read(&mut chunk).await {
                    Ok(0) | Err(_) => return got,
                    Ok(read) => got.extend_from_slice(chunk.get(..read).unwrap_or_default()),
                }
            }
        });
        let mut connection = WriteDeadline::new(near, Duration::from_secs(10));
        connection.write_all(&[7_u8; 512]).await.expect("served");
        connection.shutdown().await.expect("closed");
        drop(connection);
        assert_eq!(reader.await.expect("reader"), vec![7_u8; 512]);
    }
}
