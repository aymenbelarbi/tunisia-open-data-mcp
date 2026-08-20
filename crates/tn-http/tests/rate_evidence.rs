//! The configured rate must agree with the measurement, or admit there is none.
//!
//! # What this holds together
//!
//! [`tn_http::RateProfile::for_host`] states how fast each portal may be
//! addressed. `fixtures/portals/characterisation-*.json` records what each
//! portal was actually observed to tolerate. Nothing but this file stops the
//! two drifting apart, and drifting apart is the normal fate of a number and
//! its justification when they live in different files.
//!
//! Four properties, in order of how much they matter:
//!
//! 1. **A configured rate never exceeds what was measured** — by *any*
//!    measurement, not just the one the profile happens to cite. A later run
//!    that finds a portal weaker than its configuration is the single most
//!    important thing this file can catch, and citing an older, kinder run must
//!    not silence it.
//! 2. **A host claiming `Measured` evidence cites a run that exists** and that
//!    names it. Otherwise the word means nothing and anyone can write it.
//! 3. **The concurrency written in the profile is the one the fixture
//!    recorded.** `tolerated_concurrency: 24` beside a fixture that says 3 is a
//!    citation to a document that does not say what it is quoted as saying.
//! 4. **When no fixture exists, every host says `Unmeasured`** — asserted
//!    rather than assumed, so that the day a measurement lands the absence
//!    stops being invisible.
//!
//! # Why every fixture is read, not just the newest
//!
//! The first version of this file read only the most recent measurement, which
//! was correct while exactly one existed and quietly wrong the moment a second
//! did. Evidence in this project arrives **unevenly**: 2026-08-06 measured four
//! portals from a GitHub runner, 2026-08-15 measured the two it had missed plus
//! a control. Under latest-only, the second run would have erased the first —
//! three hosts would have gone from "cited and checked" to "cites a document
//! this test cannot see", and the guard would have reported that as a failure of
//! the profiles rather than of its own lookup.
//!
//! So a profile's `surveyed` date is treated as what it is: a **citation**.
//! It is resolved against the run of that date, and the ceiling rule is applied
//! across every run that measured the host.
//!
//! # Why it reads the directory at runtime
//!
//! `include_str!` needs a literal path, and the fixture's filename carries the
//! date it was measured. A build script to glob one directory would be a build
//! script to maintain forever; a test that reads `fixtures/portals` at run time
//! costs one `read_dir` and stays obvious.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use tn_http::{CONSERVATIVE_RPS, RateEvidence, RateProfile};

/// Every host that appears in a characterisation fixture, with its portal id.
///
/// The fixture is keyed by portal name and the profile by host, so one of the
/// two has to carry the mapping. It lives here rather than in the library
/// because it exists only to compare the two.
///
/// **Not** "every host this family addresses" — which is what this said, over
/// six of the allowlist's nine. The sentence was harmless here and dangerous
/// next door: the same words sat over `portal_characterisation.rs`'s `TARGETS`,
/// were read as a defect, and produced a commit that pointed the concurrency
/// ladder at a portal `rate.rs` had recorded a decision not to measure. A host
/// with no fixture entry has nothing to map, so six is the right length for
/// this list and the claim above it is the only thing that was wrong.
const HOSTS: &[(&str, &str)] = &[
    ("data-gov-tn", "catalog.data.gov.tn"),
    ("agridata", "catalog.agridata.tn"),
    ("transport", "catalogue-data.transport.tn"),
    ("openculture", "www.openculture.gov.tn"),
    ("ins", "dataportal.ins.tn"),
    ("environnement", "www.environnement.gov.tn"),
];

/// One recorded characterisation run.
struct Measurement {
    /// Where it was read from, for error messages that can be acted on.
    path: PathBuf,
    /// Portal id to the concurrency it was observed to tolerate.
    ///
    /// A portal the run attempted and could not measure has no entry: the
    /// harness writes those to `not_characterised`, and the distinction between
    /// "measured at 3" and "attempted and unmeasurable" is the one this whole
    /// area of the project exists to keep.
    tolerated: BTreeMap<String, u64>,
}

/// Where the workflow writes its measurements.
fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/portals")
        .canonicalize()
        .unwrap_or_else(|_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/portals")
        })
}

/// Every recorded characterisation, keyed by the date it says it was surveyed.
///
/// Keyed by the document's own `surveyed` field rather than by its filename,
/// because that field is what a profile's `surveyed` cites.
/// `every_fixture_is_named_after_the_date_it_records` holds the two together.
fn measurements() -> BTreeMap<String, Measurement> {
    let Ok(entries) = std::fs::read_dir(fixture_dir()) else {
        return BTreeMap::new();
    };

    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("characterisation-") && n.ends_with(".json"))
        })
        .collect();
    files.sort();

    files
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("{} is unreadable: {e}", path.display()));
            let json: serde_json::Value = serde_json::from_str(&text)
                .unwrap_or_else(|e| panic!("{} is not valid JSON: {e}", path.display()));
            let surveyed = json
                .get("surveyed")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_else(|| {
                    panic!(
                        "{} records no `surveyed` date, so no profile can cite it",
                        path.display()
                    )
                })
                .to_owned();
            (
                surveyed,
                Measurement {
                    tolerated: tolerated(&json),
                    path,
                },
            )
        })
        .collect()
}

/// Portal name to tolerated concurrency, from a measurement document.
fn tolerated(measurement: &serde_json::Value) -> BTreeMap<String, u64> {
    measurement
        .get("portals")
        .and_then(serde_json::Value::as_array)
        .map(|portals| {
            portals
                .iter()
                .filter_map(|p| {
                    let name = p.get("portal")?.as_str()?.to_owned();
                    let concurrency = p.get("highest_good_concurrency")?.as_u64()?;
                    Some((name, concurrency))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The rule `no_configured_rate_exceeds_what_any_portal_was_observed_to_tolerate`
/// applies, as a function.
///
/// It is a function so that the negative control below can *drive* it rather
/// than retype it. That test used to assert `20 > 3` and `3 <= 3` after
/// asserting the 3 two lines above — three constants folded at compile time,
/// with the real comparison written out a second time in the test that claimed
/// to be checking it. Inverting the real one left it green.
fn rate_is_within_evidence(requests_per_second: u32, tolerated: u64) -> bool {
    u64::from(requests_per_second) <= tolerated
}

#[test]
fn no_configured_rate_exceeds_what_any_portal_was_observed_to_tolerate() {
    let measurements = measurements();
    if measurements.is_empty() {
        eprintln!("no measurement recorded yet; nothing to compare against");
        return;
    }

    // Every run, not only the cited one. A profile that cites a kind run while
    // a later one found the portal weaker is exactly the drift worth failing on.
    for (surveyed, measurement) in &measurements {
        for (portal, host) in HOSTS {
            let Some(&concurrency) = measurement.tolerated.get(*portal) else {
                continue;
            };
            let profile = RateProfile::for_host(host);
            assert!(
                rate_is_within_evidence(profile.requests_per_second, concurrency),
                "{host} is configured at {} rps, but the {surveyed} run ({}) recorded it as \
                 comfortable only up to concurrency {concurrency}. A limiter belongs below a \
                 portal's capacity, not above it — and a measurement contradicted by the \
                 configuration it produced is worse than no measurement.",
                profile.requests_per_second,
                measurement.path.display()
            );
        }
    }
}

#[test]
fn a_host_claiming_measured_evidence_cites_a_run_that_measured_it() {
    let measurements = measurements();

    for (portal, host) in HOSTS {
        let RateEvidence::Measured { surveyed, .. } = RateProfile::for_host(host).evidence else {
            continue;
        };
        let Some(measurement) = measurements.get(surveyed) else {
            panic!(
                "{host} cites a characterisation surveyed on {surveyed}, and \
                 `fixtures/portals` holds no such run. `Measured` is a claim about evidence \
                 and has to be checkable, or it is just a faster number with a nicer label. \
                 Recorded runs: {:?}",
                measurements.keys().collect::<Vec<_>>()
            );
        };
        assert!(
            measurement.tolerated.contains_key(*portal),
            "{host} cites the {surveyed} run, but {} does not measure `{portal}` — it was \
             either not attempted or recorded under `not_characterised`, and neither is \
             evidence of capacity.",
            measurement.path.display()
        );
    }
}

#[test]
fn the_concurrency_a_profile_quotes_is_the_one_its_run_recorded() {
    // The citation has to say what it is quoted as saying. Nothing else checks
    // this: `tolerated_concurrency` is a hand-copied number in `rate.rs`, and
    // hand-copied numbers beside a machine-written fixture are how a profile
    // ends up claiming 24 from a run that halted at 3.
    let measurements = measurements();

    for (portal, host) in HOSTS {
        let RateEvidence::Measured {
            surveyed,
            tolerated_concurrency,
            ..
        } = RateProfile::for_host(host).evidence
        else {
            continue;
        };
        let Some(measurement) = measurements.get(surveyed) else {
            continue; // The test above is the one that reports a missing run.
        };
        let Some(&recorded) = measurement.tolerated.get(*portal) else {
            continue;
        };
        assert_eq!(
            u64::from(tolerated_concurrency),
            recorded,
            "{host} says it tolerated concurrency {tolerated_concurrency} on {surveyed}, but \
             {} recorded {recorded}",
            measurement.path.display()
        );
    }
}

#[test]
fn every_fixture_is_named_after_the_date_it_records() {
    // The filename carries the date so the directory sorts chronologically, and
    // the document carries it so a profile can cite it. Two copies of one fact
    // drift; this is the cheapest place to notice.
    let Ok(entries) = std::fs::read_dir(fixture_dir()) else {
        return;
    };
    for path in entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("characterisation-") && n.ends_with(".json"))
        })
    {
        let text = std::fs::read_to_string(&path).expect("readable");
        let json: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        let surveyed = json
            .get("surveyed")
            .and_then(serde_json::Value::as_str)
            .expect("a surveyed date");
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix("characterisation-"))
            .expect("the filename convention");
        assert_eq!(
            stem,
            surveyed,
            "{} records `surveyed: {surveyed}`",
            path.display()
        );
    }
}

/// Unmeasured means slow — checked over hosts that actually are unmeasured.
///
/// This test used to open with `if !measurements().is_empty() { return; }` and
/// then assert that every host says `Unmeasured`. Two characterisation fixtures
/// are committed, so the early return fired every time — and it will fire
/// forever, because measurements are only ever added. The body had never run
/// and could not.
///
/// The property is still worth holding, so it is asserted where it is live: on
/// the `_ =>` arm of `RateProfile::for_host`, which is what every host outside
/// the table gets. That arm matters more than the original ever did — the
/// national catalog harvests the sector portals, so a resource URL can name a
/// host no profile knows, and the unknown host must not inherit a fast path
/// measured against a different portal.
#[test]
fn a_host_with_no_measurement_is_held_at_the_conservative_rate() {
    // Hosts no profile arm names. Real shapes rather than nonsense, because
    // these are what a harvested resource URL looks like.
    for host in [
        "example.gov.tn",
        "s3-data.transport.tn",
        "www.commune-metouia.gov.tn",
        "",
    ] {
        let profile = RateProfile::for_host(host);
        assert_eq!(
            profile.evidence,
            RateEvidence::Unmeasured,
            "`{host}` matched a profile arm claiming evidence. Nothing has measured it, \
             and a rate is only as good as the run behind it"
        );
        assert!(
            profile.requests_per_second <= CONSERVATIVE_RPS,
            "`{host}` is unmeasured and configured at {} rps, above the conservative {}",
            profile.requests_per_second,
            CONSERVATIVE_RPS
        );
    }

    // And the same rule over the six hosts that *are* in the table: any of them
    // still carrying `Unmeasured` must not have been sped up.
    for (portal, host) in HOSTS {
        let profile = RateProfile::for_host(host);
        if profile.evidence == RateEvidence::Unmeasured {
            assert!(
                profile.requests_per_second <= CONSERVATIVE_RPS,
                "{host} ({portal}) is configured at {} rps with nothing measured. Run the \
                 portal-characterisation workflow first.",
                profile.requests_per_second
            );
        }
    }
}

#[test]
fn the_fixture_directory_exists_so_a_measurement_has_somewhere_to_land() {
    // Small, but it is the difference between the workflow committing a
    // measurement and the workflow failing at `git add` after spending ten
    // minutes of portal traffic to produce one.
    let dir = fixture_dir();
    assert!(
        dir.is_dir(),
        "{} does not exist; the characterisation workflow writes there",
        dir.display()
    );
}

#[test]
fn the_guard_would_notice_a_rate_above_its_evidence() {
    // The tests above pass against the committed fixtures, which is also what
    // they would look like if the comparison had stopped working. Drive it over
    // known-bad and known-good pairs instead.
    //
    // **Through `rate_is_within_evidence`, which is the point.** This test used
    // to assert `20_u64 > observed` and `3_u64 <= observed` after asserting
    // `observed == 3` — constants folded at compile time, against a comparison
    // written out here rather than the one the guard makes. It could not fail:
    // inverting the real `<=` left it green, which is the opposite of what a
    // test named "would notice" is for.
    let measurement: serde_json::Value =
        serde_json::from_str(r#"{"portals":[{"portal":"agridata","highest_good_concurrency":3}]}"#)
            .expect("test fixture parses");

    let tolerated = tolerated(&measurement);
    let observed = tolerated
        .get("agridata")
        .copied()
        .expect("the synthetic measurement names agridata");
    assert_eq!(observed, 3, "the fixture parser dropped the concurrency");

    assert!(
        !rate_is_within_evidence(20, observed),
        "20 rps against a portal comfortable at concurrency {observed} is the case this          guard exists for, and the rule accepts it. The comparison is the wrong way round."
    );
    assert!(
        rate_is_within_evidence(3, observed),
        "a rate equal to the measured ceiling must be allowed; the rule is `<=`, and a          strict `<` here would fail every host configured at exactly what it tolerated"
    );
    assert!(
        rate_is_within_evidence(1, observed),
        "a rate below the ceiling must be allowed"
    );
}

/// The defect `measurements()` was rewritten for: a partial re-run must not
/// erase the runs before it.
///
/// **The first version of this test could not fail.** It built
/// `measured_somewhere` as the union of every run's keys and then asserted that
/// each run's keys were in it — true by construction, for any input whatsoever.
/// Its second assertion, that the union is at least as large as the largest
/// member, is set theory. Under a latest-only lookup it would simply have
/// iterated a smaller map and passed, which is precisely the regression it was
/// the sole guard against.
///
/// So it now compares the lookup's output against things it did not produce:
/// the number of fixture files on disk, and the contents of the newest run.
#[test]
fn a_partial_re_run_does_not_erase_the_runs_before_it() {
    // Counted from the directory, not from `measurements()`. A latest-only
    // lookup returns one entry however many files there are, and this is where
    // that shows up.
    let on_disk = std::fs::read_dir(fixture_dir())
        .expect("fixtures/portals exists")
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_name()
                .to_str()
                .is_some_and(|n| n.starts_with("characterisation-") && n.ends_with(".json"))
        })
        .count();
    if on_disk < 2 {
        return; // Nothing to erase yet.
    }

    let measurements = measurements();
    assert_eq!(
        measurements.len(),
        on_disk,
        "`fixtures/portals` holds {on_disk} characterisations and the lookup returns {}. \
         Evidence arrives unevenly here — one run measured four portals, the next measured \
         the two it had missed — so reading only the newest makes older citations \
         unresolvable overnight.",
        measurements.len()
    );

    let (newest_date, newest) = measurements
        .last_key_value()
        .expect("at least two measurements");
    let union: std::collections::BTreeSet<&str> = measurements
        .values()
        .flat_map(|m| m.tolerated.keys().map(String::as_str))
        .collect();
    let in_newest: std::collections::BTreeSet<&str> =
        newest.tolerated.keys().map(String::as_str).collect();

    // The portals a latest-only lookup would lose. Derived from the fixtures
    // rather than named here, so recording a new run changes the expectation
    // without changing this test.
    let only_in_older: Vec<&str> = union.difference(&in_newest).copied().collect();
    assert!(
        !only_in_older.is_empty(),
        "every measured portal appears in the newest run ({newest_date}), so this test \
         cannot tell a full lookup from a latest-only one. It stops meaning anything until \
         a partial run lands again — say so rather than leaving it green."
    );

    for portal in &only_in_older {
        assert!(
            measurements
                .values()
                .any(|m| m.tolerated.contains_key(*portal)),
            "`{portal}` was measured by a run older than {newest_date} and is no longer \
             reachable through this lookup"
        );
    }
}
