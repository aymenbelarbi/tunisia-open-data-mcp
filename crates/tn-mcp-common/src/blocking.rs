//! Parsing a portal's file without stalling the server: off the async workers, a few at
//! a time, and for a bounded time.
//!
//! # Why
//!
//! Every parser this family runs on portal bytes is synchronous: calamine, csv, lopdf,
//! pdf-extract, scraper. Called inside an `async fn`, each one held a Tokio worker for as
//! long as it ran, and nothing else scheduled on that worker moved: not the other calls,
//! not the heartbeat of a remote session. One parse of the audit's sparse workbook took
//! 3.04 s and one 1.5 MB PDF 3.49 s in a release build, and the binaries run one worker
//! per core (SEC-08, CODE-03).
//!
//! # What [`off_the_workers`] does
//!
//! - Runs the parse on Tokio's blocking pool (`spawn_blocking`), so the async workers stay
//!   free.
//! - Holds one of [`PARSE_SLOTS`] permits while it runs, so a burst of calls cannot start a
//!   burst of CPU-bound threads. The permit is moved *into* the blocking task: a parse
//!   that outlives its deadline keeps its slot until it actually stops, so abandoned
//!   parses cannot pile up beyond the slots.
//! - Gives up after [`PARSE_DEADLINE`], waiting for a slot included, and answers with a
//!   `budget_exceeded` failure that says which of the two ran out. A thread cannot be
//!   killed, so an abandoned parse runs on in the background, holding its slot.
//! - Turns a panic inside the parser into an `unsupported_resource` failure: on hostile
//!   input it is a property of the file. The dispatch-level catch in
//!   [`crate::dispatch`] remains for panics anywhere else.
//!
//! # What it does not do
//!
//! Contain an abort. A stack overflow or a failed allocation ends the process whatever
//! thread it happens on; the per-format checks in `tn-tabular` exist for those. Only a
//! separate process would contain them, which is an owner decision (#68).

use std::time::Duration;

use tokio::sync::Semaphore;

use crate::error::{ToolErrorKind, ToolFailure};

/// How many parses may run at once, across the whole process.
///
/// Two, as the audit proposed: enough that one slow file does not block every other read,
/// few enough that a burst of slow files cannot take every core. Each server in this family
/// is a separate process, so this is per server.
pub const PARSE_SLOTS: usize = 2;

/// How long a parse may take, waiting for a slot included.
///
/// Thirty seconds is ten times the slowest parse measured on a hostile file (3.49 s for a
/// 1.5 MB PDF, release build), and far past anything a real portal file has needed.
pub const PARSE_DEADLINE: Duration = Duration::from_secs(30);

static SLOTS: Semaphore = Semaphore::const_new(PARSE_SLOTS);

/// Run `work`, a synchronous parse, off the async workers, in a slot, within the deadline.
///
/// `what` names the work in the failure the model reads ("parsing the spreadsheet").
///
/// # Errors
///
/// Whatever `work` returns, and otherwise a [`ToolFailure`]:
/// [`ToolErrorKind::BudgetExceeded`] when the deadline passes, waiting or parsing, and
/// [`ToolErrorKind::UnsupportedResource`] when the parser panics.
pub async fn off_the_workers<T, F>(what: &str, work: F) -> Result<T, ToolFailure>
where
    F: FnOnce() -> Result<T, ToolFailure> + Send + 'static,
    T: Send + 'static,
{
    within(what, PARSE_DEADLINE, &SLOTS, work).await
}

/// [`off_the_workers`] with the deadline and slots as parameters, so tests can use short
/// ones and a semaphore of their own.
async fn within<T, F>(
    what: &str,
    deadline: Duration,
    slots: &'static Semaphore,
    work: F,
) -> Result<T, ToolFailure>
where
    F: FnOnce() -> Result<T, ToolFailure> + Send + 'static,
    T: Send + 'static,
{
    let started = tokio::time::Instant::now();
    let Ok(Ok(permit)) = tokio::time::timeout(deadline, slots.acquire()).await else {
        return Err(ToolFailure::new(
            ToolErrorKind::BudgetExceeded,
            format!(
                "{what} did not start within {} s: every parsing slot was taken by other \
                 files, some of which may be too slow to finish",
                deadline.as_secs()
            ),
        )
        .suggesting("Try again in a minute; the file itself may be fine."));
    };
    let task = tokio::task::spawn_blocking(move || {
        // Held for as long as the parse actually runs, deadline or not.
        let _permit = permit;
        work()
    });
    let remaining = deadline.saturating_sub(started.elapsed());
    match tokio::time::timeout(remaining, task).await {
        Ok(Ok(result)) => result,
        Ok(Err(join)) => {
            tracing::warn!(what, panicked = join.is_panic(), "parser task failed");
            Err(ToolFailure::new(
                ToolErrorKind::UnsupportedResource,
                format!("the parser failed on this file while {what}"),
            ))
        }
        Err(_) => Err(ToolFailure::new(
            ToolErrorKind::BudgetExceeded,
            format!(
                "{what} took longer than {} s and was abandoned",
                deadline.as_secs()
            ),
        )
        .suggesting(
            "This file is too costly to read here; give the user its download URL instead.",
        )),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// The worker stays free while a parse runs.
    ///
    /// On a runtime with one worker, a parse called inline holds that worker, and a timer
    /// due in 10 ms fires only when the parse ends. Through `off_the_workers` it fires on
    /// time. Calling `work()` directly instead of `spawn_blocking` makes this fail.
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn a_slow_parse_does_not_hold_the_worker() {
        static TEST_SLOTS: Semaphore = Semaphore::const_new(2);
        let parse = tokio::spawn(within(
            "parsing a slow file",
            Duration::from_secs(10),
            &TEST_SLOTS,
            || {
                std::thread::sleep(Duration::from_millis(1500));
                Ok(())
            },
        ));
        // Let the parse start before timing the tick.
        tokio::task::yield_now().await;
        let started = std::time::Instant::now();
        tokio::time::sleep(Duration::from_millis(10)).await;
        let late = started.elapsed();
        assert!(
            late < Duration::from_millis(500),
            "a 10 ms timer took {late:?} while a parse ran: the parse held the worker"
        );
        parse.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn a_slow_parse_is_abandoned_at_the_deadline() {
        static TEST_SLOTS: Semaphore = Semaphore::const_new(2);
        let started = std::time::Instant::now();
        let failure = within(
            "parsing a slow file",
            Duration::from_millis(200),
            &TEST_SLOTS,
            || {
                std::thread::sleep(Duration::from_secs(2));
                Ok(())
            },
        )
        .await
        .unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(1));
        assert_eq!(failure.kind(), ToolErrorKind::BudgetExceeded);
        assert!(
            failure.message().contains("abandoned"),
            "{}",
            failure.message()
        );
    }

    #[tokio::test]
    async fn a_parser_panic_becomes_a_tool_error() {
        static TEST_SLOTS: Semaphore = Semaphore::const_new(2);
        let failure = within::<(), _>(
            "parsing a hostile file",
            Duration::from_secs(5),
            &TEST_SLOTS,
            || panic!("a parser met a file it did not expect"),
        )
        .await
        .unwrap_err();
        assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource);
        // The slot came back: the panic did not leak it.
        assert_eq!(TEST_SLOTS.available_permits(), 2);
    }

    /// An abandoned parse keeps its slot until it stops, so they cannot pile up.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_abandoned_parse_keeps_its_slot_until_it_stops() {
        static TEST_SLOTS: Semaphore = Semaphore::const_new(1);
        let slow = within(
            "parsing a slow file",
            Duration::from_millis(100),
            &TEST_SLOTS,
            || {
                std::thread::sleep(Duration::from_millis(800));
                Ok(())
            },
        )
        .await;
        assert!(slow.is_err(), "the first parse is abandoned");
        assert_eq!(
            TEST_SLOTS.available_permits(),
            0,
            "the abandoned parse still runs, and still holds its slot"
        );

        let queued = within(
            "parsing the next file",
            Duration::from_millis(100),
            &TEST_SLOTS,
            || Ok(()),
        )
        .await
        .unwrap_err();
        assert!(
            queued.message().contains("did not start"),
            "{}",
            queued.message()
        );

        tokio::time::sleep(Duration::from_millis(1200)).await;
        assert_eq!(
            TEST_SLOTS.available_permits(),
            1,
            "returned once it stopped"
        );
    }
}
