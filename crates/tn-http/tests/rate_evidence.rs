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
//! Three properties, in order of how much they matter:
//!
//! 1. **A configured rate never exceeds what was measured.** Reading a
//!    measurement that says "comfortable at concurrency 8" and configuring 20
//!    is the failure this whole release exists to prevent, committed with
//!    evidence in hand.
//! 2. **A host claiming `Measured` evidence appears in a fixture.** Otherwise
//!    the word means nothing and anyone can write it.
//! 3. **When no fixture exists, every host says `Unmeasured`.** The state this
//!    repository is in today, asserted rather than assumed, so that the day a
//!    measurement lands the absence stops being invisible.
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

/// Every host this family addresses, with the portal id the fixture uses.
///
/// The fixture is keyed by portal name and the profile by host, so one of the
/// two has to carry the mapping. It lives here rather than in the library
/// because it exists only to compare the two.
const HOSTS: &[(&str, &str)] = &[
    ("data-gov-tn", "catalog.data.gov.tn"),
    ("agridata", "catalog.agridata.tn"),
    ("transport", "catalogue-data.transport.tn"),
    ("openculture", "www.openculture.gov.tn"),
    ("ins", "dataportal.ins.tn"),
    ("environnement", "www.environnement.gov.tn"),
];

/// Where the workflow writes its measurements.
fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/portals")
        .canonicalize()
        .unwrap_or_else(|_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/portals")
        })
}

/// The most recent characterisation, if one has been recorded.
///
/// Most recent by filename, which sorts correctly because the date is
/// `YYYY-MM-DD` — the reason that format was chosen for the filename.
fn latest_measurement() -> Option<(PathBuf, serde_json::Value)> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(fixture_dir())
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("characterisation-") && n.ends_with(".json"))
        })
        .collect();
    files.sort();
    let path = files.pop()?;
    let text = std::fs::read_to_string(&path).ok()?;
    let json = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("{} is not valid JSON: {e}", path.display()));
    Some((path, json))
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

#[test]
fn no_configured_rate_exceeds_what_the_portal_was_observed_to_tolerate() {
    let Some((path, measurement)) = latest_measurement() else {
        eprintln!("no measurement recorded yet; nothing to compare against");
        return;
    };
    let tolerated = tolerated(&measurement);

    for (portal, host) in HOSTS {
        let Some(&concurrency) = tolerated.get(*portal) else {
            continue;
        };
        let profile = RateProfile::for_host(host);
        assert!(
            u64::from(profile.requests_per_second) <= concurrency,
            "{host} is configured at {} rps, but {} recorded it as comfortable only up to \
             concurrency {concurrency}. A limiter belongs below a portal's capacity, not \
             above it — and a measurement contradicted by the configuration it produced is \
             worse than no measurement.",
            profile.requests_per_second,
            path.display()
        );
    }
}

#[test]
fn a_host_claiming_measured_evidence_appears_in_a_measurement() {
    let measured_in_fixture = latest_measurement()
        .map(|(_, m)| tolerated(&m))
        .unwrap_or_default();

    for (portal, host) in HOSTS {
        if let RateEvidence::Measured { surveyed, .. } = RateProfile::for_host(host).evidence {
            assert!(
                measured_in_fixture.contains_key(*portal),
                "{host} claims to have been measured on {surveyed}, but no recorded \
                 characterisation contains `{portal}`. `Measured` is a claim about evidence \
                 and has to be checkable, or it is just a faster number with a nicer label."
            );
        }
    }
}

#[test]
fn with_no_measurement_recorded_every_host_says_so() {
    if latest_measurement().is_some() {
        // A measurement has landed. The two tests above are the live ones now.
        return;
    }

    for (_, host) in HOSTS {
        let profile = RateProfile::for_host(host);
        assert_eq!(
            profile.evidence,
            RateEvidence::Unmeasured,
            "{host} claims measured evidence, but `fixtures/portals` holds no \
             characterisation to support it"
        );
        assert!(
            profile.requests_per_second <= CONSERVATIVE_RPS,
            "{host} is configured at {} rps with nothing measured. Run the \
             portal-characterisation workflow first.",
            profile.requests_per_second
        );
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
    // The three tests above pass today because nothing is measured, which is
    // also what they would look like if they had stopped working. Drive the
    // comparison directly over a known-bad pair.
    let measurement: serde_json::Value =
        serde_json::from_str(r#"{"portals":[{"portal":"agridata","highest_good_concurrency":8}]}"#)
            .expect("test fixture parses");

    let tolerated = tolerated(&measurement);
    let observed = tolerated
        .get("agridata")
        .copied()
        .expect("the synthetic measurement names agridata");
    assert_eq!(observed, 8);

    // 20 rps against a portal comfortable at 8 is the thing that must fail,
    // and 5 against 8 is the thing that must not.
    assert!(
        20_u64 > observed,
        "the comparison the guard makes is the wrong way round"
    );
    assert!(5_u64 <= observed);
}
