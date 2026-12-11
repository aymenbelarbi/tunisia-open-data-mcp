//! The conditions that would reopen a parked decision, checked every week (ISS-09, ISS-16).
//!
//! ```sh
//! cargo test -p tn-conformance --features live-tests --test parked_live -- --ignored --nocapture
//! ```
//!
//! Four decisions not to build something each carry a condition for building it after all:
//!
//! | Decision | Reopens when | Check |
//! |---|---|---|
//! | MCP-08 industrie, parked | `data.industrie.gov.tn` answers anything but 503 | [`industrie_still_answers_only_503`] |
//! | MCP-09 registre, not built | `?status=open` is non-zero, or the inventory nears fifty | [`registre_still_lists_nothing_open_and_almost_nothing_at_all`] |
//! | MCP-10 openbaladiati, parked | CKAN's `status_show` or DKAN 2's metastore answers JSON over HTTPS at `data.` or `catalog.`, or `/wp-json/` gains a dataset route | [`openbaladiati_still_publishes_no_dataset_interface`] |
//! | `ttf-parser` advisory, accepted | `pdf-extract` publishes past 0.12 | [`pdf_extract_has_published_nothing_past_0_12`] |
//! | the same | the advisory becomes a vulnerability, or gains a patch | [`the_ttf_parser_advisory_is_still_only_unmaintained`] |
//!
//! Each condition was written in a spec and checked by hand, when someone remembered. The
//! audit of 2026-11-27 found one that had already fired without anyone noticing (MCP-08's
//! "anything other than the database error page"). These run in the weekly drift job,
//! and `revisit_triggers.rs` fails the build when a document states a trigger that no
//! test here, or a dated manual check, stands behind.
//!
//! A host that does not answer, or answers that it is down, skips, green, with the reason
//! printed: **a skipped run is not evidence the condition still holds.** Registre answers
//! about one week in five. A condition that has fired fails, naming the document to
//! re-read, and so does an answer the check cannot read. A failing suite fails the drift
//! job, which is how a fired condition reaches anyone.

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use tn_http::{HostAllowlist, HttpError, PortalClient, PortalClientConfig, TlsProfile};
use url::Url;

fn client(profile: TlsProfile, host: &str) -> PortalClient {
    PortalClient::with_profile(
        profile,
        HostAllowlist::from_hosts([host]),
        PortalClientConfig {
            refuse_plaintext: false,
            ..PortalClientConfig::default()
        },
    )
    .expect("client builds")
}

/// A failure that means the host could not be asked, or answered only that it is down,
/// rather than an answer about the condition.
fn unreachable(error: &HttpError) -> bool {
    matches!(
        error,
        HttpError::Transport { .. }
            | HttpError::RateLimited { .. }
            | HttpError::UpstreamServerError { .. }
    )
}

/// Why a host was skipped, in words that are not the drift run's outage marker.
///
/// `HttpError::Transport` displays as "transport failure contacting <host> after N
/// attempt(s)", which is exactly what `scripts/drift-unreachable.sh` counts as an outage.
/// Printed here, it put the parked hosts — industrie, registre — into the outage tracker,
/// where three flaky Mondays would escalate a portal this project does not serve
/// (review DRIFT-06). The skip still says why; it just does not say it that way.
fn why(error: &HttpError) -> String {
    match error {
        HttpError::Transport { attempts, .. } => format!("no answer after {attempts} attempts"),
        HttpError::RateLimited { .. } => "rate-limited".to_owned(),
        HttpError::UpstreamServerError { status, .. } => format!("HTTP {status}"),
        other => other.to_string(),
    }
}

#[tokio::test]
#[ignore = "asks data.industrie.gov.tn for its front page"]
async fn industrie_still_answers_only_503() {
    let url = Url::parse("http://data.industrie.gov.tn/").expect("url");
    match client(TlsProfile::PlaintextHttp, "data.industrie.gov.tn")
        .get_bytes(&url)
        .await
    {
        Err(HttpError::UpstreamServerError { status: 503, .. }) => {
            println!("industrie: 503, as recorded since 2026-08-17; MCP-08 stays parked");
        }
        Err(error) if unreachable(&error) => {
            println!(
                "industrie did not answer ({}); skipping, which proves nothing",
                why(&error)
            );
        }
        Ok(body) => panic!(
            "data.industrie.gov.tn answered with {} bytes instead of a 503. MCP-08's re-check \
             trigger has fired: re-read docs/02-server-specs/MCP-08-data-industrie-gov-tn-8.md \
             and re-run its reconnaissance",
            body.len()
        ),
        Err(error) => panic!(
            "data.industrie.gov.tn answered something other than a 503 ({}). MCP-08's \
             re-check trigger has fired: re-read \
             docs/02-server-specs/MCP-08-data-industrie-gov-tn-8.md",
            why(&error)
        ),
    }
}

/// The count in `"<n> Jeux de données trouvé(s)"`, the register's own summary line.
fn found(page: &str) -> Option<u64> {
    let at = page.find(" Jeux de donn")?;
    let digits: String = page
        .get(..at)?
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse().ok()
}

#[tokio::test]
#[ignore = "reads two inventory pages on registre.data.gov.tn"]
async fn registre_still_lists_nothing_open_and_almost_nothing_at_all() {
    let registre = client(TlsProfile::Pinned, "registre.data.gov.tn");
    let base = "https://registre.data.gov.tn/fr/inventaire/jeux-de-donnees";
    let mut counts = Vec::new();
    for query in ["?status=open", ""] {
        let url = Url::parse(&format!("{base}{query}")).expect("url");
        match registre.get_bytes(&url).await {
            Ok(body) => {
                let page = String::from_utf8_lossy(&body);
                let count = found(&page).unwrap_or_else(|| {
                    panic!(
                        "{url} no longer says how many datasets it found; the check cannot \
                         read it, so re-read the MCP-09 decision in COMPATIBILITY.md by hand"
                    )
                });
                counts.push(count);
            }
            // About one request in five is answered (COMPATIBILITY.md, MCP-09), so a host
            // that is down or failing is skipped. Anything else — the inventory moved (a
            // 404), the pin failed — is an answer the check cannot read, and fails it
            // rather than passing in silence (review DOC-10).
            Err(error) if unreachable(&error) => {
                println!(
                    "registre did not answer {url} ({}); skipping, which proves nothing",
                    why(&error)
                );
                return;
            }
            Err(error) => panic!(
                "registre answered {url} with {}, so the MCP-09 reopening condition cannot \
                 be checked: re-read the MCP-09 decision in docs/01-program/COMPATIBILITY.md \
                 and fix this check",
                why(&error)
            ),
        }
    }
    let (open, all) = (counts[0], counts[1]);
    println!(
        "registre: {open} open, {all} in the inventory (6, 3 of them test records, on 2026-08-17)"
    );
    assert_eq!(
        open, 0,
        "registre now lists {open} open datasets. MCP-09's revisit condition has fired: \
         re-read the MCP-09 decision in docs/01-program/COMPATIBILITY.md"
    );
    assert!(
        all < 50,
        "registre's inventory holds {all} entries, nearing the fifty that reopens MCP-09 \
         (docs/01-program/COMPATIBILITY.md)"
    );
}

#[tokio::test]
#[ignore = "resolves two openbaladiati.tn subdomains and reads its REST index"]
async fn openbaladiati_still_publishes_no_dataset_interface() {
    // A data catalogue at the names one is usually given: CKAN's action API, which DKAN
    // 7 also serves, or DKAN 2's metastore.
    for host in ["data.openbaladiati.tn", "catalog.openbaladiati.tn"] {
        if tokio::net::lookup_host((host, 443)).await.is_err() {
            println!("{host}: does not resolve");
            continue;
        }
        for path in [
            "/api/3/action/status_show",
            "/api/1/metastore/schemas/dataset/items",
        ] {
            let url = Url::parse(&format!("https://{host}{path}")).expect("url");
            match client(TlsProfile::Standard, host)
                .get_json::<serde_json::Value>(&url)
                .await
            {
                Ok(answer) => panic!(
                    "{host}{path} answers as a data catalogue ({answer}). MCP-10's re-check \
                     trigger has fired: re-read docs/02-server-specs/MCP-10-openbaladiati-10.md § 5"
                ),
                Err(error) => println!("{host}{path}: no catalogue answers ({})", why(&error)),
            }
        }
    }

    // A dataset route in WordPress's own REST index.
    let url = Url::parse("https://openbaladiati.tn/wp-json/").expect("url");
    let index = match client(TlsProfile::Standard, "openbaladiati.tn")
        .get_json::<serde_json::Value>(&url)
        .await
    {
        Ok(index) => index,
        Err(error) => {
            println!(
                "openbaladiati.tn/wp-json/ did not answer ({}); skipping, which proves nothing",
                why(&error)
            );
            return;
        }
    };
    let routes: Vec<&String> = index
        .get("routes")
        .and_then(serde_json::Value::as_object)
        .map(|routes| routes.keys().collect())
        .unwrap_or_default();
    println!("openbaladiati.tn/wp-json/: {} routes", routes.len());
    let datasets: Vec<&&String> = routes
        .iter()
        .filter(|route| {
            let route = route.to_lowercase();
            ["dataset", "ckan", "dkan", "datastore", "jeux-de-donnees"]
                .iter()
                .any(|word| route.contains(word))
        })
        .collect();
    assert!(
        datasets.is_empty(),
        "openbaladiati.tn's REST index now has dataset routes {datasets:?}. MCP-10's re-check \
         trigger has fired: re-read docs/02-server-specs/MCP-10-openbaladiati-10.md § 5"
    );
}

#[tokio::test]
#[ignore = "asks crates.io for pdf-extract's newest release"]
async fn pdf_extract_has_published_nothing_past_0_12() {
    let url = Url::parse("https://crates.io/api/v1/crates/pdf-extract").expect("url");
    let answer = match client(TlsProfile::Standard, "crates.io")
        .get_json::<serde_json::Value>(&url)
        .await
    {
        Ok(answer) => answer,
        Err(error) => {
            println!(
                "crates.io did not answer ({}); skipping, which proves nothing",
                why(&error)
            );
            return;
        }
    };
    let newest = answer["crate"]["max_stable_version"]
        .as_str()
        .expect("crates.io names the newest stable version")
        .to_owned();
    println!("pdf-extract: newest stable release is {newest}");
    assert!(
        newest.starts_with("0.12."),
        "pdf-extract has published {newest}. The ttf-parser acceptance in \
         docs/01-program/SECURITY-MODEL.md § Accepted advisories is to be revisited: check \
         whether {newest} still pulls ttf-parser through lopdf"
    );
}

/// The accepted `ttf-parser` advisory is still informational, with nothing patched.
///
/// Both scanners ignore RUSTSEC-2026-0192 by id (`deny.toml`, `.cargo/audit.toml`), so if
/// it were reclassified as a vulnerability, `security-scan` would not say so. This reads
/// the advisory itself.
#[tokio::test]
#[ignore = "reads one advisory from the RustSec database on GitHub"]
async fn the_ttf_parser_advisory_is_still_only_unmaintained() {
    let host = "raw.githubusercontent.com";
    let url = Url::parse(&format!(
        "https://{host}/rustsec/advisory-db/main/crates/ttf-parser/RUSTSEC-2026-0192.md"
    ))
    .expect("url");
    let advisory = match client(TlsProfile::Standard, host).get_bytes(&url).await {
        Ok(body) => String::from_utf8_lossy(&body).into_owned(),
        Err(error) => {
            println!(
                "the advisory database did not answer ({}); skipping, which proves nothing",
                why(&error)
            );
            return;
        }
    };
    println!("RUSTSEC-2026-0192: {} bytes", advisory.len());
    assert!(
        advisory.contains("informational = \"unmaintained\"") && advisory.contains("patched = []"),
        "RUSTSEC-2026-0192 is no longer an unpatched, informational advisory. The \
         ttf-parser acceptance in docs/01-program/SECURITY-MODEL.md § Accepted advisories \
         is to be revisited now: both scanners ignore this id, so nothing else will say so"
    );
}

#[test]
#[ignore = "no network, but inside the live gate, where every test is ignored (live_gating.rs)"]
fn the_register_summary_line_is_read() {
    assert_eq!(found("<p>0 Jeux de données trouvé(s)</p>"), Some(0));
    assert_eq!(found("x>6 Jeux de données trouvé(s)"), Some(6));
    assert_eq!(found("no summary"), None);
}
