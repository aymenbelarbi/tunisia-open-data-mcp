//! Parsing a portal's file without stalling the server: off the async workers, a few at
//! a time, and for a bounded time.
//!
//! # Why
//!
//! Every parser this family runs on portal bytes is synchronous: calamine, csv, lopdf,
//! pdf-extract, scraper, quick-xml. Called inside an `async fn`, each one held a Tokio worker for as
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
//! - Gives up on a slot after [`PARSE_DEADLINE`], and on the parse after another, each
//!   measured from its own start, and answers with a `budget_exceeded` failure that says
//!   which ran out. No slot in time is marked retryable: the file was never read. A
//!   thread cannot be killed, so an abandoned parse runs on in the background, holding
//!   its slot.
//! - Counts the slots held and, of those, the parses abandoned (`parse_slots_held` and
//!   `parses_abandoned` in the metrics snapshot), and when [`MAX_ABANDONED_PARSES`] of them
//!   run, answers a new parse at once with a retryable `budget_exceeded` failure that says
//!   every slot is held by an abandoned parse, instead of making the caller wait out the
//!   deadline for a slot that will not free (#321). A slot held by a live caller is still
//!   waited for. This bounds the damage; it does not end the abandoned parses.
//! - Turns a panic inside the parser into an `unsupported_resource` failure: on hostile
//!   input it is a property of the file. The dispatch-level catch in
//!   [`crate::dispatch`] remains for panics anywhere else.
//!
//! # What it does not do
//!
//! Contain an abort. A stack overflow or a failed allocation ends the process whatever
//! thread it happens on; the per-format checks in `tn-tabular` exist for those. Only a
//! separate process would contain them, which is an owner decision (#68).

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use tn_observability::{PROCESS_PARSE_SLOTS, ParseSlotGauges};
use tokio::sync::{Semaphore, SemaphorePermit};

use crate::error::{ToolErrorKind, ToolFailure};

/// How many parses may run at once, across the whole process.
///
/// Two, as the audit proposed: enough that one slow file does not block every other read,
/// few enough that a burst of slow files cannot take every core. Each server in this family
/// is a separate process, so this is per server.
pub const PARSE_SLOTS: usize = 2;

/// How long a parse may wait for a slot, and then, separately, how long it may run.
///
/// Thirty seconds is ten times the slowest parse measured on a hostile file (3.49 s for a
/// 1.5 MB PDF, release build), and far past anything a real portal file has needed.
pub const PARSE_DEADLINE: Duration = Duration::from_secs(30);

/// How many parses may be running past their deadline at once, with no caller waiting.
///
/// Today equal to the slot count: when every slot is held by an abandoned parse a new one is
/// refused at once instead of after [`PARSE_DEADLINE`] (#321). Lower than the slot count it
/// would keep a slot for live callers, at the price of refusing parses a free slot could have
/// run. The number is the owner's to set after measuring how long pathological files run; it
/// bounds the damage, it does not stop the threads, which only a separate process does (#68).
pub const MAX_ABANDONED_PARSES: usize = PARSE_SLOTS;

/// The parsing slots, and the count of those held by an abandoned parse.
#[derive(Debug)]
pub struct ParseSlots {
    semaphore: Semaphore,
    gauges: &'static ParseSlotGauges,
    max_abandoned: u64,
}

impl ParseSlots {
    /// `slots` slots, refusing a new parse at once when `max_abandoned` abandoned parses
    /// still run. Their counts are published through `gauges`.
    #[must_use]
    pub const fn new(slots: usize, max_abandoned: usize, gauges: &'static ParseSlotGauges) -> Self {
        Self {
            semaphore: Semaphore::const_new(slots),
            gauges,
            max_abandoned: max_abandoned as u64,
        }
    }
}

static SLOTS: ParseSlots = ParseSlots::new(PARSE_SLOTS, MAX_ABANDONED_PARSES, &PROCESS_PARSE_SLOTS);

/// A parse is running, and its caller is waiting for it.
const RUNNING: u8 = 0;
/// A parse is running and its caller was answered at the deadline.
const ABANDONED: u8 = 1;
/// The parse ended.
const DONE: u8 = 2;

/// A slot held by a parse, for as long as the parse actually runs, deadline or not.
///
/// Dropped by the blocking task when the parse ends, panic included, so the gauges and the
/// semaphore come back together.
struct HeldSlot {
    _permit: SemaphorePermit<'static>,
    state: Arc<AtomicU8>,
    gauges: &'static ParseSlotGauges,
}

impl Drop for HeldSlot {
    fn drop(&mut self) {
        let was = self.state.swap(DONE, Ordering::AcqRel);
        self.gauges.slot_released(was == ABANDONED);
    }
}

/// Marks the parse abandoned when its caller goes while it still runs.
struct CallerGuard {
    state: Arc<AtomicU8>,
    gauges: &'static ParseSlotGauges,
}

impl Drop for CallerGuard {
    fn drop(&mut self) {
        if self.state.load(Ordering::Acquire) != RUNNING {
            return;
        }
        // Counted before the swap, so a parse ending in between cannot take the count below
        // zero; withdrawn if it did end first.
        self.gauges.parse_abandoned();
        if self
            .state
            .compare_exchange(RUNNING, ABANDONED, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            self.gauges.abandonment_withdrawn();
        }
    }
}

/// Run `work`, a synchronous parse, off the async workers, in a slot, within the deadline.
///
/// `what` names the work in the failure the model reads ("parsing the spreadsheet").
///
/// # Errors
///
/// Whatever `work` returns, and otherwise a [`ToolFailure`]:
/// [`ToolErrorKind::BudgetExceeded`] when a deadline passes, waiting (marked retryable) or
/// parsing, and
/// [`ToolErrorKind::UnsupportedResource`] when the parser panics.
pub async fn off_the_workers<T, F>(what: &str, work: F) -> Result<T, ToolFailure>
where
    F: FnOnce() -> Result<T, ToolFailure> + Send + 'static,
    T: Send + 'static,
{
    // The stage covers the wait for a slot and the parse, which is what the caller waits.
    tn_observability::staged("parse", None, within(what, PARSE_DEADLINE, &SLOTS, work)).await
}

/// [`off_the_workers`] for a parser with an error type of its own.
///
/// The parser's result comes back as it is, its errors included; only this helper's own
/// failures (no slot in time, the deadline passed, a panic) come back as a
/// [`ToolFailure`], for the caller to carry in its own error type. The INS client and the
/// environment ministry's discovery page parse into `InsError` and `CrawlError`, and both
/// ran on the async workers until 2026-12-07 because [`off_the_workers`] took only parsers
/// that already failed as a [`ToolFailure`].
///
/// # Errors
///
/// As [`off_the_workers`], for the helper's own failures.
pub async fn off_the_workers_keeping<T, E, F>(
    what: &str,
    work: F,
) -> Result<Result<T, E>, ToolFailure>
where
    F: FnOnce() -> Result<T, E> + Send + 'static,
    T: Send + 'static,
    E: Send + 'static,
{
    off_the_workers(what, move || Ok(work())).await
}

/// [`off_the_workers`] with the deadline and slots as parameters, so tests can use short
/// ones and a semaphore of their own.
///
/// The deadline applies twice, and separately: to the wait for a slot, then to the parse.
/// One deadline covering both started a parse that had waited 29.8 s with 0.2 s left,
/// abandoned it at once, kept its slot for the whole run, and told the model the file was
/// too costly to read.
async fn within<T, F>(
    what: &str,
    deadline: Duration,
    slots: &'static ParseSlots,
    work: F,
) -> Result<T, ToolFailure>
where
    F: FnOnce() -> Result<T, ToolFailure> + Send + 'static,
    T: Send + 'static,
{
    // Told at once, not after the deadline, when waiting cannot help: every slot a caller
    // could be waiting for is held by a parse nobody is waiting for, and none of them ends
    // on its own schedule. A slot held by a live caller is still waited for below (#321).
    if slots.gauges.abandoned() >= slots.max_abandoned {
        return Err(ToolFailure::new(
            ToolErrorKind::BudgetExceeded,
            format!(
                "{what} was not started: every parsing slot is held by an abandoned parse, a \
                 file that took longer than {} s and is still being read",
                deadline.as_secs()
            ),
        )
        .retryable()
        .suggesting(
            "Try again in a few minutes, or give the user the file's download URL; the file \
             itself may be fine.",
        ));
    }
    let Ok(Ok(permit)) = tokio::time::timeout(deadline, slots.semaphore.acquire()).await else {
        // Not the file's fault, and over once a slot frees: said so in the flag a client
        // reads as well as in the words.
        return Err(ToolFailure::new(
            ToolErrorKind::BudgetExceeded,
            format!(
                "{what} did not start within {} s: every parsing slot was taken by other \
                 files, some of which may be too slow to finish",
                deadline.as_secs()
            ),
        )
        .retryable()
        .suggesting("Try again in a minute; the file itself may be fine."));
    };
    let state = Arc::new(AtomicU8::new(RUNNING));
    slots.gauges.slot_taken();
    let held = HeldSlot {
        _permit: permit,
        state: Arc::clone(&state),
        gauges: slots.gauges,
    };
    let task = tokio::task::spawn_blocking(move || {
        // Held for as long as the parse actually runs, deadline or not.
        let _held = held;
        work()
    });
    // Answers for the caller: if this future ends or is dropped while the parse still runs,
    // the parse is abandoned, whether the deadline or a cancelled request ended the wait.
    let caller = CallerGuard {
        state,
        gauges: slots.gauges,
    };
    let outcome = tokio::time::timeout(deadline, task).await;
    drop(caller);
    match outcome {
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

    /// A set of slots and gauges of the test's own, so tests that run in parallel do not
    /// read each other's counts.
    macro_rules! slots {
        ($slots:expr, $cap:expr) => {{
            static GAUGES: ParseSlotGauges = ParseSlotGauges::new();
            static SLOTS: ParseSlots = ParseSlots::new($slots, $cap, &GAUGES);
            &SLOTS
        }};
    }

    /// A parse that runs until the test lets it go, so "never ends" stays inside the test.
    fn until_released(
        release: &Arc<std::sync::atomic::AtomicBool>,
    ) -> impl FnOnce() -> Result<(), ToolFailure> + Send + 'static {
        let release = Arc::clone(release);
        move || {
            while !release.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(())
        }
    }

    /// The worker stays free while a parse runs.
    ///
    /// On a runtime with one worker, a parse called inline holds that worker, and a timer
    /// due in 10 ms fires only when the parse ends. Through `off_the_workers` it fires on
    /// time. Calling `work()` directly instead of `spawn_blocking` makes this fail.
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn a_slow_parse_does_not_hold_the_worker() {
        let test_slots = slots!(2, 2);
        let parse = tokio::spawn(within(
            "parsing a slow file",
            Duration::from_secs(10),
            test_slots,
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
        let test_slots = slots!(2, 2);
        let started = std::time::Instant::now();
        let failure = within(
            "parsing a slow file",
            Duration::from_millis(200),
            test_slots,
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
        let test_slots = slots!(2, 2);
        let failure = within::<(), _>(
            "parsing a hostile file",
            Duration::from_secs(5),
            test_slots,
            || panic!("a parser met a file it did not expect"),
        )
        .await
        .unwrap_err();
        assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource);
        // The slot came back: the panic did not leak it.
        assert_eq!(test_slots.semaphore.available_permits(), 2);
    }

    /// An abandoned parse keeps its slot until it stops, so they cannot pile up.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_abandoned_parse_keeps_its_slot_until_it_stops() {
        let test_slots = slots!(1, 1);
        let slow = within(
            "parsing a slow file",
            Duration::from_millis(100),
            test_slots,
            || {
                std::thread::sleep(Duration::from_millis(800));
                Ok(())
            },
        )
        .await;
        assert!(slow.is_err(), "the first parse is abandoned");
        assert_eq!(
            test_slots.semaphore.available_permits(),
            0,
            "the abandoned parse still runs, and still holds its slot"
        );

        let queued = within(
            "parsing the next file",
            Duration::from_millis(100),
            test_slots,
            || Ok(()),
        )
        .await
        .unwrap_err();
        // Since #321 told at once, and in words that name the cause, rather than after the
        // deadline with "did not start": the only slot is held by an abandoned parse.
        assert!(
            queued.message().contains("held by an abandoned parse"),
            "{}",
            queued.message()
        );
        // Over once a slot frees, and the file was never read: the flag says so too.
        assert!(queued.is_retryable(), "no slot in time is worth retrying");

        tokio::time::sleep(Duration::from_millis(1200)).await;
        assert_eq!(
            test_slots.semaphore.available_permits(),
            1,
            "returned once it stopped"
        );
    }

    /// A parse that waited for its slot still gets the whole deadline to run.
    ///
    /// One deadline covered both: a parse that waited 0.8 s of 1 s for its slot was
    /// started with 0.2 s left, abandoned at once though it needed 0.3 s, and reported as
    /// too costly to read.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_parse_that_waited_for_its_slot_still_gets_its_whole_deadline() {
        let test_slots = slots!(1, 1);
        let first = tokio::spawn(within(
            "parsing the first file",
            Duration::from_secs(1),
            test_slots,
            || {
                std::thread::sleep(Duration::from_millis(800));
                Ok(())
            },
        ));
        tokio::time::sleep(Duration::from_millis(50)).await;
        let second = within(
            "parsing the second file",
            Duration::from_secs(1),
            test_slots,
            || {
                std::thread::sleep(Duration::from_millis(300));
                Ok(())
            },
        )
        .await;
        assert!(
            second.is_ok(),
            "{:?}",
            second.err().map(|e| e.message().to_owned())
        );
        assert!(first.await.unwrap().is_ok());
    }

    /// #321: with two parses that never end, a third request fails at once, well before the
    /// deadline, and says why.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_third_request_fails_at_once_when_two_abandoned_parses_hold_every_slot() {
        let test_slots = slots!(2, 2);
        let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
        for _ in 0..2 {
            let abandoned = within(
                "parsing a pathological file",
                Duration::from_millis(100),
                test_slots,
                until_released(&release),
            )
            .await;
            assert!(abandoned.is_err(), "the parse is abandoned at its deadline");
        }

        let started = std::time::Instant::now();
        let third = within(
            "parsing the third file",
            Duration::from_secs(5),
            test_slots,
            || Ok(()),
        )
        .await
        .unwrap_err();
        let waited = started.elapsed();
        // Released before any assertion, so a failure ends the test instead of hanging it.
        release.store(true, Ordering::Relaxed);
        assert!(
            waited < Duration::from_millis(500),
            "waited {waited:?} of a 5 s deadline"
        );
        assert_eq!(third.kind(), ToolErrorKind::BudgetExceeded);
        assert!(third.is_retryable());
        assert!(
            third.message().contains("held by an abandoned parse"),
            "{}",
            third.message()
        );
        release.store(true, Ordering::Relaxed);
    }

    /// #321: the held-slot gauge rises when a parse takes a slot, the abandoned gauge when its
    /// caller gives up, and both fall when the parse ends.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_gauges_rise_when_a_parse_is_abandoned_and_fall_when_it_ends() {
        let test_slots = slots!(2, 2);
        let gauges = test_slots.gauges;
        assert_eq!((gauges.held(), gauges.abandoned()), (0, 0));

        let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let abandoned = within(
            "parsing a slow file",
            Duration::from_millis(100),
            test_slots,
            until_released(&release),
        )
        .await;
        assert!(abandoned.is_err());
        assert_eq!((gauges.held(), gauges.abandoned()), (1, 1));

        release.store(true, Ordering::Relaxed);
        for _ in 0..100 {
            if gauges.held() == 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!((gauges.held(), gauges.abandoned()), (0, 0));
    }

    /// #321: a parse that finishes in time is held, never abandoned.
    #[tokio::test]
    async fn a_parse_that_finishes_is_held_while_it_runs_and_never_abandoned() {
        let test_slots = slots!(2, 2);
        let gauges = test_slots.gauges;
        within(
            "parsing a file",
            Duration::from_secs(5),
            test_slots,
            move || {
                assert_eq!(gauges.held(), 1);
                Ok(())
            },
        )
        .await
        .unwrap();
        assert_eq!((gauges.held(), gauges.abandoned()), (0, 0));
    }

    /// #321: the bound. With a bound of one over two slots, one abandoned parse is allowed and
    /// the next request is refused at once; below the bound a parse is still accepted.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn abandoned_parses_never_exceed_the_bound_and_a_parse_below_it_is_accepted() {
        let test_slots = slots!(2, 1);
        let release = Arc::new(std::sync::atomic::AtomicBool::new(false));

        // Below the bound: accepted, and it runs.
        within("parsing a file", Duration::from_secs(5), test_slots, || {
            Ok(())
        })
        .await
        .unwrap();

        let abandoned = within(
            "parsing a slow file",
            Duration::from_millis(100),
            test_slots,
            until_released(&release),
        )
        .await;
        assert!(abandoned.is_err());
        assert_eq!(test_slots.gauges.abandoned(), 1);

        // At the bound, with a free slot still in the semaphore: refused, not run.
        assert_eq!(test_slots.semaphore.available_permits(), 1);
        let refused = within("parsing a file", Duration::from_secs(5), test_slots, || {
            Ok(())
        })
        .await
        .unwrap_err();
        assert!(refused.message().contains("held by an abandoned parse"));
        assert_eq!(test_slots.gauges.abandoned(), 1, "the bound held");
        release.store(true, Ordering::Relaxed);
    }

    /// #321: slots held by live callers are still waited for, not refused: the wait is for a
    /// slot to free, and the failure after the deadline is the old one.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_slot_held_by_a_live_caller_is_waited_for() {
        let test_slots = slots!(1, 1);
        let first = tokio::spawn(within(
            "parsing the first file",
            Duration::from_secs(5),
            test_slots,
            || {
                std::thread::sleep(Duration::from_millis(300));
                Ok(())
            },
        ));
        tokio::time::sleep(Duration::from_millis(50)).await;
        let second = within(
            "parsing the second file",
            Duration::from_secs(5),
            test_slots,
            || Ok(()),
        )
        .await;
        assert!(second.is_ok(), "it waited for the live caller's slot");
        assert!(first.await.unwrap().is_ok());
        assert_eq!(test_slots.gauges.abandoned(), 0);
    }

    /// #321 (review): a caller that is cancelled while its parse runs (the client dropped the
    /// request) has gone just as surely as one answered at the deadline, and the parse runs on
    /// holding its slot: it counts as abandoned, and falls when the parse ends.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_cancelled_caller_leaves_an_abandoned_parse_that_is_counted() {
        let test_slots = slots!(2, 2);
        let gauges = test_slots.gauges;
        let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancelled = tokio::time::timeout(
            Duration::from_millis(100),
            within(
                "parsing a slow file",
                Duration::from_secs(30),
                test_slots,
                until_released(&release),
            ),
        )
        .await;
        let while_running = (gauges.held(), gauges.abandoned());
        // Released before any assertion, so a failure ends the test instead of hanging it.
        release.store(true, Ordering::Relaxed);
        assert!(cancelled.is_err(), "the caller was cancelled");
        assert_eq!(while_running, (1, 1));
        for _ in 0..100 {
            if gauges.held() == 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!((gauges.held(), gauges.abandoned()), (0, 0));
    }

    /// #321 (review): the words the model reads carry no run of spaces from a lost line
    /// continuation.
    #[tokio::test]
    async fn the_refusal_wording_is_one_clean_sentence() {
        let test_slots = slots!(1, 0);
        let refused = within("parsing a file", Duration::from_secs(1), test_slots, || {
            Ok(())
        })
        .await
        .unwrap_err();
        assert!(!refused.message().contains("  "), "{}", refused.message());
        let suggestion = format!("{refused:?}");
        assert!(!suggestion.contains("  "), "{suggestion}");
    }
}
