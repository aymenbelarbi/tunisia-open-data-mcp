//! What the weekly drift run remembers about portals that stopped answering (CI-05, ISS-24).
//!
//! A portal that does not answer makes the live suites skip, not fail — deliberately,
//! because a slow ministry server is not this project's bug. The run said so in an issue
//! instead, and for nine weeks it said the same thing: one identical comment a week on
//! #66, no count, no escalation, while `catalogue-data.transport.tn` stayed dark from
//! 2026-10-12 and the docs went on calling it reachable.
//!
//! So the run now keeps state, in the issue it reports to: an HTML comment in the
//! issue body records, for each host still failing, the date it stopped answering and
//! how many runs in a row it has failed. Each run reads it, advances it and writes it
//! back, and decides from it:
//!
//! - a host that fails three weekly runs in a row, at least two weeks apart from first
//!   to last, **fails the run, once**, retitles the issue to name it and the weeks, and
//!   labels it `priority:P1`. The runs after that keep the count in the issue. Many Tunisian
//!   sites are closed to the network the run is on, and a run that is red every Monday for
//!   the same reason hides the Monday on which it is red for another;
//! - a host that answers again is dropped, and when none is left **the issue closes**;
//! - a run in which a suite was cut short by its own timeout cannot say a host answered,
//!   so it drops nothing.
//!
//! The bot owns only the part of the body between its two markers; whatever a person
//! wrote above it stays. The logic is here, not in the workflow's script, so it is
//! tested: the `drift-state` binary prints a [`Decision`] as JSON, and the workflow only
//! applies it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// Opens the section of the issue body the run owns; the state follows it as JSON.
pub const BEGIN: &str = "<!-- drift-state:begin ";
/// Closes that section.
pub const END: &str = "<!-- drift-state:end -->";
/// The label the run looks for, and puts on an issue it opens.
pub const LABEL: &str = "portal-unreachable";
/// The label an escalated host adds.
pub const ESCALATED: &str = "priority:P1";
/// Runs in a row a host must fail before it escalates.
pub const ESCALATE_AFTER_RUNS: u32 = 3;
/// Days from a host's first failure to today before it escalates: three weekly runs.
pub const ESCALATE_AFTER_DAYS: i64 = 14;

/// A calendar day, as days since 1970-01-01.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day(i64);

impl Day {
    /// Read `YYYY-MM-DD`; anything else is `None`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.trim().splitn(3, '-');
        let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
        if year.len() != 4 || month.len() != 2 || day.len() != 2 {
            return None;
        }
        let (year, month, day): (i64, i64, i64) =
            (year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        // Howard Hinnant's days_from_civil.
        let y = if month <= 2 { year - 1 } else { year };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let mp = (month + 9) % 12;
        let doy = (153 * mp + 2) / 5 + day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe - 719_468;
        let back = Self(days);
        // 2026-02-31 would otherwise be read as 2026-03-03.
        (back.to_string() == format!("{year:04}-{month:02}-{day:02}")).then_some(back)
    }

    /// Days from `earlier` to this day.
    #[must_use]
    pub fn since(self, earlier: Self) -> i64 {
        self.0 - earlier.0
    }
}

impl std::fmt::Display for Day {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Howard Hinnant's civil_from_days.
        let z = self.0 + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + i64::from(month <= 2);
        write!(f, "{year:04}-{month:02}-{day:02}")
    }
}

/// One host that has not answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outage {
    /// The first run in this streak on which it did not answer.
    pub since: Day,
    /// Runs in a row on which it did not answer, this one included.
    pub runs: u32,
    /// Whether a run has failed for it already.
    pub told: bool,
}

impl Outage {
    /// Whole weeks touched since it stopped answering: 1 on the first run, 3 on the
    /// third weekly run.
    #[must_use]
    pub fn weeks(self, today: Day) -> i64 {
        today.since(self.since).max(0) / 7 + 1
    }

    /// Whether it has failed long enough to fail the run.
    #[must_use]
    pub fn escalated(self, today: Day) -> bool {
        self.runs >= ESCALATE_AFTER_RUNS && today.since(self.since) >= ESCALATE_AFTER_DAYS
    }
}

/// Every host not answering, by name.
pub type State = BTreeMap<String, Outage>;

/// Read the state from an issue body. A body with no state, or with state this code
/// cannot read, is an empty state: the run then starts counting from today rather than
/// failing on a hand edit.
#[must_use]
pub fn read_state(body: &str) -> State {
    let Some(start) = body.find(BEGIN) else {
        return State::new();
    };
    let rest = body.get(start + BEGIN.len()..).unwrap_or_default();
    let Some(json) = rest.split(" -->").next() else {
        return State::new();
    };
    let Ok(serde_json::Value::Object(hosts)) = serde_json::from_str(json) else {
        return State::new();
    };
    hosts
        .into_iter()
        .filter_map(|(host, entry)| {
            let since = Day::parse(entry.get("since")?.as_str()?)?;
            let runs = u32::try_from(entry.get("runs")?.as_u64()?).ok()?;
            let told = entry.get("told").and_then(serde_json::Value::as_bool) == Some(true);
            Some((host, Outage { since, runs, told }))
        })
        .collect()
}

/// What one run found.
#[derive(Debug, Clone)]
pub struct Run<'a> {
    /// The day it ran, UTC.
    pub today: Day,
    /// Hosts it could not reach.
    pub unreachable: BTreeSet<String>,
    /// False when a suite was cut short, so a host's absence from `unreachable` does not
    /// mean it answered.
    pub complete: bool,
    /// Where the run's log is.
    pub url: &'a str,
}

/// The state after a run, and which hosts answered again.
#[must_use]
pub fn advance(previous: &State, run: &Run<'_>) -> (State, Vec<String>) {
    let mut next = State::new();
    let mut recovered = Vec::new();
    for host in &run.unreachable {
        let outage = previous.get(host).map_or(
            Outage {
                since: run.today,
                runs: 1,
                told: false,
            },
            |was| Outage {
                since: was.since,
                runs: was.runs.saturating_add(1),
                told: was.told,
            },
        );
        next.insert(host.clone(), outage);
    }
    for (host, outage) in previous {
        if run.unreachable.contains(host) {
            continue;
        }
        if run.complete {
            recovered.push(host.clone());
        } else {
            next.insert(host.clone(), *outage);
        }
    }
    (next, recovered)
}

/// What the workflow does with the issue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    /// `none`, `create`, `update` or `close`.
    pub action: &'static str,
    /// The issue's new title, when it changes.
    pub title: Option<String>,
    /// The issue's new body.
    pub body: String,
    /// Labels to add.
    pub labels: Vec<&'static str>,
    /// Labels to remove: [`ESCALATED`], once the outage that earned it has ended.
    pub unlabel: Vec<&'static str>,
    /// The comment for this run, when there is one.
    pub comment: Option<String>,
    /// Whether the run fails.
    pub fail: bool,
}

impl Decision {
    /// The decision as the JSON the workflow reads.
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "action": self.action,
            "title": self.title,
            "body": self.body,
            "labels": self.labels,
            "unlabel": self.unlabel,
            "comment": self.comment,
            "fail": self.fail,
        })
    }
}

/// The title an issue gets when nothing has escalated.
pub const NEUTRAL_TITLE: &str = "Portal drift: some portals could not be checked";

/// Whether a title is one this run wrote on escalating: `Portal drift: <host> unverified
/// for N weeks`. A person's title is never matched, so it is never reset.
fn escalation_title(title: &str) -> bool {
    title.starts_with("Portal drift: ")
        && title.contains(" unverified for ")
        && title.contains(" weeks")
}

/// Decide what to do with the issue, given its body and title if one is open.
#[must_use]
pub fn decide(issue_body: Option<&str>, issue_title: Option<&str>, run: &Run<'_>) -> Decision {
    let previous = issue_body.map(read_state).unwrap_or_default();
    let (mut state, recovered) = advance(&previous, run);
    // The first run past the limit fails, and no later one does for the same outage.
    let mut fail = false;
    for outage in state.values_mut().filter(|o| o.escalated(run.today)) {
        fail |= !outage.told;
        outage.told = true;
    }
    let escalated: Vec<(&String, &Outage)> = state
        .iter()
        .filter(|(_, outage)| outage.escalated(run.today))
        .collect();

    let section = section(&state, run);
    let body = match issue_body {
        Some(old) => replace_section(old, &section),
        None => format!("{INTRO}\n\n{section}"),
    };

    let mut comment = String::new();
    for (host, outage) in &state {
        let _ = writeln!(
            comment,
            "- `{host}`: unverified since {} — {} run{} in a row{}",
            outage.since,
            outage.runs,
            if outage.runs == 1 { "" } else { "s" },
            if outage.escalated(run.today) {
                format!(", {} weeks: **escalated**", outage.weeks(run.today))
            } else {
                String::new()
            }
        );
    }
    for host in &recovered {
        let _ = writeln!(comment, "- `{host}`: answered again");
    }
    if !run.complete {
        comment.push_str(
            "\nThis run did not finish every suite — one was cut short, cancelled or never \
             built — so a host it did not reach is not counted as having answered.\n",
        );
    }
    let _ = write!(comment, "\nRun: {}", run.url);

    match (issue_body, state.is_empty()) {
        (None, true) => Decision {
            action: "none",
            title: None,
            body: String::new(),
            labels: Vec::new(),
            unlabel: Vec::new(),
            comment: None,
            fail: false,
        },
        // A run that did not finish cannot say every host answered: the issue stays
        // open. The state is empty only because none was recorded — a body written before
        // the run kept state, or one a hand edit garbled.
        (Some(_), true) if !run.complete => Decision {
            action: "update",
            title: None,
            body,
            labels: Vec::new(),
            unlabel: Vec::new(),
            comment: Some(comment),
            fail: false,
        },
        (Some(_), true) => Decision {
            action: "close",
            title: None,
            body,
            labels: Vec::new(),
            unlabel: vec![ESCALATED],
            comment: Some(format!(
                "Every host answered on this run, so nothing is unverified any more; \
                 closing.\n\n{comment}"
            )),
            fail: false,
        },
        (issue, false) => {
            let mut labels = vec![LABEL];
            if !escalated.is_empty() {
                labels.push(ESCALATED);
            }
            let title = match escalated.iter().max_by_key(|(_, o)| o.weeks(run.today)) {
                Some((host, outage)) => Some(format!(
                    "Portal drift: {host} unverified for {} weeks{}",
                    outage.weeks(run.today),
                    match escalated.len() {
                        1 => String::new(),
                        n => format!(" (and {} more)", n - 1),
                    }
                )),
                None if issue.is_none() => Some(NEUTRAL_TITLE.to_owned()),
                // The escalated host answered and the rest have not escalated: the title
                // that named it, and the label it earned, come off.
                None if issue_title.is_some_and(escalation_title) => Some(NEUTRAL_TITLE.to_owned()),
                None => None,
            };
            let unlabel = if escalated.is_empty() && issue_title.is_some_and(escalation_title) {
                vec![ESCALATED]
            } else {
                Vec::new()
            };
            Decision {
                action: if issue.is_some() { "update" } else { "create" },
                title,
                body,
                labels,
                unlabel,
                // A new issue's body already says all of it.
                comment: issue.is_some().then_some(comment),
                fail,
            }
        }
    }
}

const INTRO: &str = "\
The weekly drift run could not reach the hosts below, so what they pin or serve has \
not been verified since the date shown. The suites skip rather than fail when a portal \
is down, which is deliberate; this issue is where the outage is recorded, because \
otherwise a green run would certify nothing.";

/// The part of the body the run owns.
fn section(state: &State, run: &Run<'_>) -> String {
    let json: serde_json::Map<String, serde_json::Value> = state
        .iter()
        .map(|(host, outage)| {
            let (since, runs) = (outage.since.to_string(), outage.runs);
            let entry = if outage.told {
                serde_json::json!({"since": since, "runs": runs, "told": true})
            } else {
                serde_json::json!({"since": since, "runs": runs})
            };
            (host.clone(), entry)
        })
        .collect();
    let mut out = format!("{BEGIN}{} -->\n", serde_json::Value::Object(json));
    out.push_str("| Host | Unverified since | Runs in a row | Weeks |\n|---|---|---|---|\n");
    for (host, outage) in state {
        let _ = writeln!(
            out,
            "| `{host}` | {} | {} | {} |",
            outage.since,
            outage.runs,
            outage.weeks(run.today)
        );
    }
    if state.is_empty() {
        out.push_str("| *(none: every host answered)* | | | |\n");
    }
    let _ = write!(
        out,
        "\nA host that fails {ESCALATE_AFTER_RUNS} runs in a row, {ESCALATE_AFTER_DAYS} days \
         or more from first to last, fails that run, retitles this issue and labels it \
         `{ESCALATED}`. Later runs count on and do not fail for it. When every host answers again, the next run closes it. Updated \
         {} by {}.\n{END}",
        run.today, run.url
    );
    out
}

/// `body` with the run's section replaced, or appended when it has none.
fn replace_section(body: &str, section: &str) -> String {
    match (body.find(BEGIN), body.find(END)) {
        (Some(start), Some(end)) if end > start => format!(
            "{}{section}{}",
            body.get(..start).unwrap_or_default(),
            body.get(end + END.len()..).unwrap_or_default()
        ),
        _ => format!("{}\n\n{section}", body.trim_end()),
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        clippy::unwrap_used,
        clippy::panic,
        clippy::indexing_slicing
    )]

    use super::*;

    fn day(text: &str) -> Day {
        Day::parse(text).expect("a date")
    }

    fn run<'a>(today: &str, hosts: &[&str]) -> Run<'a> {
        Run {
            today: day(today),
            unreachable: hosts.iter().map(|h| (*h).to_owned()).collect(),
            complete: true,
            url: "https://example.invalid/run/1",
        }
    }

    const TRANSPORT: &str = "catalogue-data.transport.tn";
    const CULTURE: &str = "www.openculture.gov.tn";

    /// Weekly runs from a body, as the workflow chains them.
    fn weekly(mut body: Option<String>, runs: &[(&str, &[&str])]) -> Vec<Decision> {
        let mut out = Vec::new();
        let mut title: Option<String> = None;
        for (today, hosts) in runs {
            let decision = decide(body.as_deref(), title.as_deref(), &run(today, hosts));
            body = match decision.action {
                "none" | "close" => None,
                _ => Some(decision.body.clone()),
            };
            title = match decision.action {
                "none" | "close" => None,
                _ => decision.title.clone().or(title),
            };
            out.push(decision);
        }
        out
    }

    #[test]
    fn days_round_trip_and_reject_what_is_not_a_date() {
        for text in [
            "1970-01-01",
            "2024-02-29",
            "2026-10-12",
            "2026-12-31",
            "2100-03-01",
        ] {
            assert_eq!(day(text).to_string(), text);
        }
        assert_eq!(day("2026-10-26").since(day("2026-10-12")), 14);
        assert_eq!(day("2027-01-01").since(day("2026-12-31")), 1);
        for bad in [
            "2026-02-30",
            "2026-13-01",
            "2026-1-01",
            "26-01-01",
            "today",
            "",
        ] {
            assert!(Day::parse(bad).is_none(), "{bad}");
        }
    }

    /// The transport outage as it happened, replayed: three weekly runs in, the run
    /// fails, the issue names the host and the weeks and is labelled P1.
    #[test]
    fn a_host_dark_for_three_weekly_runs_fails_the_run_and_retitles_the_issue() {
        let decisions = weekly(
            None,
            &[
                ("2026-10-12", &[TRANSPORT]),
                ("2026-10-19", &[TRANSPORT]),
                ("2026-10-26", &[TRANSPORT]),
            ],
        );
        assert_eq!(decisions[0].action, "create");
        assert_eq!(
            decisions[0].title.as_deref(),
            Some("Portal drift: some portals could not be checked")
        );
        assert!(!decisions[0].fail);
        assert_eq!(decisions[1].action, "update");
        assert_eq!(
            decisions[1].title, None,
            "a person's title is kept until it escalates"
        );
        assert!(!decisions[1].fail, "two runs are not yet three");
        let third = &decisions[2];
        assert!(third.fail);
        assert_eq!(
            third.title.as_deref(),
            Some("Portal drift: catalogue-data.transport.tn unverified for 3 weeks")
        );
        assert!(third.labels.contains(&ESCALATED));
        let comment = third.comment.as_deref().unwrap();
        assert!(
            comment.contains("unverified since 2026-10-12 — 3 runs in a row, 3 weeks"),
            "{comment}"
        );
    }

    /// The run fails once for an outage. A second host that reaches the limit fails another run,
    /// and so does the same host when it goes silent again after it had answered.
    #[test]
    fn an_outage_fails_one_run_and_a_new_one_fails_another() {
        let both: &[&str] = &[TRANSPORT, CULTURE];
        let decisions = weekly(
            None,
            &[
                ("2026-10-12", &[TRANSPORT]),
                ("2026-10-19", &[TRANSPORT]),
                ("2026-10-26", both),
                ("2026-11-02", both),
                ("2026-11-09", both),
                ("2026-11-16", &[CULTURE]),
                ("2026-11-23", both),
                ("2026-11-30", both),
                ("2026-12-07", both),
                ("2026-12-14", both),
            ],
        );
        let failed: Vec<bool> = decisions.iter().map(|d| d.fail).collect();
        let (yes, no) = (true, false);
        assert_eq!(failed, [no, no, yes, no, yes, no, no, no, yes, no]);
        // The issue goes on saying how long each has been silent.
        let last = decisions.last().expect("ten runs");
        assert_eq!(
            last.title.as_deref(),
            Some("Portal drift: www.openculture.gov.tn unverified for 8 weeks (and 1 more)")
        );
        assert!(last.labels.contains(&ESCALATED));
    }

    /// Three runs in one afternoon — a maintainer dispatching it by hand — are not
    /// three weeks.
    #[test]
    fn runs_close_together_do_not_escalate() {
        let decisions = weekly(
            None,
            &[
                ("2026-10-12", &[TRANSPORT]),
                ("2026-10-12", &[TRANSPORT]),
                ("2026-10-13", &[TRANSPORT]),
            ],
        );
        assert!(decisions.iter().all(|d| !d.fail));
    }

    /// A host that answers is dropped; when none is left, the issue closes.
    #[test]
    fn the_issue_closes_when_every_host_answers() {
        let decisions = weekly(
            None,
            &[
                ("2026-10-12", &[TRANSPORT, CULTURE]),
                ("2026-10-19", &[TRANSPORT]),
                ("2026-10-26", &[]),
            ],
        );
        let second = decisions[1].comment.as_deref().unwrap();
        assert!(
            second.contains(&format!("`{CULTURE}`: answered again")),
            "{second}"
        );
        assert_eq!(read_state(&decisions[1].body).len(), 1);
        assert_eq!(decisions[2].action, "close");
        assert!(!decisions[2].fail);
        // And a run with nothing to report and no issue open does nothing.
        assert_eq!(decide(None, None, &run("2026-10-26", &[])).action, "none");
    }

    /// A streak is broken by one answer: the count starts again.
    #[test]
    fn one_answer_resets_the_streak() {
        let decisions = weekly(
            None,
            &[
                ("2026-10-12", &[TRANSPORT, CULTURE]),
                ("2026-10-19", &[TRANSPORT]),
                ("2026-10-26", &[TRANSPORT, CULTURE]),
            ],
        );
        let state = read_state(&decisions[2].body);
        assert_eq!(
            state[CULTURE],
            Outage {
                since: day("2026-10-26"),
                runs: 1,
                told: false,
            }
        );
        assert_eq!(
            state[TRANSPORT],
            Outage {
                since: day("2026-10-12"),
                runs: 3,
                told: true,
            }
        );
    }

    /// A run with a suite cut short cannot say a host answered, so it drops nothing.
    #[test]
    fn a_run_cut_short_drops_no_host() {
        let first = decide(None, None, &run("2026-10-12", &[TRANSPORT]));
        let mut cut_short = run("2026-10-19", &[]);
        cut_short.complete = false;
        let second = decide(Some(&first.body), None, &cut_short);
        assert_eq!(second.action, "update");
        assert_eq!(
            read_state(&second.body)[TRANSPORT],
            Outage {
                since: day("2026-10-12"),
                runs: 1,
                told: false,
            },
            "neither answered nor counted"
        );
        assert!(second.comment.as_deref().unwrap().contains("cut short"));
    }

    /// The bot owns its section and nothing else: a person's text survives every run,
    /// and a body with no section gets one appended.
    #[test]
    fn what_a_person_wrote_in_the_issue_is_kept() {
        let human = "Transport has reset TLS after ClientHello since 2026-10-12.\n\nSee RECON.";
        let first = decide(Some(human), None, &run("2026-12-14", &[TRANSPORT]));
        assert!(first.body.starts_with(human), "{}", first.body);
        let second = decide(Some(&first.body), None, &run("2026-12-21", &[TRANSPORT]));
        assert!(second.body.starts_with(human));
        assert_eq!(second.body.matches(BEGIN).count(), 1);
        assert_eq!(second.body.matches(END).count(), 1);
        assert_eq!(read_state(&second.body)[TRANSPORT].runs, 2);
    }

    /// State written by hand — the seed for an outage that began before this code —
    /// is read like the run's own.
    #[test]
    fn a_seeded_state_continues_the_count() {
        let seeded = format!(
            "Context.\n\n{BEGIN}{{\"{TRANSPORT}\":{{\"since\":\"2026-10-12\",\"runs\":9}}}} -->\n{END}"
        );
        let decision = decide(Some(&seeded), None, &run("2026-12-14", &[TRANSPORT]));
        assert!(decision.fail);
        assert_eq!(
            decision.title.as_deref(),
            Some("Portal drift: catalogue-data.transport.tn unverified for 10 weeks")
        );
        // A section this code cannot read starts the count again rather than failing.
        let garbled = format!("{BEGIN}not json -->\n{END}");
        assert!(read_state(&garbled).is_empty());
    }

    /// A run that did not finish never closes the issue, even when the issue holds no
    /// state to drop hosts from (review DRIFT-03).
    #[test]
    fn a_run_that_did_not_finish_never_closes_the_issue() {
        let mut unfinished = run("2026-12-14", &[]);
        unfinished.complete = false;
        let decision = decide(
            Some("A person's issue, with no state yet."),
            None,
            &unfinished,
        );
        assert_eq!(decision.action, "update");
        assert!(!decision.comment.unwrap().contains("Every host answered"));
        // Finished, the same empty run does close it.
        assert_eq!(
            decide(Some("A person's issue."), None, &run("2026-12-14", &[])).action,
            "close"
        );
    }

    /// Once the escalated host answers, the title that named it and its P1 come off,
    /// even while another host is still failing (review DRIFT-07).
    #[test]
    fn an_escalation_ends_when_its_host_answers() {
        let decisions = weekly(
            None,
            &[
                ("2026-10-12", &[TRANSPORT]),
                ("2026-10-19", &[TRANSPORT]),
                ("2026-10-26", &[TRANSPORT, CULTURE]),
                ("2026-11-02", &[CULTURE]),
            ],
        );
        assert!(decisions[2].fail);
        let after = &decisions[3];
        assert!(!after.fail);
        assert_eq!(after.title.as_deref(), Some(NEUTRAL_TITLE));
        assert_eq!(after.unlabel, [ESCALATED]);
        // A title a person wrote is left alone, and so is their P1.
        let kept = decide(
            Some(&decisions[2].body),
            Some("Transport is down, see the owner's notes"),
            &run("2026-11-02", &[CULTURE]),
        );
        assert_eq!(kept.title, None);
        assert!(kept.unlabel.is_empty());
    }

    /// ISS-24: nothing the run writes is signed as if a person or an assistant wrote it.
    #[test]
    fn the_run_signs_nothing() {
        let decisions = weekly(
            None,
            &[
                ("2026-10-12", &[TRANSPORT]),
                ("2026-10-19", &[TRANSPORT]),
                ("2026-10-26", &[TRANSPORT]),
                ("2026-11-02", &[]),
            ],
        );
        for decision in decisions {
            let text = format!("{}{}", decision.body, decision.comment.unwrap_or_default());
            assert!(!text.contains("Generated by"), "{text}");
        }
    }
}
