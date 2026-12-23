//! The id of the request a refusal answers, read from the request's body (#547).
//!
//! The base protocol asks for the request's id in an error that answers it. The SDK refuses a
//! `POST` for some of its headers before it reads the body, and for others after, and says in
//! neither case which id it was. [`Watched`] stands between the two: it notes the id as the
//! SDK reads the body, and [`Reading::id`] reads what the SDK left unread.
//!
//! The body stays under the limits it has anyway. The time limits are in the body that is
//! wrapped (`slow`), and nothing past the largest size is kept or waited for.

use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, ready};

use bytes::Bytes;
use http_body_util::BodyExt as _;
use hyper::body::{Body, Frame, SizeHint};
use rmcp::model::RequestId;

/// What has been read of a body.
struct Progress<B> {
    body: B,
    /// The bytes so far. Emptied when the body has ended, so that a call that runs for minutes
    /// does not hold them.
    read: Vec<Bytes>,
    /// How many more there may be.
    room: usize,
    /// Set when nothing more is to be read: the body ended, failed or was too large.
    over: bool,
    id: Option<RequestId>,
}

impl<B> Progress<B> {
    /// Stop, with no id.
    fn give_up(&mut self) {
        self.over = true;
        self.read = Vec::new();
    }
}

impl<B: Body<Data = Bytes> + Unpin> Progress<B> {
    fn poll(&mut self, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, B::Error>>> {
        let polled = ready!(Pin::new(&mut self.body).poll_frame(cx));
        if self.over {
            return Poll::Ready(polled);
        }
        match &polled {
            Some(Ok(frame)) => {
                if let Some(data) = frame.data_ref() {
                    if let Some(room) = self.room.checked_sub(data.len()) {
                        self.room = room;
                        self.read.push(data.clone());
                    } else {
                        self.give_up();
                    }
                }
            }
            Some(Err(_)) => self.give_up(),
            None => {
                self.over = true;
                self.id = match std::mem::take(&mut self.read).as_slice() {
                    [whole] => crate::answers::id_in(whole),
                    parts => crate::answers::id_in(&parts.concat()),
                };
            }
        }
        Poll::Ready(polled)
    }
}

/// The edge's side of a request's body.
pub(crate) struct Reading<B>(Arc<Mutex<Progress<B>>>);

/// The body the SDK is given.
pub(crate) struct Watched<B>(Arc<Mutex<Progress<B>>>);

/// `body`, of which no more than `most` bytes are read for its id, and the edge's side of it.
pub(crate) fn watch<B>(body: B, most: usize) -> (Watched<B>, Reading<B>) {
    let progress = Arc::new(Mutex::new(Progress {
        body,
        read: Vec::new(),
        room: most,
        over: false,
        id: None,
    }));
    (Watched(Arc::clone(&progress)), Reading(progress))
}

/// A lock whose holder panicked is still a lock.
fn lock<B>(progress: &Mutex<Progress<B>>) -> MutexGuard<'_, Progress<B>> {
    progress.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<B: Body<Data = Bytes> + Unpin> Reading<B> {
    /// The id of the JSON-RPC request the body holds, if it holds one with a usable id. Reads
    /// what has not been read of it.
    pub(crate) async fn id(&self) -> Option<RequestId> {
        while !lock(&self.0).over {
            // What it brings is kept by the poll.
            let _ = Watched(Arc::clone(&self.0)).frame().await;
        }
        lock(&self.0).id.clone()
    }
}

impl<B: Body<Data = Bytes> + Unpin> Body for Watched<B> {
    type Data = Bytes;
    type Error = B::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, B::Error>>> {
        lock(&self.0).poll(cx)
    }

    fn is_end_stream(&self) -> bool {
        lock(&self.0).body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        lock(&self.0).body.size_hint()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use std::collections::VecDeque;

    use super::*;

    /// A body of the frames it holds; `Err` is a read that fails.
    struct Frames(VecDeque<Result<Bytes, &'static str>>);

    impl Body for Frames {
        type Data = Bytes;
        type Error = &'static str;

        fn poll_frame(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
        ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
            Poll::Ready(self.0.pop_front().map(|part| part.map(Frame::data)))
        }
    }

    fn parts(parts: &[Result<&'static str, &'static str>]) -> Frames {
        Frames(parts.iter().map(|part| part.map(Bytes::from)).collect())
    }

    const START: &str = r#"{"jsonrpc":"2.0","id":7,"#;
    const END: &str = r#""method":"ping"}"#;

    #[tokio::test]
    async fn the_id_is_the_same_whether_the_body_was_read_in_whole_in_part_or_not_at_all() {
        for frames in 0..=3 {
            let (mut body, reading) = watch(parts(&[Ok(START), Ok(END)]), START.len() + END.len());
            for _ in 0..frames {
                let _ = body.frame().await;
            }
            drop(body);
            assert_eq!(reading.id().await, Some(RequestId::Number(7)), "{frames}");
            assert_eq!(reading.id().await, Some(RequestId::Number(7)), "again");
            assert!(lock(&reading.0).read.is_empty(), "the bytes are still held");
        }
    }

    #[tokio::test]
    async fn a_body_that_is_too_large_or_breaks_off_has_no_id() {
        let (_body, reading) = watch(parts(&[Ok(START), Ok(END)]), START.len() + END.len() - 1);
        assert_eq!(reading.id().await, None);
        let (_body, reading) = watch(parts(&[Ok(START), Ok(END), Err("cut")]), 1000);
        assert_eq!(reading.id().await, None);
    }

    #[tokio::test]
    async fn the_sdk_reads_every_byte_of_a_body_that_is_too_large_to_keep() {
        let (body, _reading) = watch(parts(&[Ok(START), Ok(END)]), 1);
        let read = body.collect().await.expect("read").to_bytes();
        assert_eq!(read, format!("{START}{END}"));
    }
}
