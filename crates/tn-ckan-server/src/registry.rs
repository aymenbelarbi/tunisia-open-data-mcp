//! Connecting to the portals, and surviving the ones that are down.
//!
//! `OPERATIONS.md` asks for upstream-reachability checks at startup. The
//! important half is what happens when one fails: three of these portals are
//! measurably flaky, so a server that refuses to start unless all of them answer
//! is a server that is frequently down for no reason.
//!
//! # Checked in the background, and checked again
//!
//! Until 2026-12-07 the registry was built by awaiting every portal's
//! `status_show`, retries included, before the server answered anything. With
//! `catalogue-data.transport.tn` unreachable, as it had been on most weekly runs
//! since October, the bundled server said nothing for 53 s after launch
//! (measured 2026-11-27), and a client with a shorter `initialize` timeout
//! could give up on it. A portal that was down at startup then stayed down for
//! the life of the process, which for a remote deployment is weeks.
//!
//! Now [`PortalRegistry::start`] returns at once. Each portal is checked in a
//! task of its own and reported as [`PortalStatus::Connecting`] until that check
//! finishes. A portal that did not answer is checked again [`RECHECK_EVERY`]
//! after its last check *ended*, on a timer, and by the first call that needs it
//! once that long has passed.
//!
//! How long a call waits depends on whose check is running:
//!
//! - a portal's **first** check, up to [`WAIT_FOR_CHECK`]: the first call after
//!   launch is answered rather than refused while a healthy portal is still
//!   saying hello, and a portal that is not answering costs it ten seconds rather
//!   than its whole retry budget;
//! - a **re-check this call started**, up to [`WAIT_FOR_RECHECK`]: long enough for
//!   a portal that has come back to be used at once;
//! - a re-check someone else started, not at all: the portal is already known to
//!   be down, and the call is told so immediately.
//!
//! Until review on 2026-12-08, re-checks were paced from when a check *started*
//! and every call waited for any running check. A portal that accepts connections
//! and never answers takes about five minutes per check (five attempts of 60 s),
//! so its checks ran back to back, and every call to it — and every `search` —
//! waited the full ten seconds.
//!
//! # A portal that stops answering
//!
//! Each portal's client reports its requests to a [`Silence`] watcher through
//! `tn-http`'s transport observer. [`STOPPED_AFTER`] requests in a row that got no
//! answer — their retries spent on timeouts, refused connections or 5xx answers,
//! or cut off by `search` at its own budget through
//! [`PortalRegistry::went_unanswered`] — mark the portal unavailable, with the last
//! failure and its cause as the reason, and it is checked again like any other.
//! Any answer between them, a 404 included, starts the count again. Until
//! 2026-12-08 a portal that answered its check and then stopped stayed available
//! for the life of the process, and every call to it waited out its retries.
//!
//! # Questions a silent portal is not needed for
//!
//! The culture catalogue's datasets are in a list that the program holds (ADR-0040), so a
//! search, the themes and the publishers are answered while the portal is silent. Those three
//! ask for their client through [`PortalRegistry::for_list`], which hands out one that answers
//! from the list and sends nothing. The checks above are what reads the portal again.

use std::collections::BTreeMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Weak};
use std::time::Duration;

use tn_cache::{Clock as _, SystemClock};
use tn_ckan_client::{Capabilities, CkanClient};
use tn_http::{HttpError, Observers, TransportObserver};
use tn_mcp_common::{ToolErrorKind, ToolFailure};
use tokio::sync::watch;
use tokio::time::Instant;

use crate::profile::{PortalId, PortalProfile};

/// How long after a failed check ended the portal is checked again.
///
/// Five minutes: often enough that a portal back from an outage is used within
/// minutes, rarely enough that a portal down for weeks — openculture was, from
/// October — costs it one `status_show` series per five minutes per process.
pub const RECHECK_EVERY: Duration = Duration::from_secs(5 * 60);

/// How long a call waits for a portal's first check.
///
/// Long enough for a healthy portal's `status_show`, which takes about a second;
/// short against the two minutes and more a portal that does not answer takes
/// to run out of retries. A call that waits this long is answered with
/// `portal_unavailable`, which is retryable.
pub const WAIT_FOR_CHECK: Duration = Duration::from_secs(10);

/// How long a call waits for a re-check it started itself.
///
/// The portal is already known to be down, so this is only long enough for one
/// that has come back to answer — the healthy portals answered their checks in
/// 1.2 to 1.8 s on 2026-12-07 — and short, because most re-checks find the
/// portal still down.
pub const WAIT_FOR_RECHECK: Duration = Duration::from_secs(3);

/// The longest one check may run.
///
/// A backstop, not a policy: the HTTP client's own timeouts and retries end a
/// check well before this. It exists so that a check stuck somewhere they do not
/// reach cannot keep a portal `checking` for ever, which would stop it being
/// checked again.
const CHECK_BUDGET: Duration = Duration::from_secs(10 * 60);

/// How many requests in a row must fail for good before a portal that answered is
/// marked unavailable.
///
/// "For good" is after the client's retries, and only for failures that mean the
/// portal did not answer: a transport failure, a 5xx that outlasted its retries, or a
/// request a tool abandoned at its own budget. An answer of any kind starts the count
/// again: a success, and equally a 404, a 409, a redirect this client refused or a
/// body over its cap, each of which came from a portal that answered.
///
/// Three: one failed request is a flaky afternoon on these portals, and each one
/// that fails has already spent its five attempts. Three in a row, with nothing
/// answered between them, is a portal that has stopped.
pub const STOPPED_AFTER: u32 = 3;

/// How often the timer looks for portals that are due a check.
///
/// A fifth of [`RECHECK_EVERY`], so a portal is checked again between five and
/// six minutes after its last check ended, give or take the jitter.
const TIMER_TICK: Duration = Duration::from_secs(60);

/// Whether a portal is answering, as last checked.
#[derive(Debug, Clone)]
pub enum PortalStatus {
    /// Its first check has not finished.
    Connecting,
    /// Answered, with capabilities detected from `status_show`.
    Available(Box<Capabilities>),
    /// Did not answer when last checked. The reason is kept verbatim so an
    /// operator — or the model — can tell "portal is down" from "we are
    /// misconfigured".
    Unavailable(String),
    /// Not contacted, because this deployment refuses what reaching it would take:
    /// the portal serves no HTTPS and `TN_REFUSE_PLAINTEXT=1` refuses plaintext. Decided
    /// once, at start, and never checked again — the answer could not change while the
    /// process runs. Until 2026-12-09 such a portal was checked like any other, failed
    /// at once, was reported as one that "did not answer", and was re-checked and logged
    /// every five minutes for the life of the process (M10 review).
    Refused(String),
}

impl PortalStatus {
    /// Whether this portal can serve requests.
    #[must_use]
    pub const fn is_available(&self) -> bool {
        matches!(self, Self::Available(_))
    }

    /// Detected capabilities, if the portal answered.
    #[must_use]
    pub fn capabilities(&self) -> Option<&Capabilities> {
        match self {
            Self::Available(caps) => Some(caps),
            Self::Connecting | Self::Unavailable(_) | Self::Refused(_) => None,
        }
    }
}

/// One portal, as last checked.
#[derive(Debug, Clone)]
pub struct PortalSnapshot {
    /// Which portal, with its static facts.
    pub profile: PortalProfile,
    /// What the last check found.
    pub status: PortalStatus,
    /// When the last check finished, in seconds since the Unix epoch. `None`
    /// until the first one has.
    pub checked_at: Option<u64>,
}

/// Called each time a portal is found available: at its first successful
/// check, and again when it comes back after being unavailable.
///
/// The startup runtime uses it to compare the portal's CKAN extensions against
/// the last run. It runs in the checking task, so it should be quick.
pub type OnAvailable = Arc<dyn Fn(&PortalProfile, &Capabilities) + Send + Sync>;

/// One connection attempt, boxed so a test can stand in for the network.
pub(crate) type Attempt = Pin<Box<dyn Future<Output = Result<CkanClient, String>> + Send>>;

/// How a portal is reached: over the network in production, by a stand-in in
/// tests.
pub(crate) trait Connector: Send + Sync + 'static {
    /// Try to reach `profile`'s portal, flattening any failure into a reason. The
    /// client it returns reports every request to `observer`.
    fn connect(&self, profile: PortalProfile, observer: Arc<dyn TransportObserver>) -> Attempt;
}

/// The real thing: `status_show` over the network.
struct Network;

impl Connector for Network {
    fn connect(&self, profile: PortalProfile, observer: Arc<dyn TransportObserver>) -> Attempt {
        Box::pin(async move { connect_one(&profile, observer).await })
    }
}

/// What a registry reports to.
#[derive(Clone, Default)]
pub struct Watchers {
    /// Told each time a portal is found available.
    pub on_available: Option<OnAvailable>,
    /// Told about every request the portals' clients make: in a server, its
    /// `Metrics`, which count the retries and the failures.
    pub transport: Option<Arc<dyn TransportObserver>>,
}

impl fmt::Debug for Watchers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Watchers")
            .field("on_available", &self.on_available.is_some())
            .field("transport", &self.transport)
            .finish()
    }
}

/// Hands each portal the client prepared for it. See [`PortalRegistry::from_clients`].
struct Prepared(BTreeMap<PortalId, CkanClient>);

impl Connector for Prepared {
    fn connect(&self, profile: PortalProfile, _observer: Arc<dyn TransportObserver>) -> Attempt {
        let client = self
            .0
            .get(&profile.id)
            .cloned()
            .ok_or_else(|| format!("no client prepared for {}", profile.id));
        Box::pin(async move { client })
    }
}

/// What a check needs besides the portal it checks.
#[derive(Clone)]
struct Checker {
    connector: Arc<dyn Connector>,
    watchers: Watchers,
}

/// Watches one portal's client for a portal that has stopped answering.
///
/// Counts requests that got no answer — a [`HttpError::Transport`] or
/// [`HttpError::UpstreamServerError`] after their retries, or a request a tool
/// abandoned at its own budget (see [`PortalRegistry::went_unanswered`]) — with
/// nothing answered between them. At [`STOPPED_AFTER`] it marks the portal
/// unavailable. Any other failure came from a portal that answered — a 404, a 409, a
/// redirect this client refused, a body over its cap — and resets the count, as a
/// success does.
///
/// Holds the slot weakly, so a client outliving its registry flips nothing.
#[derive(Debug)]
struct Silence {
    slot: Weak<Slot>,
    in_a_row: std::sync::atomic::AtomicU32,
}

impl Silence {
    fn new(slot: &Arc<Slot>) -> Self {
        Self {
            slot: Arc::downgrade(slot),
            in_a_row: std::sync::atomic::AtomicU32::new(0),
        }
    }

    /// The portal answered something: whatever was counted is not a run any more.
    fn heard(&self) {
        self.in_a_row.store(0, std::sync::atomic::Ordering::Relaxed);
    }

    /// One more request without an answer; `last` says how it ended, completing "the
    /// last …". At [`STOPPED_AFTER`] in a row, the portal is marked unavailable.
    fn unanswered(&self, last: &str) {
        let in_a_row = self
            .in_a_row
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            .saturating_add(1);
        if in_a_row < STOPPED_AFTER {
            return;
        }
        self.heard();
        let Some(slot) = self.slot.upgrade() else {
            return;
        };
        let reason = format!(
            "stopped answering: {in_a_row} requests in a row got no answer, the last {last}"
        );
        let flipped = slot.live.send_if_modified(|live| {
            // Only an available portal can stop answering; one already being
            // re-checked, or already down, is left to its check.
            if !live.status.is_available() || live.checking {
                return false;
            }
            live.status = PortalStatus::Unavailable(reason.clone());
            live.client = None;
            live.silence = None;
            live.checked_at = Some(SystemClock.now_unix());
            live.finished = Instant::now();
            true
        });
        if flipped {
            tracing::warn!(
                portal = %slot.profile.id,
                reason,
                "portal unavailable: it stopped answering; checking again in five minutes"
            );
        }
    }
}

impl TransportObserver for Silence {
    fn answered(&self, _host: &str) {
        self.heard();
    }

    fn gave_up(&self, _host: &str, error: &HttpError) {
        if matches!(
            error,
            HttpError::Transport { .. }
                | HttpError::UpstreamServerError { .. }
                | HttpError::RetryBudgetExhausted { .. }
        ) {
            // With its causes: "transport failure contacting X after 5 attempt(s)"
            // alone does not say whether that was a timeout, a refusal or DNS, and
            // the operator reading this reason has nothing else to go on.
            let cause = tn_mcp_common::describe_with_causes(error);
            self.unanswered(&format!("failed after its retries: {cause}"));
        } else {
            self.heard();
        }
    }
}

/// One portal's connection and what is known about it.
#[derive(Debug)]
struct Slot {
    profile: PortalProfile,
    live: watch::Sender<Live>,
}

/// A slot's state. Behind a `watch` so a call can wait for a running check.
#[derive(Debug, Clone)]
struct Live {
    status: PortalStatus,
    /// Present exactly when `status` is `Available`.
    client: Option<Arc<CkanClient>>,
    /// The watcher `client` reports to, so a request abandoned before its client gave
    /// up can be counted too. Present exactly when `client` is.
    silence: Option<Arc<Silence>>,
    /// For a portal whose list of datasets the program holds: what answers from that list and
    /// sends nothing, while there is no `client`. Kept when the portal goes silent, so that the
    /// list stays as new as the last client had it.
    from_list: Option<Arc<CkanClient>>,
    /// When the last check finished, Unix seconds.
    checked_at: Option<u64>,
    /// Whether a check is running now.
    checking: bool,
    /// When the last check started, for "has been running for N s".
    started: Instant,
    /// When the last check ended. Re-checks are paced from here, so a portal whose
    /// checks take five minutes to fail is not checked back to back.
    finished: Instant,
}

impl Slot {
    /// A slot whose first check is about to start.
    fn connecting(profile: PortalProfile, now: Instant) -> Self {
        Self {
            profile,
            live: watch::Sender::new(Live {
                status: PortalStatus::Connecting,
                client: None,
                silence: None,
                from_list: list_published_with_the_program(&profile),
                checked_at: None,
                checking: true,
                started: now,
                finished: now,
            }),
        }
    }

    /// Claim a check if this portal is unavailable, not being checked, and its
    /// last check ended at least [`RECHECK_EVERY`] ago.
    ///
    /// Atomic: of two callers that both find a portal due, one gets `true` and
    /// starts the check, and the other waits for it.
    fn claim_check_if_due(&self, now: Instant) -> bool {
        self.live.send_if_modified(|live| {
            let due = matches!(live.status, PortalStatus::Unavailable(_))
                && !live.checking
                && now.saturating_duration_since(live.finished) >= RECHECK_EVERY;
            if due {
                live.checking = true;
                live.started = now;
            }
            due
        })
    }
}

/// Clears a slot's `checking` flag if its check ends without recording an
/// answer: a panic in the connector, or the task being dropped at shutdown.
///
/// Without it, a check that never finished would leave the portal `checking`
/// for ever. Calls would wait [`WAIT_FOR_CHECK`] each, and the portal would
/// never be checked again, because a slot that is checking is never due.
struct Unanswered<'a> {
    slot: &'a Slot,
    answered: bool,
}

impl Drop for Unanswered<'_> {
    fn drop(&mut self) {
        if self.answered {
            return;
        }
        let mut was_connecting = false;
        self.slot.live.send_modify(|live| {
            live.checking = false;
            live.finished = Instant::now();
            // Recorded as a check that ended, like any other: `checked_at` is absent
            // only while a first check runs, which is what its documentation says.
            live.checked_at = Some(SystemClock.now_unix());
            if matches!(live.status, PortalStatus::Connecting) {
                was_connecting = true;
                live.status = PortalStatus::Unavailable(
                    "the check stopped before the portal answered".into(),
                );
            }
        });
        if was_connecting {
            tracing::warn!(
                portal = %self.slot.profile.id,
                "portal unavailable: its first check stopped before it answered; checking again in five minutes"
            );
        }
    }
}

/// Check one portal and record what it said.
async fn check(slot: Arc<Slot>, checker: Checker) {
    let mut unanswered = Unanswered {
        slot: &slot,
        answered: false,
    };
    let id = slot.profile.id;

    // The client this check builds reports to the server's counters, if any, and
    // to a watcher of its own for this portal falling silent.
    let silence = Arc::new(Silence::new(&slot));
    let watching: Arc<dyn TransportObserver> = Arc::clone(&silence) as Arc<dyn TransportObserver>;
    let observer: Arc<dyn TransportObserver> = match &checker.watchers.transport {
        Some(transport) => Arc::new(Observers::new().with(Arc::clone(transport)).with(watching)),
        None => watching,
    };
    let outcome = tokio::time::timeout(
        CHECK_BUDGET,
        checker.connector.connect(slot.profile, observer),
    )
    .await
    .unwrap_or_else(|_| {
        Err(format!(
            "no answer within {} minutes",
            CHECK_BUDGET.as_secs() / 60
        ))
    });
    let checked_at = SystemClock.now_unix();

    let mut previous = PortalStatus::Connecting;
    match outcome {
        Ok(client) => {
            // A refresh that finds a different list, long after this check, updates the
            // portal's status and goes through the same watcher a check does, so a change
            // in a running server is reported as capability drift like one across a
            // restart (#281). Weak: the client lives inside the slot.
            let changed_slot = Arc::downgrade(&slot);
            let on_available = checker.watchers.on_available.clone();
            let client = client.with_capability_observer(Arc::new(move |_before, after| {
                let Some(slot) = changed_slot.upgrade() else {
                    return;
                };
                slot.live.send_modify(|live| {
                    if matches!(live.status, PortalStatus::Available(_)) {
                        live.status = PortalStatus::Available(Box::new(after.clone()));
                    }
                });
                if let Some(observe) = &on_available {
                    observe(&slot.profile, after);
                }
            }));
            let capabilities = (*client.capabilities()).clone();
            let from_list = client.without_asking().map(Arc::new);
            slot.live.send_modify(|live| {
                previous = std::mem::replace(
                    &mut live.status,
                    PortalStatus::Available(Box::new(capabilities.clone())),
                );
                live.client = Some(Arc::new(client));
                live.silence = Some(Arc::clone(&silence));
                live.from_list = from_list;
                live.checked_at = Some(checked_at);
                live.checking = false;
                live.finished = Instant::now();
            });
            unanswered.answered = true;

            if let PortalStatus::Unavailable(reason) = &previous {
                tracing::info!(
                    portal = %id,
                    previously = %reason,
                    "portal recovered: it answered a re-check after being unavailable"
                );
            } else {
                tracing::info!(
                    portal = %id,
                    ckan_version = capabilities.ckan_version.as_deref().unwrap_or("unreported"),
                    datastore = capabilities.datastore,
                    "portal available"
                );
            }
            if let Some(observe) = &checker.watchers.on_available {
                observe(&slot.profile, &capabilities);
            }
        }
        Err(reason) => {
            slot.live.send_modify(|live| {
                previous =
                    std::mem::replace(&mut live.status, PortalStatus::Unavailable(reason.clone()));
                live.client = None;
                live.silence = None;
                live.checked_at = Some(checked_at);
                live.checking = false;
                live.finished = Instant::now();
            });
            unanswered.answered = true;

            // Warn once, when it goes down, not every five minutes while it stays
            // down: openculture was unreachable for weeks, and a warning a minute
            // apart for weeks is a log nobody reads.
            if matches!(previous, PortalStatus::Unavailable(_)) {
                tracing::info!(portal = %id, reason, "portal still unavailable");
            } else {
                tracing::warn!(
                    portal = %id,
                    reason,
                    "portal unavailable; continuing without it, and checking again in five minutes"
                );
            }
        }
    }
}

/// Re-check unavailable portals until the registry is dropped.
async fn recheck_on_a_timer(slots: Vec<Weak<Slot>>, checker: Checker) {
    loop {
        tokio::time::sleep(jittered(TIMER_TICK)).await;
        let mut alive = false;
        for weak in &slots {
            let Some(slot) = weak.upgrade() else {
                continue;
            };
            alive = true;
            if slot.claim_check_if_due(Instant::now()) {
                tokio::spawn(check(slot, checker.clone()));
            }
        }
        if !alive {
            return;
        }
    }
}

/// Log once every portal's first check has finished.
async fn report_when_settled(mut receivers: Vec<watch::Receiver<Live>>) {
    for receiver in &mut receivers {
        // An error means the registry was dropped; there is nothing to report.
        if receiver
            .wait_for(|live| !matches!(live.status, PortalStatus::Connecting))
            .await
            .is_err()
        {
            return;
        }
    }
    let total = receivers.len();
    let available = receivers
        .iter()
        .filter(|receiver| receiver.borrow().status.is_available())
        .count();
    // A refused portal was never checked: it is not one that failed its check (#256).
    let refused = receivers
        .iter()
        .filter(|receiver| matches!(receiver.borrow().status, PortalStatus::Refused(_)))
        .count();
    if available == 0 {
        tracing::error!(
            total,
            refused,
            "no portal answered its first check; serving diagnostics, and checking again every five minutes (a refused portal is not checked)"
        );
    } else {
        tracing::info!(available, refused, total, "portal registry ready");
    }
}

/// `base`, give or take a tenth, so that processes started together do not
/// check the same portal in step.
fn jittered(base: Duration) -> Duration {
    use std::hash::{BuildHasher as _, Hasher as _};
    let random = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    let tenth = base / 10;
    let spread = u64::try_from(tenth.as_millis())
        .unwrap_or(0)
        .saturating_mul(2)
        .saturating_add(1);
    base.saturating_sub(tenth)
        .saturating_add(Duration::from_millis(random % spread))
}

/// The configured portals, and what is known about each.
///
/// Shared by every session of a process. The statuses change as portals are
/// checked again, which is process state about the upstream, not session state:
/// the 2026-07-28 stateless core asks that no request depend on an earlier one
/// from the same client, and none does.
pub struct PortalRegistry {
    slots: BTreeMap<PortalId, Arc<Slot>>,
    checker: Checker,
}

impl fmt::Debug for PortalRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PortalRegistry")
            .field("portals", &self.slots.keys().collect::<Vec<_>>())
            .field("available", &self.available_count())
            .finish_non_exhaustive()
    }
}

impl PortalRegistry {
    /// [`connect`](Self::connect) over every portal — a convenience, nothing more.
    ///
    /// Kept because it is a reasonable thing for a downstream caller to want —
    /// these crates are published — but nothing in this workspace uses it. The
    /// binaries call [`start`](Self::start) through `serve`.
    pub async fn connect_all() -> Self {
        Self::connect(&PortalId::ALL).await
    }

    /// Start checking `ids`, and wait until each has answered or failed once.
    ///
    /// For callers that want every portal's first answer before they go on: the
    /// live tests, and a tool built on this crate that is not a server. A server
    /// should call [`start`](Self::start), which does not make `initialize` wait.
    ///
    /// # Panics
    ///
    /// Outside a Tokio runtime, as [`start`](Self::start).
    pub async fn connect(ids: &[PortalId]) -> Self {
        let registry = Self::start(ids);
        registry.settled().await;
        registry
    }

    /// Start checking `ids` in the background and return at once.
    ///
    /// Every portal starts as [`PortalStatus::Connecting`]. One that fails its
    /// check is checked again every [`RECHECK_EVERY`] until the registry is
    /// dropped. See the module documentation.
    ///
    /// # Panics
    ///
    /// Outside a Tokio runtime: the checks are spawned onto the current one.
    #[must_use]
    pub fn start(ids: &[PortalId]) -> Self {
        Self::start_watched(ids, Watchers::default())
    }

    /// As [`start`](Self::start), reporting to `watchers`: portals found available,
    /// and every request the portals' clients make.
    ///
    /// # Panics
    ///
    /// Outside a Tokio runtime, as [`start`](Self::start).
    #[must_use]
    pub fn start_watched(ids: &[PortalId], watchers: Watchers) -> Self {
        Self::start_refusing(
            ids,
            Arc::new(Network),
            watchers,
            true,
            tn_http::plaintext_refused(),
        )
    }

    /// A registry over clients the caller has built: for a test serving a portal of its
    /// own, or a program embedding the server with a client configured differently.
    ///
    /// Each portal in `clients` is checked once, by being handed its client, so it is
    /// available as soon as the check task has run (await [`Self::client`] or watch
    /// [`Self::snapshot`]). Nothing re-checks it on a timer. The clients' requests are not
    /// watched for a portal that stops answering, because the registry did not build
    /// them; [`Self::went_unanswered`] still counts.
    ///
    /// # Panics
    ///
    /// Outside a Tokio runtime, as [`start`](Self::start).
    #[must_use]
    pub fn from_clients(clients: BTreeMap<PortalId, CkanClient>) -> Self {
        let ids: Vec<PortalId> = clients.keys().copied().collect();
        Self::start_with(
            &ids,
            Arc::new(Prepared(clients)),
            Watchers::default(),
            false,
        )
    }

    /// The constructor the others share, with the network and the timer
    /// replaceable for tests. Plaintext is not refused: see [`Self::start_refusing`].
    pub(crate) fn start_with(
        ids: &[PortalId],
        connector: Arc<dyn Connector>,
        watchers: Watchers,
        timer: bool,
    ) -> Self {
        Self::start_refusing(ids, connector, watchers, timer, false)
    }

    /// As [`Self::start_with`], with `refuse_plaintext` deciding whether a portal that
    /// serves no HTTPS is refused rather than checked. [`Self::start`] passes the
    /// process's `TN_REFUSE_PLAINTEXT`; a test passes what it is testing.
    pub(crate) fn start_refusing(
        ids: &[PortalId],
        connector: Arc<dyn Connector>,
        watchers: Watchers,
        timer: bool,
        refuse_plaintext: bool,
    ) -> Self {
        let checker = Checker {
            connector,
            watchers,
        };
        let now = Instant::now();
        let slots: BTreeMap<PortalId, Arc<Slot>> = ids
            .iter()
            .map(|id| (*id, Arc::new(Slot::connecting(PortalProfile::of(*id), now))))
            .collect();

        if !slots.is_empty() {
            for slot in slots.values() {
                if refuse_plaintext && slot.profile.is_plaintext() {
                    tracing::warn!(
                        portal = %slot.profile.id,
                        "this portal serves no HTTPS and this deployment refuses plaintext \
                         (remote mode does unless TN_REFUSE_PLAINTEXT=0): it will not be contacted"
                    );
                    slot.live.send_modify(|live| {
                        live.status = PortalStatus::Refused(
                            "this portal serves no HTTPS, and this deployment refuses \
                             plaintext HTTP (TN_REFUSE_PLAINTEXT: remote mode refuses by default, \
                             `TN_REFUSE_PLAINTEXT=0` allows it)"
                                .to_owned(),
                        );
                        live.checking = false;
                    });
                    continue;
                }
                tokio::spawn(check(Arc::clone(slot), checker.clone()));
            }
            tokio::spawn(report_when_settled(
                slots.values().map(|slot| slot.live.subscribe()).collect(),
            ));
            if timer {
                tokio::spawn(recheck_on_a_timer(
                    slots.values().map(Arc::downgrade).collect(),
                    checker.clone(),
                ));
            }
        }

        Self { slots, checker }
    }

    /// Wait until every portal's first check has finished.
    pub async fn settled(&self) {
        for slot in self.slots.values() {
            let mut receiver = slot.live.subscribe();
            // Cannot fail: `self` holds the sender.
            let _ = receiver
                .wait_for(|live| !matches!(live.status, PortalStatus::Connecting))
                .await;
        }
    }

    /// As [`settled`](Self::settled), giving up after `limit`.
    pub async fn settled_within(&self, limit: Duration) {
        let _ = tokio::time::timeout(limit, self.settled()).await;
    }

    /// Every configured portal as last checked, in [`PortalId::ALL`] order.
    ///
    /// Fixed order, not map order, so the listing a model sees is stable and
    /// matches the documented sequence.
    #[must_use]
    pub fn snapshot(&self) -> Vec<PortalSnapshot> {
        PortalId::ALL
            .into_iter()
            .filter_map(|id| self.slots.get(&id))
            .map(|slot| {
                let live = slot.live.borrow();
                PortalSnapshot {
                    profile: slot.profile,
                    status: live.status.clone(),
                    checked_at: live.checked_at,
                }
            })
            .collect()
    }

    /// The configured portals, in [`PortalId::ALL`] order.
    #[must_use]
    pub fn ids(&self) -> Vec<PortalId> {
        PortalId::ALL
            .into_iter()
            .filter(|id| self.slots.contains_key(id))
            .collect()
    }

    /// How many portals answered their last check.
    #[must_use]
    pub fn available_count(&self) -> usize {
        self.slots
            .values()
            .filter(|slot| slot.live.borrow().status.is_available())
            .count()
    }

    /// Count a request to `id` that a tool abandoned, after `waited`, before it was
    /// answered, towards marking the portal as one that has stopped answering.
    ///
    /// For a tool with a budget of its own. `search` asks every portal at once and gives
    /// each twenty seconds; a portal that accepts the connection and never answers is cut
    /// off there, long before its client's retries run out, and the client never reports
    /// a failure. Before this, a client that only searched never got such a portal marked
    /// unavailable, and every search waited out its budget for it. Counted like a request
    /// that failed after its retries, against the same [`STOPPED_AFTER`], and reset by the
    /// same answers.
    ///
    /// Does nothing for a portal that is not available: there is no client to count for.
    pub fn went_unanswered(&self, id: PortalId, waited: Duration) {
        let Some(slot) = self.slots.get(&id) else {
            return;
        };
        // Cloned out first: counting can mark the slot unavailable, which writes to the
        // channel this borrow reads.
        let silence = slot.live.borrow().silence.clone();
        if let Some(silence) = silence {
            silence.unanswered(&format!(
                "was abandoned after {} s without an answer",
                waited.as_secs()
            ));
        }
    }

    /// A refusal of a portal this server does not front, saying which it does.
    ///
    /// Nine tools read one fixed portal. A single-portal binary no longer lists the ones
    /// tied to a portal it lacks (TOOL-06), so this now reaches a model that named a
    /// `portal` the server does not front, or the bundle with a portal missing. It
    /// said only "not configured on this server", which as a protocol error many
    /// clients did not show the model; as the tool error it is since M11, it has to say
    /// what to do: name the portal this server does serve, and where the others are.
    fn not_served(&self, id: PortalId) -> ToolFailure {
        let served: Vec<String> = self.ids().iter().map(|p| format!("`{p}`")).collect();
        let served = if served.is_empty() {
            "no portal".to_owned()
        } else {
            served.join(", ")
        };
        ToolFailure::new(
            ToolErrorKind::InvalidArguments,
            format!("portal `{id}` is not served here: this server fronts {served}"),
        )
        .suggesting(format!(
            "Pass a portal this server fronts ({served}) where the tool takes one; a tool \
             that always reads `{id}` needs `tn-opendata-mcp`, which fronts every portal."
        ))
    }

    /// The client for a portal.
    ///
    /// Starts a check first if the portal is unavailable and due one. Waits up to
    /// [`WAIT_FOR_CHECK`] for a portal's first check, and up to
    /// [`WAIT_FOR_RECHECK`] for a re-check this call started; a re-check someone
    /// else started is not waited for. See the module documentation.
    ///
    /// # Errors
    ///
    /// [`ToolFailure`] with [`ToolErrorKind::PortalUnavailable`] carrying the
    /// last check's reason, and — when other portals are up — naming them. A
    /// model told only "unavailable" gives up; one told "unavailable, but
    /// data-gov-tn harvests this portal" does not.
    /// [`ToolErrorKind::InvalidArguments`] for a portal this server does not
    /// front.
    pub async fn client(&self, id: PortalId) -> Result<Arc<CkanClient>, ToolFailure> {
        let slot = self.slots.get(&id).ok_or_else(|| self.not_served(id))?;

        let claimed = slot.claim_check_if_due(Instant::now());
        if claimed {
            tokio::spawn(check(Arc::clone(slot), self.checker.clone()));
        }

        let mut receiver = slot.live.subscribe();
        let wait = {
            let live = receiver.borrow();
            match (&live.status, live.checking) {
                (PortalStatus::Connecting, true) => Some(WAIT_FOR_CHECK),
                (_, true) if claimed => Some(WAIT_FOR_RECHECK),
                _ => None,
            }
        };
        if let Some(limit) = wait {
            // Bounded, and either way the answer is read below: a check that
            // finished in time is used, and one still running is reported.
            let _ = tokio::time::timeout(limit, receiver.wait_for(|live| !live.checking)).await;
        }

        let (client, status, checked_at, checking, started) = {
            let live = receiver.borrow();
            (
                live.client.clone(),
                live.status.clone(),
                live.checked_at,
                live.checking,
                live.started,
            )
        };

        match (client, status) {
            (Some(client), _) => Ok(client),
            (None, PortalStatus::Connecting) => Err(self.with_alternatives(
                id,
                format!(
                    "portal `{id}` has not answered yet: its first check started {} s ago and is \
                     still running. Try again in a minute.",
                    started.elapsed().as_secs()
                ),
            )),
            (None, PortalStatus::Unavailable(reason)) => {
                let when = checked_at.map_or_else(String::new, |at| {
                    format!(", {} s ago", SystemClock.now_unix().saturating_sub(at))
                });
                let next = if checking {
                    "It is being checked again now."
                } else {
                    "It is checked again every five minutes."
                };
                Err(self.with_alternatives(
                    id,
                    format!(
                        "portal `{id}` did not answer when last checked{when}: {reason}. {next}"
                    ),
                ))
            }
            // This family's own refusal, not the portal's state: not retryable, and said
            // as the same refusal a request to it would get.
            (None, PortalStatus::Refused(_)) => {
                let host =
                    url::Url::parse(self.slots.get(&id).map_or("", |slot| slot.profile.base_url))
                        .ok()
                        .and_then(|base| base.host_str().map(str::to_owned))
                        .unwrap_or_else(|| id.to_string());
                Err(tn_http::HttpError::PlaintextRefused { host }.into())
            }
            // Unreachable in practice: a portal is Available exactly when it
            // has a client. Reported rather than asserted so a future edit that
            // breaks the pairing surfaces as an error, not a panic.
            (None, PortalStatus::Available(_)) => Err(ToolFailure::new(
                ToolErrorKind::Internal,
                format!("portal `{id}` is marked available but has no client"),
            )),
        }
    }

    /// [`Self::client`], for a question about a portal's list of datasets: a search, its
    /// themes, its publishers.
    ///
    /// Where the program holds that list, a silent portal is answered for from it. The wait is
    /// the same as [`Self::client`]'s, because a portal that answers has a newer list.
    ///
    /// # Errors
    ///
    /// As [`Self::client`], for a portal whose list is not held, and for one this deployment
    /// does not contact.
    pub async fn for_list(&self, id: PortalId) -> Result<Arc<CkanClient>, ToolFailure> {
        self.client(id).await.or_else(|failure| {
            let held = || self.slots.get(&id)?.live.borrow().from_list.clone();
            match failure.kind() {
                ToolErrorKind::PortalUnavailable => held().ok_or(failure),
                _ => Err(failure),
            }
        })
    }

    /// [`Self::client`], for a shortcut: a tool that reads resources pinned on one portal
    /// and takes no `portal` argument — the culture, transport and agriculture tools.
    ///
    /// Their resources are read by id on that portal, so when it is down there is nowhere
    /// else to send the call. [`Self::client`]'s suggestion — try the national catalog, or
    /// one of the portals still up — is right for a tool that takes `portal` and wrong for
    /// these: since TOOL-08 a `portal` sent to them is refused, and before it was ignored.
    /// `find_transport_stops` gave that advice for nine weeks while
    /// `catalogue-data.transport.tn` was dark (TOOL-02). An outage now says there is no
    /// fallback, and where the reason is.
    ///
    /// # Errors
    ///
    /// As [`Self::client`], with that suggestion replaced for
    /// [`ToolErrorKind::PortalUnavailable`].
    pub async fn pinned(&self, id: PortalId) -> Result<Arc<CkanClient>, ToolFailure> {
        self.client(id).await.map_err(|failure| {
            if failure.kind() == ToolErrorKind::PortalUnavailable {
                // No portal to name in the payload either: the advice is that there is none.
                failure
                    .with_alternative_portals(Vec::<String>::new())
                    .suggesting(format!(
                        "This tool reads resources pinned on `{id}`, and no other portal serves \
                     them, so there is no other portal to try. `list_portals` says why `{id}` \
                     is unavailable and when it was last checked. \
                     `search_tunisian_open_data` may find related datasets on another \
                     portal, but not these resources."
                    ))
            } else {
                failure
            }
        })
    }

    /// [`Self::client`], for `fetch`, whose only argument is an id naming the portal.
    ///
    /// `fetch` cannot be sent elsewhere — an id resolved against another portal is
    /// refused — so [`Self::client`]'s "try portal `data-gov-tn`" was advice it could not
    /// follow, as it was for the shortcuts ([`Self::pinned`], review CODE-04).
    ///
    /// # Errors
    ///
    /// As [`Self::client`], with that suggestion replaced for
    /// [`ToolErrorKind::PortalUnavailable`].
    pub async fn for_document(&self, id: PortalId) -> Result<Arc<CkanClient>, ToolFailure> {
        self.client(id).await.map_err(|failure| {
            if failure.kind() == ToolErrorKind::PortalUnavailable {
                failure
                    .with_alternative_portals(Vec::<String>::new())
                    .suggesting(format!(
                        "This document is on `{id}`, and `fetch` reads it only there. Try again \
                     later; or `search` again, because the national catalog's copy of a \
                     harvested dataset, where there is one, has an id of its own."
                    ))
            } else {
                failure
            }
        })
    }

    /// The profile for a portal, whether or not it is reachable.
    #[must_use]
    pub fn profile(&self, id: PortalId) -> Option<&PortalProfile> {
        self.slots.get(&id).map(|slot| &slot.profile)
    }

    /// Whether a portal answered its last check.
    fn is_up(&self, id: PortalId) -> bool {
        self.slots
            .get(&id)
            .is_some_and(|slot| slot.live.borrow().status.is_available())
    }

    /// A `portal_unavailable` failure, pointing at whatever can stand in.
    fn with_alternatives(&self, id: PortalId, message: String) -> ToolFailure {
        // Every other portal that answered its last check, national catalog first: the same
        // set the prose names, as ids a client can read without parsing a sentence (#155).
        let reachable: Vec<&str> = std::iter::once(PortalId::DataGovTn)
            .chain(
                PortalId::ALL
                    .into_iter()
                    .filter(|p| *p != PortalId::DataGovTn),
            )
            .filter(|other| *other != id && self.is_up(*other))
            .map(PortalId::as_str)
            .collect();
        let failure = ToolFailure::new(ToolErrorKind::PortalUnavailable, message)
            .with_alternative_portals(reachable);

        // The national catalog harvests the sector portals, so it is a genuine
        // alternative rather than a consolation.
        if self.is_up(PortalId::DataGovTn) && id != PortalId::DataGovTn {
            return failure.suggesting(
                "Try portal `data-gov-tn`: the national catalog harvests the sector portals, \
                 so it usually holds a copy of the same datasets.",
            );
        }

        let others: Vec<&str> = PortalId::ALL
            .into_iter()
            .filter(|other| *other != id && self.is_up(*other))
            .map(PortalId::as_str)
            .collect();
        if others.is_empty() {
            failure
        } else {
            failure.suggesting(format!("Portals still reachable: {}.", others.join(", ")))
        }
    }
}

/// What answers for a portal from the list this program was published with, before the portal
/// has answered anything. `None` for a portal whose list is not in the program.
///
/// A list that does not read is the same as none here: the portal's check reads it too and
/// reports why it cannot.
fn list_published_with_the_program(profile: &PortalProfile) -> Option<Arc<CkanClient>> {
    if !profile.reads_open_routes() {
        return None;
    }
    let config = profile.client_config().ok()?;
    let client = CkanClient::with_known_capabilities(config, Capabilities::default()).ok()?;
    client.without_asking().map(Arc::new)
}

/// Connect to one portal, flattening every failure into a readable reason.
async fn connect_one(
    profile: &PortalProfile,
    observer: Arc<dyn TransportObserver>,
) -> Result<CkanClient, String> {
    // `describe_with_causes`, not `to_string()`. This string is what
    // `list_portals` reports as `unavailable_reason`, and that tool exists to
    // answer *why* a portal cannot be reached. `to_string()` on a `thiserror`
    // type prints only the outermost message, so the answer used to be
    // "transport failure contacting catalog.agridata.tn after 5 attempt(s)" —
    // a restatement of the question — while the captured `#[source]` said
    // "invalid peer certificate: NameConstraintViolation", which is actionable.
    let mut config = profile
        .client_config()
        .map_err(|e| tn_mcp_common::describe_with_causes(&e))?;
    config.http.observer = Some(observer);
    CkanClient::connect(config)
        .await
        .map_err(|e| tn_mcp_common::describe_with_causes(&e))
}

#[cfg(test)]
pub(crate) mod tests {
    #![allow(
        clippy::expect_used,
        clippy::unwrap_used,
        clippy::panic,
        clippy::indexing_slicing
    )]

    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// A stand-in for the network: answers with the next scripted outcome, and
    /// counts how often it was asked.
    pub(crate) struct Scripted {
        outcomes: Mutex<Vec<Outcome>>,
        pub(crate) asked: AtomicUsize,
        /// The observer each check handed over, newest last, so a test can play
        /// the client's part.
        pub(crate) observers: Mutex<Vec<Arc<dyn TransportObserver>>>,
    }

    /// One scripted answer.
    #[derive(Clone, Copy)]
    pub(crate) enum Outcome {
        Up,
        Down,
        /// Fails after this many seconds, as a portal does that accepts the
        /// connection and lets every attempt time out.
        DownAfter(u64),
        /// Never answers.
        Hang,
        Panic,
    }

    impl Scripted {
        /// Answers `outcomes` in order, then repeats the last.
        pub(crate) fn new(outcomes: &[Outcome]) -> Arc<Self> {
            let mut outcomes = outcomes.to_vec();
            outcomes.reverse();
            Arc::new(Self {
                outcomes: Mutex::new(outcomes),
                asked: AtomicUsize::new(0),
                observers: Mutex::new(Vec::new()),
            })
        }

        /// The observer the latest check handed over.
        pub(crate) fn observer(&self) -> Arc<dyn TransportObserver> {
            Arc::clone(self.observers.lock().unwrap().last().expect("a check ran"))
        }

        pub(crate) fn asked(&self) -> usize {
            self.asked.load(Ordering::SeqCst)
        }
    }

    impl Connector for Scripted {
        fn connect(&self, profile: PortalProfile, observer: Arc<dyn TransportObserver>) -> Attempt {
            self.asked.fetch_add(1, Ordering::SeqCst);
            self.observers.lock().unwrap().push(Arc::clone(&observer));
            let outcome = {
                let mut outcomes = self.outcomes.lock().unwrap();
                if outcomes.len() > 1 {
                    outcomes.pop().unwrap()
                } else {
                    *outcomes.last().unwrap()
                }
            };
            Box::pin(async move {
                match outcome {
                    Outcome::Up => {
                        let mut config = profile.client_config().map_err(|e| e.to_string())?;
                        config.http.observer = Some(observer);
                        CkanClient::with_known_capabilities(config, Capabilities::default())
                            .map_err(|e| e.to_string())
                    }
                    Outcome::Down => Err("connection refused".to_owned()),
                    Outcome::DownAfter(seconds) => {
                        tokio::time::sleep(Duration::from_secs(seconds)).await;
                        Err("operation timed out".to_owned())
                    }
                    Outcome::Hang => std::future::pending().await,
                    Outcome::Panic => panic!("a connector that panics"),
                }
            })
        }
    }

    /// A registry whose portals are checked by `connector`, with the timer on or
    /// off.
    pub(crate) fn scripted(
        ids: &[PortalId],
        connector: &Arc<Scripted>,
        timer: bool,
    ) -> PortalRegistry {
        let connector: Arc<dyn Connector> = connector.clone();
        PortalRegistry::start_with(ids, connector, Watchers::default(), timer)
    }

    /// Wait for every portal's first check, failing rather than hanging if one
    /// never finishes: a check left running for ever is one of the defects
    /// these tests exist to catch.
    pub(crate) async fn settle(reg: &PortalRegistry) {
        tokio::time::timeout(Duration::from_secs(60), reg.settled())
            .await
            .expect("every portal's first check finished");
    }

    /// A registry with hand-set statuses, so the degradation logic can be
    /// tested without a network or a check running.
    fn registry(states: &[(PortalId, bool)]) -> PortalRegistry {
        let now = Instant::now();
        let slots = states
            .iter()
            .map(|(id, up)| {
                let status = if *up {
                    PortalStatus::Available(Box::default())
                } else {
                    PortalStatus::Unavailable("connection reset".to_owned())
                };
                let slot = Slot {
                    profile: PortalProfile::of(*id),
                    live: watch::Sender::new(Live {
                        status,
                        client: None,
                        silence: None,
                        from_list: None,
                        checked_at: Some(0),
                        checking: false,
                        started: now,
                        finished: now,
                    }),
                };
                (*id, Arc::new(slot))
            })
            .collect();
        PortalRegistry {
            slots,
            checker: Checker {
                connector: Scripted::new(&[Outcome::Down]),
                watchers: Watchers::default(),
            },
        }
    }

    fn suggestion(err: ToolFailure) -> Option<String> {
        let response = err.into_tool_response().expect("a readable tool error");
        let tn_mcp_common::rmcp::model::CallToolResponse::Complete(result) = response else {
            unreachable!("tool errors complete")
        };
        tn_mcp_common::failure_payload(&result).and_then(|v| {
            v.get("suggestion")
                .and_then(|s| s.as_str())
                .map(str::to_owned)
        })
    }

    fn payload(err: ToolFailure) -> tn_mcp_common::rmcp::model::JsonObject {
        let response = err.into_tool_response().expect("a readable tool error");
        let tn_mcp_common::rmcp::model::CallToolResponse::Complete(result) = response else {
            unreachable!("tool errors complete")
        };
        tn_mcp_common::failure_payload(&result)
            .expect("an error payload")
            .clone()
    }

    /// #155: the portals that can stand in are ids in the payload, and absent when none can.
    #[tokio::test]
    async fn a_down_portal_names_the_reachable_ones_as_a_field_and_none_when_none_is_up() {
        let reg = registry(&[
            (PortalId::DataGovTn, true),
            (PortalId::Agridata, true),
            (PortalId::Transport, false),
        ]);
        let fields = payload(reg.client(PortalId::Transport).await.unwrap_err());
        assert_eq!(
            fields["alternative_portals"],
            serde_json::json!(["data-gov-tn", "agridata"])
        );

        let reg = registry(&[(PortalId::Transport, false)]);
        let fields = payload(reg.client(PortalId::Transport).await.unwrap_err());
        assert!(!fields.contains_key("alternative_portals"), "{fields:?}");

        // A shortcut has no other portal to send the call to, so it names none.
        let reg = registry(&[(PortalId::DataGovTn, true), (PortalId::Transport, false)]);
        let fields = payload(reg.pinned(PortalId::Transport).await.unwrap_err());
        assert!(!fields.contains_key("alternative_portals"), "{fields:?}");
    }

    #[tokio::test]
    async fn a_down_portal_points_at_the_harvester_that_has_a_copy() {
        let reg = registry(&[(PortalId::DataGovTn, true), (PortalId::Transport, false)]);
        let err = reg.client(PortalId::Transport).await.unwrap_err();

        assert_eq!(err.kind(), ToolErrorKind::PortalUnavailable);
        assert!(
            err.message().contains("connection reset"),
            "{}",
            err.message()
        );
        let suggestion = suggestion(err).expect("a suggestion");
        assert!(suggestion.contains("data-gov-tn"), "{suggestion}");
    }

    /// TOOL-02: a shortcut takes no `portal`, so an outage must not tell the model to
    /// send one, whichever portals are still up.
    #[tokio::test]
    async fn a_shortcut_over_a_down_portal_offers_no_portal_to_try() {
        for others in [
            &[(PortalId::DataGovTn, true)][..],
            &[(PortalId::Agridata, true), (PortalId::Openculture, true)][..],
            &[][..],
        ] {
            let mut portals = vec![(PortalId::Transport, false)];
            portals.extend_from_slice(others);
            let reg = registry(&portals);
            let err = reg.pinned(PortalId::Transport).await.unwrap_err();
            assert_eq!(err.kind(), ToolErrorKind::PortalUnavailable);
            assert!(
                err.message().contains("connection reset"),
                "{}",
                err.message()
            );
            let suggestion = suggestion(err).expect("a suggestion");
            assert!(!suggestion.contains("Try portal"), "{suggestion}");
            assert!(!suggestion.contains("still reachable"), "{suggestion}");
            assert!(
                suggestion.contains("no other portal to try"),
                "{suggestion}"
            );
        }
        // A portal this binary does not front is still an argument error.
        let reg = registry(&[(PortalId::Agridata, true)]);
        let err = reg.pinned(PortalId::Transport).await.unwrap_err();
        assert_eq!(err.kind(), ToolErrorKind::InvalidArguments);
    }

    #[tokio::test]
    async fn when_the_harvester_itself_is_down_the_remaining_portals_are_named() {
        let reg = registry(&[
            (PortalId::DataGovTn, false),
            (PortalId::Agridata, true),
            (PortalId::Openculture, true),
        ]);
        let err = reg.client(PortalId::DataGovTn).await.unwrap_err();
        let suggestion = suggestion(err).expect("a suggestion");
        assert!(suggestion.contains("agridata"), "{suggestion}");
        assert!(suggestion.contains("openculture"), "{suggestion}");
    }

    #[tokio::test]
    async fn with_everything_down_no_false_alternative_is_offered() {
        let reg = registry(&[(PortalId::DataGovTn, false), (PortalId::Agridata, false)]);
        let err = reg.client(PortalId::Agridata).await.unwrap_err();
        assert!(
            suggestion(err).is_none(),
            "pointing at a portal that is also down wastes a call"
        );
    }

    #[tokio::test]
    async fn an_unconfigured_portal_is_an_argument_error_not_an_outage() {
        // The per-portal binaries configure one portal each. Asking those for a
        // sibling is a caller mistake, not a portal being down.
        let reg = registry(&[(PortalId::Agridata, true)]);
        let err = reg.client(PortalId::Transport).await.unwrap_err();
        assert_eq!(err.kind(), ToolErrorKind::InvalidArguments);
        assert!(
            !err.kind().is_protocol_error(),
            "the model can fix this by naming a portal this binary serves, so it is told"
        );
        assert!(
            err.message().contains("`agridata`"),
            "the refusal names the portal this server does serve: {}",
            err.message()
        );
        assert!(
            err.suggestion()
                .unwrap_or_default()
                .contains("tn-opendata-mcp"),
            "and where the others are: {:?}",
            err.suggestion()
        );
    }

    #[test]
    fn entries_come_back_in_the_documented_order_not_map_order() {
        let reg = registry(&[
            (PortalId::Openculture, true),
            (PortalId::DataGovTn, true),
            (PortalId::Transport, false),
            (PortalId::Agridata, true),
        ]);
        let ids: Vec<_> = reg
            .snapshot()
            .into_iter()
            .map(|p| p.profile.id.as_str())
            .collect();
        assert_eq!(ids, ["data-gov-tn", "agridata", "transport", "openculture"]);
        assert_eq!(reg.available_count(), 3);
    }

    // ------------------------------------------------- checked in the background

    #[tokio::test(start_paused = true)]
    async fn the_registry_is_ready_before_any_portal_has_answered() {
        // CODE-08. The connector never answers; building the registry must not
        // wait for it, and each portal must say it is still connecting.
        let connector = Scripted::new(&[Outcome::Hang]);
        let started = Instant::now();
        let reg = scripted(&PortalId::ALL, &connector, false);
        assert_eq!(started.elapsed(), Duration::ZERO, "start must not wait");

        tokio::task::yield_now().await;
        assert_eq!(
            connector.asked(),
            PortalId::ALL.len(),
            "every portal is being checked"
        );
        for portal in reg.snapshot() {
            assert!(
                matches!(portal.status, PortalStatus::Connecting),
                "{:?}",
                portal.status
            );
            assert_eq!(portal.checked_at, None);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_call_waits_a_little_for_a_portal_still_connecting_then_is_told_to_retry() {
        let connector = Scripted::new(&[Outcome::Hang]);
        let reg = scripted(&[PortalId::Agridata], &connector, false);

        let asked = Instant::now();
        let err = reg.client(PortalId::Agridata).await.unwrap_err();
        assert_eq!(asked.elapsed(), WAIT_FOR_CHECK, "waits, but only so long");
        assert_eq!(err.kind(), ToolErrorKind::PortalUnavailable);
        assert!(err.is_retryable());
        assert!(
            err.message().contains("has not answered yet"),
            "{}",
            err.message()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_call_made_while_a_healthy_portal_connects_gets_its_client() {
        let connector = Scripted::new(&[Outcome::Up]);
        let reg = scripted(&[PortalId::Agridata], &connector, false);
        // No settling first: the call itself waits for the check.
        let client = reg.client(PortalId::Agridata).await;
        assert!(client.is_ok(), "{:?}", client.err());
    }

    #[tokio::test(start_paused = true)]
    async fn a_portal_down_at_startup_comes_back_on_the_timer() {
        // TOOL-09. Down at T0, up when checked again: the timer alone, with no
        // call to prompt it, must find that out within the advertised interval.
        let connector = Scripted::new(&[Outcome::Down, Outcome::Up]);
        let reg = scripted(&[PortalId::Transport], &connector, true);
        settle(&reg).await;
        assert!(matches!(
            reg.snapshot()[0].status,
            PortalStatus::Unavailable(_)
        ));

        tokio::time::sleep(RECHECK_EVERY - Duration::from_secs(1)).await;
        assert_eq!(connector.asked(), 1, "not checked again early");

        tokio::time::sleep(TIMER_TICK + TIMER_TICK / 10 + Duration::from_secs(2)).await;
        assert_eq!(connector.asked(), 2, "checked again once due");
        assert!(reg.snapshot()[0].status.is_available());
        assert!(reg.client(PortalId::Transport).await.is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn a_call_rechecks_a_portal_that_is_due_and_not_before() {
        let connector = Scripted::new(&[Outcome::Down, Outcome::Up]);
        let reg = scripted(&[PortalId::Transport], &connector, false);
        settle(&reg).await;

        // Not due: answered at once from what is known, with no new check.
        let asked = Instant::now();
        let err = reg.client(PortalId::Transport).await.unwrap_err();
        assert_eq!(asked.elapsed(), Duration::ZERO);
        assert!(
            err.message().contains("connection refused"),
            "{}",
            err.message()
        );
        assert_eq!(connector.asked(), 1);

        tokio::time::sleep(RECHECK_EVERY).await;
        assert_eq!(connector.asked(), 1, "the timer is off; only a call checks");

        // Due: the call starts the check, waits for it, and gets the client.
        assert!(reg.client(PortalId::Transport).await.is_ok());
        assert_eq!(connector.asked(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn concurrent_calls_to_a_due_portal_start_one_check() {
        let connector = Scripted::new(&[Outcome::Down]);
        let reg = Arc::new(scripted(&[PortalId::Transport], &connector, false));
        settle(&reg).await;
        tokio::time::sleep(RECHECK_EVERY).await;

        let calls: Vec<_> = (0..5)
            .map(|_| {
                let reg = Arc::clone(&reg);
                tokio::spawn(async move { reg.client(PortalId::Transport).await })
            })
            .collect();
        for call in calls {
            assert!(call.await.unwrap().is_err());
        }
        assert_eq!(connector.asked(), 2, "one startup check, one re-check");
    }

    #[tokio::test(start_paused = true)]
    async fn a_check_that_panics_leaves_the_portal_unavailable_not_checking() {
        let connector = Scripted::new(&[Outcome::Panic, Outcome::Up]);
        let reg = scripted(&[PortalId::Agridata], &connector, false);
        settle(&reg).await;
        assert!(matches!(
            reg.snapshot()[0].status,
            PortalStatus::Unavailable(_)
        ));
        assert!(
            reg.snapshot()[0].checked_at.is_some(),
            "a check that ended, however it ended, has a time"
        );

        // Not stuck: it is due again after the interval, like any failure.
        let asked = Instant::now();
        assert!(reg.client(PortalId::Agridata).await.is_err());
        assert_eq!(asked.elapsed(), Duration::ZERO, "nothing left to wait for");
        tokio::time::sleep(RECHECK_EVERY).await;
        assert!(reg.client(PortalId::Agridata).await.is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn a_portal_whose_checks_take_minutes_is_not_checked_back_to_back() {
        // Found by review: re-checks were paced from when a check started, and a
        // portal that lets five 60 s attempts time out takes five minutes a check,
        // so the next was due the moment one ended. Paced from the end, the next
        // check starts five minutes after the last one gave up.
        let connector = Scripted::new(&[Outcome::DownAfter(4 * 60)]);
        let reg = scripted(&[PortalId::Transport], &connector, true);
        tokio::time::timeout(Duration::from_secs(5 * 60), reg.settled())
            .await
            .expect("the first check ends after four minutes");
        assert_eq!(connector.asked(), 1);

        // Four minutes for the first check, then nearly five idle ones.
        tokio::time::sleep(RECHECK_EVERY - Duration::from_secs(30)).await;
        assert_eq!(
            connector.asked(),
            1,
            "checked again before five minutes had passed since the last check ended"
        );
        tokio::time::sleep(TIMER_TICK * 2).await;
        assert_eq!(connector.asked(), 2, "checked again once due");
    }

    #[tokio::test(start_paused = true)]
    async fn a_call_waits_for_its_own_recheck_briefly_and_for_no_one_elses() {
        // Found by review: every call waited for any running check, so while a
        // known-down portal was being re-checked, each call to it — and every
        // `search` — waited the full ten seconds.
        let connector = Scripted::new(&[Outcome::Down, Outcome::Hang]);
        let reg = scripted(&[PortalId::Transport], &connector, false);
        settle(&reg).await;
        tokio::time::sleep(RECHECK_EVERY).await;

        let first = Instant::now();
        let err = reg.client(PortalId::Transport).await.unwrap_err();
        assert_eq!(
            first.elapsed(),
            WAIT_FOR_RECHECK,
            "the caller that started it"
        );
        assert!(
            err.message().contains("being checked again"),
            "{}",
            err.message()
        );

        let second = Instant::now();
        let err = reg.client(PortalId::Transport).await.unwrap_err();
        assert_eq!(second.elapsed(), Duration::ZERO, "someone else's re-check");
        assert!(
            err.message().contains("connection refused"),
            "{}",
            err.message()
        );
        assert_eq!(connector.asked(), 2, "one re-check, not one per call");
    }

    #[test]
    fn claiming_a_check_is_atomic_across_threads() {
        // The other concurrency test runs on one thread, where no check-then-set
        // could interleave. Here eight threads claim at once, released together.
        //
        // The claims are made ten minutes in the future rather than the check ten
        // minutes in the past: on Windows `Instant` counts from boot, and a CI runner
        // booted less than ten minutes ago cannot go back that far. That failed `main`
        // on 2026-12-08.
        let long_ago = Instant::now();
        let due = long_ago + RECHECK_EVERY * 2;
        let slot = Arc::new(Slot {
            profile: PortalProfile::of(PortalId::Transport),
            live: watch::Sender::new(Live {
                status: PortalStatus::Unavailable("connection refused".to_owned()),
                client: None,
                silence: None,
                from_list: None,
                checked_at: Some(0),
                checking: false,
                started: long_ago,
                finished: long_ago,
            }),
        });
        let start = Arc::new(std::sync::Barrier::new(8));
        let claims: Vec<_> = (0..8)
            .map(|_| {
                let slot = Arc::clone(&slot);
                let start = Arc::clone(&start);
                std::thread::spawn(move || {
                    start.wait();
                    slot.claim_check_if_due(due)
                })
            })
            .collect();
        let won = claims
            .into_iter()
            .map(|claim| claim.join().expect("joined"))
            .filter(|won| *won)
            .count();
        assert_eq!(won, 1);
    }

    fn timed_out() -> HttpError {
        HttpError::UpstreamServerError {
            host: "catalogue-data.transport.tn".to_owned(),
            status: 504,
            attempts: 5,
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_portal_that_stops_answering_is_marked_unavailable_and_checked_again() {
        // TOOL-09's remainder. A portal that answered its check and then stopped
        // stayed available for the life of the process, and every call to it
        // waited out its retries.
        let connector = Scripted::new(&[Outcome::Up]);
        let reg = scripted(&[PortalId::Transport], &connector, false);
        settle(&reg).await;
        let client = connector.observer();

        for _ in 1..STOPPED_AFTER {
            client.gave_up("catalogue-data.transport.tn", &timed_out());
        }
        assert!(
            reg.snapshot()[0].status.is_available(),
            "fewer than {STOPPED_AFTER} failures is a flaky portal, not a stopped one"
        );

        client.gave_up("catalogue-data.transport.tn", &timed_out());
        let PortalStatus::Unavailable(reason) = &reg.snapshot()[0].status else {
            panic!("still available after {STOPPED_AFTER} failures in a row");
        };
        assert!(reason.contains("stopped answering"), "{reason}");
        let err = reg.client(PortalId::Transport).await.unwrap_err();
        assert!(
            err.message().contains("stopped answering"),
            "{}",
            err.message()
        );

        // And it is checked again like any portal that is down.
        tokio::time::sleep(RECHECK_EVERY).await;
        assert!(reg.client(PortalId::Transport).await.is_ok());
        assert_eq!(connector.asked(), 2);
    }

    /// Found live on 2027-01-02: a server started while the culture catalogue was silent refused
    /// every search of it, although the list a search needs was in the program.
    #[tokio::test(start_paused = true)]
    async fn a_silent_portal_is_answered_for_from_its_list_where_one_is_held() {
        let connector = Scripted::new(&[Outcome::Down]);
        let ids = [PortalId::Openculture, PortalId::Transport];
        let reg = scripted(&ids, &connector, false);
        settle(&reg).await;

        let from_list = reg.for_list(PortalId::Openculture).await.expect("a list");
        assert!(from_list.list_state().expect("it holds one").stale);
        assert!(
            reg.client(PortalId::Openculture).await.is_err(),
            "a file or its rows still need the portal"
        );
        assert!(reg.for_list(PortalId::Transport).await.is_err());
        assert!(!reg.snapshot()[0].status.is_available());
    }

    /// The list is as new as the last client had it, not as the program was published with.
    #[tokio::test(start_paused = true)]
    async fn a_portal_that_stops_answering_leaves_its_list_behind() {
        let connector = Scripted::new(&[Outcome::Up, Outcome::Down]);
        let reg = scripted(&[PortalId::Openculture], &connector, false);
        settle(&reg).await;
        let while_up = reg.for_list(PortalId::Openculture).await.expect("up");
        assert!(Arc::ptr_eq(
            &while_up,
            &reg.client(PortalId::Openculture).await.expect("up")
        ));
        let first = reg.slots[&PortalId::Openculture]
            .live
            .borrow()
            .from_list
            .clone();

        for _ in 0..STOPPED_AFTER {
            connector
                .observer()
                .gave_up("www.openculture.gov.tn", &timed_out());
        }
        let silent = reg.for_list(PortalId::Openculture).await.expect("a list");
        assert!(Arc::ptr_eq(&silent, &first.expect("kept")));
        // A failed check later changes nothing about it.
        tokio::time::sleep(RECHECK_EVERY).await;
        let later = reg.for_list(PortalId::Openculture).await.expect("a list");
        assert!(Arc::ptr_eq(&silent, &later));
        assert_eq!(connector.asked(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_in_between_resets_the_count() {
        let connector = Scripted::new(&[Outcome::Up]);
        let reg = scripted(&[PortalId::Transport], &connector, false);
        settle(&reg).await;
        let client = connector.observer();

        for _ in 0..3 {
            for _ in 1..STOPPED_AFTER {
                client.gave_up("catalogue-data.transport.tn", &timed_out());
            }
            client.answered("catalogue-data.transport.tn");
        }
        assert!(reg.snapshot()[0].status.is_available());
    }

    #[tokio::test(start_paused = true)]
    async fn a_portal_that_answers_with_errors_has_not_stopped() {
        // A 404 came from a portal that answered. So did a refusal of a host off
        // the allowlist, which is this client's decision and not the portal's.
        let connector = Scripted::new(&[Outcome::Up]);
        let reg = scripted(&[PortalId::Agridata], &connector, false);
        settle(&reg).await;
        let client = connector.observer();

        for _ in 0..STOPPED_AFTER * 3 {
            client.gave_up(
                "catalog.agridata.tn",
                &HttpError::UpstreamClientError {
                    host: "catalog.agridata.tn".to_owned(),
                    status: 404,
                    body_excerpt: String::new(),
                },
            );
            client.gave_up(
                "evil.example",
                &HttpError::HostNotAllowed {
                    host: "evil.example".to_owned(),
                },
            );
        }
        assert!(reg.snapshot()[0].status.is_available());
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_between_failures_breaks_the_run() {
        // A review finding: a 404 is the portal answering, so it ends a run of
        // failures as a success does. It used to leave the count where it was, and
        // timeout, 404, timeout, 409, timeout marked a portal that had answered twice
        // as one that had stopped.
        let connector = Scripted::new(&[Outcome::Up]);
        let reg = scripted(&[PortalId::Agridata], &connector, false);
        settle(&reg).await;
        let client = connector.observer();
        let not_found = HttpError::UpstreamClientError {
            host: "catalog.agridata.tn".to_owned(),
            status: 404,
            body_excerpt: String::new(),
        };

        for _ in 0..STOPPED_AFTER * 2 {
            for _ in 1..STOPPED_AFTER {
                client.gave_up("catalog.agridata.tn", &timed_out());
            }
            client.gave_up("catalog.agridata.tn", &not_found);
        }
        assert!(reg.snapshot()[0].status.is_available());
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_abandoned_unanswered_counts_like_one_that_failed() {
        // `search` cuts a portal off at its budget, before the client gives up, so the
        // registry is told directly; both kinds of silence make one run.
        let connector = Scripted::new(&[Outcome::Up]);
        let reg = scripted(&[PortalId::Agridata], &connector, false);
        settle(&reg).await;
        let client = connector.observer();

        reg.went_unanswered(PortalId::Agridata, Duration::from_secs(20));
        client.gave_up("catalog.agridata.tn", &timed_out());
        assert!(reg.snapshot()[0].status.is_available());
        reg.went_unanswered(PortalId::Agridata, Duration::from_secs(20));

        let PortalStatus::Unavailable(reason) = &reg.snapshot()[0].status else {
            panic!("three requests in a row without an answer left the portal available");
        };
        assert!(
            reason.contains("stopped answering") && reason.contains("abandoned after 20 s"),
            "{reason}"
        );
        // Unknown and unavailable portals are ignored rather than counted.
        reg.went_unanswered(PortalId::Transport, Duration::from_secs(20));
        reg.went_unanswered(PortalId::Agridata, Duration::from_secs(20));
    }

    #[tokio::test(start_paused = true)]
    async fn the_reason_says_what_the_last_failure_was_underneath() {
        // A review finding: `HttpError::Transport`'s message names the host and the
        // attempts, and its cause — the timeout, the refusal — is in its source.
        // A real one, from a real refused connection: the cause is a `reqwest` error,
        // which nothing outside `reqwest` can build.
        let closed = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let url = url::Url::parse(&format!("http://{}/", closed.local_addr().expect("addr")))
            .expect("url");
        drop(closed);
        let refused = tn_http::PortalClient::with_profile(
            tn_http::TlsProfile::PlaintextHttp,
            tn_http::HostAllowlist::from_hosts([format!(
                "127.0.0.1:{}",
                url.port().expect("port")
            )]),
            tn_http::PortalClientConfig {
                retry: tn_http::RetryPolicy {
                    max_attempts: 1,
                    ..tn_http::RetryPolicy::default()
                },
                ..tn_http::PortalClientConfig::default()
            },
        )
        .expect("client")
        .get_bytes(&url)
        .await
        .expect_err("nothing listens there");
        assert!(matches!(refused, HttpError::Transport { .. }), "{refused}");

        let connector = Scripted::new(&[Outcome::Up]);
        let reg = scripted(&[PortalId::Agridata], &connector, false);
        settle(&reg).await;
        let client = connector.observer();
        for _ in 0..STOPPED_AFTER {
            client.gave_up("127.0.0.1", &refused);
        }
        let PortalStatus::Unavailable(reason) = &reg.snapshot()[0].status else {
            panic!("not marked unavailable");
        };
        let top = refused.to_string();
        let after_top = reason.find(&top).map_or(0, |at| at + top.len());
        assert!(
            reason.len() > after_top + 2,
            "the reason stops at the top-level message, without its cause: {reason}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_servers_counters_hear_what_the_portal_clients_do() {
        // CODE-09: the registry's clients report to the server's counters as well
        // as to their own watcher.
        let metrics = Arc::new(tn_observability::Metrics::new());
        let transport: Arc<dyn TransportObserver> = metrics.clone();
        let connector = Scripted::new(&[Outcome::Up]);
        let reg = PortalRegistry::start_with(
            &[PortalId::Transport],
            connector.clone(),
            Watchers {
                transport: Some(transport),
                ..Watchers::default()
            },
            false,
        );
        settle(&reg).await;
        let client = connector.observer();
        client.retrying("catalogue-data.transport.tn", 1, &timed_out());
        client.gave_up("catalogue-data.transport.tn", &timed_out());

        let counted = metrics.snapshot();
        assert_eq!(
            (counted.upstream_retries, counted.upstream_failures),
            (1, 1)
        );
    }

    /// M10 review: with plaintext refused, the portal that serves no HTTPS is refused at
    /// start — never checked, never due again — and a call to it gets the refusal itself,
    /// which is not retryable, rather than "did not answer, checked again in five minutes".
    /// The HTTPS portal beside it is checked as usual.
    #[tokio::test(start_paused = true)]
    async fn a_refused_plaintext_portal_is_never_checked_and_says_why() {
        let connector = Scripted::new(&[Outcome::Up]);
        let reg = PortalRegistry::start_refusing(
            &[PortalId::Openculture, PortalId::Transport],
            connector.clone(),
            Watchers::default(),
            true,
            true,
        );
        settle(&reg).await;
        assert_eq!(connector.asked(), 1, "only the HTTPS portal is checked");
        let snapshot = reg.snapshot();
        let openculture = snapshot
            .iter()
            .find(|portal| portal.profile.id == PortalId::Openculture)
            .expect("openculture");
        assert!(matches!(openculture.status, PortalStatus::Refused(_)));

        let refusal = reg
            .client(PortalId::Openculture)
            .await
            .expect_err("a refused portal has no client");
        assert_eq!(refusal.kind(), ToolErrorKind::HostNotAllowed);
        assert!(!refusal.kind().is_retryable());
        assert!(
            refusal.message().contains("TN_REFUSE_PLAINTEXT"),
            "{}",
            refusal.message()
        );
        // Nor is it answered for from the list: the operator chose not to read this portal.
        let list = reg.for_list(PortalId::Openculture).await;
        assert_eq!(
            list.expect_err("refused").kind(),
            ToolErrorKind::HostNotAllowed
        );

        // Never due: an hour on, the timer would have re-checked an unavailable portal
        // twelve times.
        tokio::time::advance(Duration::from_secs(3600)).await;
        let slot = reg.slots.get(&PortalId::Openculture).expect("slot");
        assert!(!slot.claim_check_if_due(Instant::now()));
        assert_eq!(connector.asked(), 1);

        // The control: not refusing, the same portal is checked like any other.
        let connector = Scripted::new(&[Outcome::Up]);
        let reg = PortalRegistry::start_refusing(
            &[PortalId::Openculture],
            connector.clone(),
            Watchers::default(),
            false,
            false,
        );
        settle(&reg).await;
        assert_eq!(connector.asked(), 1);
        assert!(reg.snapshot()[0].status.is_available());
    }

    #[tokio::test(start_paused = true)]
    async fn a_portal_that_recovers_is_reported_to_the_observer() {
        let connector: Arc<dyn Connector> = Scripted::new(&[Outcome::Down, Outcome::Up]);
        let seen = Arc::new(AtomicUsize::new(0));
        let observer: OnAvailable = {
            let seen = Arc::clone(&seen);
            Arc::new(move |_, _| {
                seen.fetch_add(1, Ordering::SeqCst);
            })
        };
        let reg = PortalRegistry::start_with(
            &[PortalId::Agridata],
            connector,
            Watchers {
                on_available: Some(observer),
                ..Watchers::default()
            },
            true,
        );
        settle(&reg).await;
        assert_eq!(seen.load(Ordering::SeqCst), 0);

        tokio::time::sleep(RECHECK_EVERY * 2).await;
        assert_eq!(seen.load(Ordering::SeqCst), 1);
    }

    /// A portal on a local socket whose `status_show` lists the DataStore only while
    /// `datastore` is set.
    async fn portal_with_switch(datastore: Arc<std::sync::atomic::AtomicBool>) -> String {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let base = format!("http://{}", listener.local_addr().expect("address"));
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut request = vec![0_u8; 8192];
                let _ = socket.read(&mut request).await;
                let extensions: &[&str] = if datastore.load(Ordering::SeqCst) {
                    &["datastore"]
                } else {
                    &["scheming"]
                };
                let body = serde_json::json!({
                    "success": true,
                    "result": { "ckan_version": "2.10.4", "extensions": extensions },
                })
                .to_string();
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.shutdown().await;
            }
        });
        base
    }

    #[tokio::test]
    async fn a_capability_change_found_by_a_refresh_is_status_and_drift_in_the_metrics() {
        // #281. A running server's client re-probes its portal; a change it finds updates
        // what `list_portals` reports and goes through the watcher a check goes through,
        // which compares against the baseline and counts a drift signal.
        let datastore = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let base = portal_with_switch(Arc::clone(&datastore)).await;
        let allowlist = tn_http::HostAllowlist::from_hosts([base.trim_start_matches("http://")]);
        let http = tn_http::PortalClient::with_profile(
            tn_http::TlsProfile::PlaintextHttp,
            allowlist.clone(),
            tn_http::PortalClientConfig {
                retry: tn_http::RetryPolicy::none(),
                requests_per_second: 1_000,
                burst: 1_000,
                ..tn_http::PortalClientConfig::default()
            },
        )
        .expect("client builds");
        let mut config = tn_ckan_client::CkanClientConfig::new(&base).expect("base URL");
        config.allowlist = allowlist;
        let client = CkanClient::over(http, config, Capabilities::default());

        let directory =
            std::env::temp_dir().join(format!("tn-drift-registry-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        let path = directory.join("baseline.json");
        let metrics = Arc::new(tn_observability::Metrics::new());
        let reported = Arc::new(std::sync::Mutex::new(std::collections::BTreeSet::new()));
        let observe: OnAvailable = {
            let (metrics, path, reported) = (Arc::clone(&metrics), path.clone(), reported);
            Arc::new(
                move |profile: &PortalProfile, capabilities: &Capabilities| {
                    crate::runtime::observe_portal(
                        &path,
                        &profile.id.to_string(),
                        &capabilities.extensions,
                        false,
                        &reported,
                        &metrics,
                    );
                },
            )
        };
        let watchers = Watchers {
            on_available: Some(observe),
            transport: None,
        };
        let reg = PortalRegistry::start_with(
            &[PortalId::Transport],
            Arc::new(Prepared(BTreeMap::from([(PortalId::Transport, client)]))),
            watchers,
            false,
        );
        reg.settled().await;
        assert_eq!(
            metrics.snapshot().drift_signals,
            0,
            "first sight is not drift"
        );

        let live = reg.client(PortalId::Transport).await.expect("available");
        datastore.store(true, Ordering::SeqCst);
        assert!(live.refresh_capabilities().await.expect("probe"));

        assert_eq!(metrics.snapshot().drift_signals, 1, "the change is drift");
        let shown = reg.snapshot();
        assert!(
            shown[0].status.capabilities().is_some_and(|c| c.datastore),
            "list_portals reports the new list"
        );
        std::fs::remove_dir_all(&directory).ok();
    }
}
