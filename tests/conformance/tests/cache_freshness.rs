//! Does every cached answer say when it was actually fetched?
//!
//! # The defect this exists to prevent, in its own words
//!
//! `tn_cache::Cache::get_or_refresh` serves the last complete value when a refresh fails.
//! That is deliberate and right — a ministry website being briefly down should not turn a
//! working answer into an error — and it logs a warning saying so.
//!
//! What it returns is `Cached<T>`: a value **and** its freshness. On 2026-08-20, of the
//! seven call sites in this workspace, **five took `.value` and dropped `.freshness` on the
//! floor.** Two consequences follow from one discarded field:
//!
//! - no `Caveat::Stale`, so the model is not told the portal did not answer;
//! - `retrieved_at` stamped with *now*, because that is what the surrounding code had to
//!   hand — so the answer states a fetch time at which nothing was fetched.
//!
//! The second is the worse one. A missing caveat is an omission. A timestamp naming a
//! moment when nothing happened is an assertion, and `retrieved_at` documents itself as
//! *"When it was fetched"* — a caller checking freshness the way the field invites is told
//! the data is current.
//!
//! **The reasoning was already written down, at one of the two sites that got it right.**
//! `rows.rs` carries a paragraph explaining that serving a cached value while claiming the
//! portal was asked *"said something untrue to the model"*. It is correct and thorough, and
//! it is in the file that did not need it.
//!
//! # Why a ledger rather than a lint
//!
//! Discarding a struct field is not a mistake a compiler can see: `cached.value` is a
//! perfectly ordinary field access. What makes it wrong is a fact about the surrounding
//! answer, which is exactly the kind of thing an explicit list can hold and a type cannot.
//!
//! So this is the shape that has worked several times in this repository — the tool-count
//! guard, the prescribed-name ledger, `ASSEMBLERS` and `ERROR_PATHS` in `sanitisation.rs`:
//! **an explicit list, a rule about it that fails by naming what broke, and a scan that
//! fails when the tree grows an entry the list does not have.** The third part is the one
//! that matters, because absent from the list is precisely what all five defects looked
//! like.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use rmcp::handler::server::wrapper::Parameters;
use tn_cache::{Clock as _, ManualClock};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

/// One `get_or_refresh` call site.
struct CacheSite {
    /// The file holding the call.
    file: &'static str,
    /// What is cached there.
    caches: &'static str,
    /// The needle proving this file **reads** the freshness off the `Cached`.
    ///
    /// `cache_age(&…freshness)` at the three crawl and INS servers, `freshness.age()` in
    /// `rows.rs`, which builds the `CacheAge` inline. This ledger is the cheap half of the
    /// guard and only proves the read exists; the tests below it prove the answer is dated
    /// from it (#159).
    ///
    /// The receiver is part of the needle on purpose. The first version of this looked
    /// for `stale_age` alone — which also matches the *parameter* of every
    /// `from_cache` call and the local variable holding the result, so deleting the read
    /// and passing `None` left the guard green. It was found by breaking the thing it
    /// forbids and watching it pass, which is the only reason to do that.
    surfaces: &'static str,
    /// Where the caller can read the result, or why it cannot.
    reaches_the_caller: &'static str,
}

const CACHE_SITES: &[CacheSite] = &[
    CacheSite {
        file: "crates/tn-ckan-server/src/rows.rs",
        caches: "parsed tabular files",
        surfaces: "freshness.age()",
        reaches_the_caller: "ResultEnvelope::from_cache via rows::finish. This site \
                             attached Caveat::Stale from the day it was written and still \
                             dated the answer `now`, so the caveat and the timestamp \
                             contradicted each other two fields apart",
    },
    CacheSite {
        file: "crates/tn-ckan-server/src/fanout.rs",
        caches: "the per-item DataStore reads of the climate, agridata and taxi fan-outs",
        surfaces: "freshness.age()",
        reaches_the_caller: "ResultEnvelope::from_cache via PortalId::envelope_aged; the \
                             ages of the reads are combined with older(). The policy has no \
                             grace, so a value is never served stale",
    },
    CacheSite {
        file: "crates/tn-ckan-server/src/places.rs",
        caches: "the merged place listing of each portal collection",
        surfaces: "cached.freshness.age()",
        reaches_the_caller: "ResultEnvelope::from_cache in find_in_on. The policy has no \
                             grace, so the age is the time since the read and the answer is \
                             never stale",
    },
    CacheSite {
        file: "crates/tn-html-crawl/src/environnement_server.rs",
        caches: "the workbook discovery, and each parsed inventory table",
        surfaces: "cache_age(&",
        reaches_the_caller: "ResultEnvelope::from_cache on both tools; the two ages are \
                             combined with max(), because an answer is only as fresh as \
                             its oldest part",
    },
    CacheSite {
        file: "crates/tn-html-crawl/src/interieur_server.rs",
        caches: "the 21-page catalogue crawl, and each dataset detail page",
        surfaces: "cache_age(&",
        reaches_the_caller: "ResultEnvelope::from_cache on three tools, \
                             DocumentMetadata on fetch, and each hit's `retrieved_at` on \
                             the generic `search` (#380)",
    },
    CacheSite {
        file: "crates/tn-publications/src/server.rs",
        caches: "the address of each publication's file, and each parsed series",
        surfaces: "file.freshness.age()",
        reaches_the_caller: "ResultEnvelope::from_cache on read_publication_table and, through \
                             it, fetch; the two ages are combined with older(), because an \
                             answer is only as fresh as its oldest part",
    },
    CacheSite {
        file: "crates/tn-geo-server/src/features/store.rs",
        caches: "each layer of places, read whole from its map service or its file",
        surfaces: "held.freshness.age()",
        reaches_the_caller: "ResultEnvelope::from_cache on find_geographic_features, where the \
                             ages of the layers are combined with older(), and `retrieved_at` of \
                             each entry of `sources`; the same on get_geographic_evidence. A \
                             dated copy is not a cache entry: the answer carries its own date",
    },
    CacheSite {
        file: "crates/tn-geo-server/src/grids/store.rs",
        caches: "the parts of a grid file that hold its head, its index and the block of a cell",
        surfaces: "held.freshness.age()",
        reaches_the_caller: "ResultEnvelope::for_portal on read_grid_values, stamped with the \
                             time the oldest of the parts was fetched, and a stale caveat when \
                             one is past its window; the same on get_geographic_evidence",
    },
    CacheSite {
        file: "crates/tn-ins-client/src/server.rs",
        caches: "the cube catalogue, and each dimension's elements",
        surfaces: "cache_age(&",
        reaches_the_caller: "ResultEnvelope::from_cache via InsMcpServer::envelope; the \
                             catalogue and dimension ages are combined with max()",
    },
];

/// Every site that caches an answer must say when it was fetched.
///
/// The source-text half. `a_value_served_from_inside_its_window_is_dated_when_it_was_fetched`
/// below is the behavioural half: it seeds, ages and reads.
#[test]
fn every_cache_site_surfaces_staleness() {
    for site in CACHE_SITES {
        let source = std::fs::read_to_string(repo_path(site.file))
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", site.file));
        assert!(
            source.contains(site.surfaces),
            "{} caches {} and no longer contains `{}`, so a value served after a failed \
             refresh reaches the caller dated `now` with no Caveat::Stale. It should \
             reach it as: {}",
            site.file,
            site.caches,
            site.surfaces,
            site.reaches_the_caller
        );
    }
}

/// The ledger cannot fall behind the tree.
///
/// Without this, an eighth call site added tomorrow is simply absent — and absent is what
/// all five defects looked like.
#[test]
fn every_get_or_refresh_is_in_the_ledger() {
    let mut found: BTreeSet<String> = BTreeSet::new();
    for entry in walk(&repo_path("crates")) {
        let relative = tn_conformance::relative(&entry, &repo_path(""));
        // `tn-cache` defines it; the rule is about the callers.
        if relative.starts_with("crates/tn-cache/") {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(&entry) else {
            continue;
        };
        // The call, not a doc comment discussing one — `rows.rs` explains at length why
        // it uses `get_or_refresh` rather than a hand-rolled miss, and counting that
        // sentence is the mistake the live-suite scheduling guard made twice.
        if source.lines().any(|l| {
            !l.trim_start().starts_with("//")
                && (l.contains(".get_or_refresh(") || l.contains(".get_or_refresh_remembering("))
        }) {
            found.insert(relative);
        }
    }

    assert!(
        found.len() >= 4,
        "only {} caching files found; the scan is broken, not the tree: {found:?}",
        found.len()
    );

    let listed: BTreeSet<&str> = CACHE_SITES.iter().map(|s| s.file).collect();
    for file in &found {
        assert!(
            listed.contains(file.as_str()),
            "{file} calls `get_or_refresh` and is not in CACHE_SITES. Add it, and say what \
             it does with the freshness — a value served after a failed refresh must not \
             reach the caller stamped with the time the answer was assembled."
        );
    }
    for site in CACHE_SITES {
        assert!(
            found.contains(site.file),
            "CACHE_SITES names {}, which no longer calls `get_or_refresh`",
            site.file
        );
    }
}

/// Repo-relative path.
fn repo_path(relative: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

/// Every `.rs` file under a directory.
fn walk(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n == "target") {
                    continue;
                }
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    out
}

// ---------------------------------------------------------------------- behaviour (#159)

/// How far each test ages a cached value: inside the shortest freshness window of any of
/// the four paths (twelve hours for a crawl index), so the value is **fresh**, not stale.
const AGED: u64 = 11 * 60 * 60;

/// The unix time now, from the system clock the envelopes use.
fn system_now() -> u64 {
    tn_cache::SystemClock.now_unix()
}

/// A cache clock that starts at the system time and can be moved forward.
fn manual_clock() -> Arc<ManualClock> {
    Arc::new(ManualClock::new(system_now()))
}

/// `retrieved_at` as the envelope renders it for `unix`.
fn rendered(unix: u64) -> String {
    tn_mcp_common::Provenance::new("any", unix).retrieved_at
}

/// A value read from the cache `AGED` seconds after it was written must say it was fetched
/// then, not now. The system clock stamps the answer and the controlled clock ages the
/// entry, so the right answer is `now - AGED` and the wrong one is `now`; the window
/// between them is wide enough that a slow machine cannot blur the two.
fn assert_dated_from_the_fetch(path: &str, retrieved_at: &str) {
    let now = system_now();
    let (earliest, latest) = (rendered(now - AGED - 300), rendered(now - AGED + 300));
    assert!(
        retrieved_at >= earliest.as_str() && retrieved_at <= latest.as_str(),
        "{path}: a value served from inside its freshness window, fetched {AGED} s ago, was \
         reported as retrieved at {retrieved_at}; the fetch was at about {latest} and the \
         call is at {}. The answer states a fetch time at which nothing was fetched.",
        rendered(now)
    );
}

type Answer = (&'static str, &'static str, Vec<u8>);

/// A loopback upstream answering every request with `answer`; returns its base URL and how
/// many requests it has seen, which is how a test knows the second call came from the
/// cache.
async fn upstream(
    answer: impl Fn(&str, &str) -> Answer + Send + Sync + 'static,
) -> (String, Arc<Mutex<usize>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let count = Arc::new(Mutex::new(0_usize));
    let seen = Arc::clone(&count);
    let answer = Arc::new(answer);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let seen = Arc::clone(&seen);
            let answer = Arc::clone(&answer);
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut buffer = [0_u8; 8192];
                let text = loop {
                    let Ok(read) = socket.read(&mut buffer).await else {
                        return;
                    };
                    if read == 0 {
                        return;
                    }
                    request.extend_from_slice(&buffer[..read]);
                    let text = String::from_utf8_lossy(&request).into_owned();
                    if let Some(end) = text.find("\r\n\r\n") {
                        let length = text
                            .lines()
                            .find_map(|line| {
                                line.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|n| n.trim().parse::<usize>().unwrap_or(0))
                            })
                            .unwrap_or(0);
                        if request.len() >= end + 4 + length {
                            break text;
                        }
                    }
                };
                *seen.lock().unwrap() += 1;
                let mut words = text.split_whitespace();
                let _method = words.next();
                let path = words.next().unwrap_or_default().to_owned();
                let (status, content_type, body) = answer(&path, &text);
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(&body).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    (base, count)
}

fn loopback_http(base: &str) -> tn_http::PortalClient {
    tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        tn_http::HostAllowlist::from_hosts([base.trim_start_matches("http://")]),
        tn_http::PortalClientConfig {
            request_timeout: std::time::Duration::from_secs(20),
            retry: tn_http::RetryPolicy::none(),
            refuse_plaintext: false,
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client builds")
}

fn fixture(path: &str) -> Vec<u8> {
    std::fs::read(repo_path(path)).unwrap_or_else(|e| panic!("fixture {path}: {e}"))
}

/// **The guard.** Each of the four read paths is called twice with a controlled clock:
/// the second call comes from the cache, `AGED` seconds after the first, and must report
/// the time the value was fetched.
///
/// It fails when the age is dropped at a call site: replace `cache_age(&…freshness)` with
/// `CacheAge::NOW` (or `Fresh` loses its age) and every assertion below names the path
/// that dated a day-old value `now`. The upstream is asked nothing on the second call, so
/// the test cannot pass by refetching.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_value_served_from_inside_its_window_is_dated_when_it_was_fetched() {
    // ------------------------------------------------------------------- INS catalogue
    {
        let (base, asked) = upstream(|_, _| {
            (
                "200 OK",
                "text/xml; charset=utf-8",
                fixture("fixtures/ins/get_structure.xml"),
            )
        })
        .await;
        let clock = manual_clock();
        let catalogue = tn_cache::Cache::in_memory_with_clock(
            tn_cache::policy::presets::ins_catalogue(),
            clock.clone(),
        );
        let client = tn_ins_client::InsClient::over(
            loopback_http(&base),
            url::Url::parse(&base).expect("base"),
        );
        let server = tn_ins_client::InsMcpServer::over(client, catalogue);

        let first = server.list_ins_cubes().await.expect("first call").0;
        let requests = *asked.lock().unwrap();
        assert!(requests > 0, "the first call did not reach the upstream");
        assert!(first.source.retrieved_at >= rendered(system_now() - 300));

        clock.advance_secs(AGED);
        let second = server.list_ins_cubes().await.expect("second call").0;
        assert_eq!(
            *asked.lock().unwrap(),
            requests,
            "ins: the second call refetched"
        );
        assert_dated_from_the_fetch("ins list_ins_cubes", &second.source.retrieved_at);
        assert!(
            second
                .caveats
                .iter()
                .all(|c| !matches!(c, tn_mcp_common::Caveat::Stale { .. })),
            "a value inside its window is not stale"
        );

        let cube = first.data.cubes.first().expect("a cube").id.clone();
        let fetched = server
            .fetch(Parameters(tn_ins_client::InsFetchArgs {
                id: format!("ins:cube:{cube}"),
            }))
            .await
            .expect("fetch")
            .0;
        assert_dated_from_the_fetch(
            "ins fetch",
            &fetched.metadata.expect("metadata").retrieved_at,
        );
    }

    // -------------------------------------------------------------- interior, crawl
    {
        let (base, asked) = upstream(|path, _| {
            let file = if path.starts_with("/fr/catalog/") {
                "crates/tn-html-crawl/fixtures/interieur-totals-table-2026-08-17.html"
            } else {
                "crates/tn-html-crawl/fixtures/interieur-listing-2026-08-15.html"
            };
            ("200 OK", "text/html; charset=utf-8", fixture(file))
        })
        .await;
        let clock = manual_clock();
        let client = tn_html_crawl::InterieurClient::over(
            loopback_http(&base),
            url::Url::parse(&format!("{base}/")).expect("root"),
        );
        let server = tn_html_crawl::InterieurMcpServer::over_with_clock(client, clock.clone());
        let search =
            || server.search_interior_datasets(Parameters(tn_html_crawl::SearchArgs::default()));
        let fetch = || {
            server.fetch(Parameters(tn_html_crawl::InteriorFetchArgs {
                id: "interieur:dataset:recorded".to_owned(),
            }))
        };

        let generic = || {
            server.search(Parameters(tn_html_crawl::InteriorSearchArgs {
                query: String::new(),
            }))
        };
        search().await.expect("first search");
        fetch().await.expect("first fetch");
        generic().await.expect("first generic search");
        let requests = *asked.lock().unwrap();

        clock.advance_secs(AGED);
        let second = search().await.expect("second search").0;
        let hits = generic().await.expect("second generic search").0;
        let first_hit = hits.results.first().expect("the recorded listing has hits");
        assert_dated_from_the_fetch("interior generic search", &first_hit.retrieved_at);
        let fetched = fetch().await.expect("second fetch").0;
        assert_eq!(
            *asked.lock().unwrap(),
            requests,
            "interior: a call refetched"
        );
        assert_dated_from_the_fetch(
            "interior search_interior_datasets",
            &second.source.retrieved_at,
        );
        assert_dated_from_the_fetch(
            "interior fetch",
            &fetched.metadata.expect("metadata").retrieved_at,
        );
    }

    // ----------------------------------------------------------------- environment
    {
        let page = fixture("fixtures/html/environnement_open_data.html");
        let workbook = fixture("fixtures/xlsx/inventaire_ANGED.xlsx");
        let (base, asked) = upstream(move |path, _| {
            if path.ends_with(".xlsx") {
                (
                    "200 OK",
                    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                    workbook.clone(),
                )
            } else {
                ("200 OK", "text/html; charset=utf-8", page.clone())
            }
        })
        .await;
        let clock = manual_clock();
        let client = tn_html_crawl::EnvironnementClient::over(
            loopback_http(&base),
            url::Url::parse(&format!("{base}/open-data")).expect("page"),
        );
        let server = tn_html_crawl::EnvironnementMcpServer::over_with_clock(client, clock.clone());
        let list = || server.list_environment_inventories();
        let fetch = || {
            server.fetch(Parameters(tn_html_crawl::EnvironnementFetchArgs {
                id: "environnement:sheet:ANGED".to_owned(),
            }))
        };

        list().await.expect("first list");
        fetch().await.expect("first fetch");
        let requests = *asked.lock().unwrap();

        clock.advance_secs(AGED);
        let second = list().await.expect("second list").0;
        let fetched = fetch().await.expect("second fetch").0;
        assert_eq!(
            *asked.lock().unwrap(),
            requests,
            "environment: a call refetched"
        );
        assert_dated_from_the_fetch(
            "environment list_environment_inventories",
            &second.source.retrieved_at,
        );
        assert_dated_from_the_fetch(
            "environment fetch",
            &fetched.metadata.expect("metadata").retrieved_at,
        );
    }

    // ------------------------------------------------------------ CKAN file reads
    {
        use tn_ckan_server::{Downloads, PortalId, PortalProfile, ReadArgs};

        const RESOURCE: &str = "0b9d2b1c-6c63-4a3a-8d0c-5f7a1c1e9a11";
        let (base, _) = upstream(|_, _| {
            (
                "200 OK",
                "application/json",
                format!(
                    r#"{{"success":true,"result":{{"id":"{RESOURCE}","url":"https://data.gov.tn/files/x.csv","format":"CSV","datastore_active":false}}}}"#
                )
                .into_bytes(),
            )
        })
        .await;
        let allowlist = tn_http::HostAllowlist::from_hosts([base.trim_start_matches("http://")]);
        let mut config = tn_ckan_client::CkanClientConfig::new(&base).expect("base URL");
        config.allowlist = allowlist;
        let client = tn_ckan_client::CkanClient::over(
            loopback_http(&base),
            config,
            tn_ckan_client::Capabilities::default(),
        );

        let clock = manual_clock();
        let cache = tn_cache::Cache::in_memory_with_clock(
            tn_cache::policy::presets::parsed_files(),
            clock.clone(),
        );
        // Written at the controlled clock's time, as the first call's download would be.
        let table = tn_tabular::parse_sheet(
            b"a,b\n1,2\n3,4\n",
            tn_tabular::TabularFormat::Csv,
            &tn_tabular::IngestLimits::default(),
            None,
        )
        .expect("a table");
        let key =
            tn_mcp_common::cache_key(&format!("tabular-data-gov-tn-{RESOURCE}")).expect("key");
        let file = tn_ckan_server::ParsedFile::new(
            table,
            &url::Url::parse("https://data.gov.tn/files/x.csv").expect("url"),
            tn_tabular::TabularFormat::Csv,
        );
        cache
            .insert_complete(&key, Arc::new(file))
            .await
            .expect("seeded");
        clock.advance_secs(AGED);

        let args = ReadArgs {
            portal: None,
            resource_id: RESOURCE.to_owned(),
            limit: None,
            offset: None,
            sheet: None,
        };
        let read = tn_ckan_server::read_tabular(
            &client,
            &PortalProfile::of(PortalId::DataGovTn),
            &cache,
            &Arc::new(Downloads::new(None)),
            &args,
        )
        .await
        .expect("a cached read");
        assert_dated_from_the_fetch("ckan read_tabular_resource", &read.source.retrieved_at);
    }
}

/// A clock that moved backwards and an entry written by an earlier process are reported by
/// a stated rule (#159): the first is dated at the call (age zero, never a fetch time in
/// the future), the second keeps the time it was written, because the write time is what
/// the disk holds.
#[tokio::test]
async fn a_clock_that_moved_backwards_dates_the_answer_at_the_call() {
    let clock = Arc::new(ManualClock::new(system_now() + 3 * 60 * 60));
    let catalogue = tn_cache::Cache::in_memory_with_clock(
        tn_cache::policy::presets::ins_catalogue(),
        clock.clone(),
    );
    let key = tn_mcp_common::cache_key("ins-catalogue").expect("key");
    let structure = tn_ins_client::parse_structure(
        &String::from_utf8(fixture("fixtures/ins/get_structure.xml")).expect("utf-8"),
    )
    .expect("catalogue");
    catalogue
        .insert_complete(&key, Arc::new(structure))
        .await
        .expect("seeded");
    // Back to the present: the entry now claims to have been written in the future.
    clock.set(system_now());

    let (base, asked) =
        upstream(|_, _| ("500 Internal Server Error", "text/plain", Vec::new())).await;
    let client =
        tn_ins_client::InsClient::over(loopback_http(&base), url::Url::parse(&base).expect("base"));
    let server = tn_ins_client::InsMcpServer::over(client, catalogue);
    let answer = server.list_ins_cubes().await.expect("served from cache").0;
    assert_eq!(*asked.lock().unwrap(), 0, "the cache was not used");
    assert!(
        answer.source.retrieved_at <= rendered(system_now() + 5)
            && answer.source.retrieved_at >= rendered(system_now() - 300),
        "dated {}",
        answer.source.retrieved_at
    );
}

// ------------------------------------------------------------ parsed-file reads (#153)

const FILE_RESOURCE: &str = "0b9d2b1c-6c63-4a3a-8d0c-5f7a1c1e9a11";

fn resource_record(url: &str) -> Answer {
    (
        "200 OK",
        "application/json",
        format!(
            r#"{{"success":true,"result":{{"id":"{FILE_RESOURCE}","url":"{url}","format":"CSV","datastore_active":false}}}}"#
        )
        .into_bytes(),
    )
}

fn loopback_client(base: &str) -> tn_ckan_client::CkanClient {
    let mut config = tn_ckan_client::CkanClientConfig::new(base).expect("base URL");
    config.allowlist = tn_http::HostAllowlist::from_hosts([base.trim_start_matches("http://")]);
    tn_ckan_client::CkanClient::over(
        loopback_http(base),
        config,
        tn_ckan_client::Capabilities::default(),
    )
}

fn read_args(limit: u32, offset: u32) -> tn_ckan_server::ReadArgs {
    tn_ckan_server::ReadArgs {
        portal: None,
        resource_id: FILE_RESOURCE.to_owned(),
        limit: Some(limit),
        offset: Some(offset),
        sheet: None,
    }
}

async fn seeded(
    clock: &Arc<ManualClock>,
    portal: &str,
    url: &str,
) -> tn_cache::Cache<tn_ckan_server::ParsedFile> {
    let cache = tn_cache::Cache::in_memory_with_clock(
        tn_cache::policy::presets::parsed_files(),
        clock.clone(),
    );
    let mut csv = String::from("a,b\n");
    for i in 0..30 {
        csv.push_str(&format!("{i},{}\n", i * 2));
    }
    let table = tn_tabular::parse_sheet(
        csv.as_bytes(),
        tn_tabular::TabularFormat::Csv,
        &tn_tabular::IngestLimits::default(),
        None,
    )
    .expect("a table");
    let key = tn_mcp_common::cache_key(&format!("tabular-{portal}-{FILE_RESOURCE}")).expect("key");
    cache
        .insert_complete(
            &key,
            Arc::new(tn_ckan_server::ParsedFile::new(
                table,
                &url::Url::parse(url).expect("url"),
                tn_tabular::TabularFormat::Csv,
            )),
        )
        .await
        .expect("seeded");
    cache
}

/// A fresh entry holds the resource record, so N pages of one file make no `resource_show`
/// call at all, and the answer carries the stored download URL.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pages_of_a_cached_file_make_no_metadata_call() {
    use tn_ckan_server::{Downloads, PortalId, PortalProfile};
    let (base, asked) = upstream(|_, _| resource_record("https://data.gov.tn/files/x.csv")).await;
    let client = loopback_client(&base);
    let clock = manual_clock();
    let cache = seeded(&clock, "data-gov-tn", "https://data.gov.tn/files/x.csv").await;
    let profile = PortalProfile::of(PortalId::DataGovTn);
    let downloads = Arc::new(Downloads::new(None));
    for page in 0..6 {
        let read = tn_ckan_server::read_tabular(
            &client,
            &profile,
            &cache,
            &downloads,
            &read_args(5, page * 5),
        )
        .await
        .expect("a cached page");
        assert_eq!(read.data.returned, 5);
        assert_eq!(read.data.source_url, "https://data.gov.tn/files/x.csv");
    }
    assert_eq!(*asked.lock().unwrap(), 0, "a cached page asked the portal");
}

/// The same entry seeded for another portal is not served: the key names the portal.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_portals_with_one_resource_id_do_not_share_an_entry() {
    use tn_ckan_server::{Downloads, PortalId, PortalProfile};
    let (base, asked) = upstream(|_, _| resource_record("https://example.com/x.csv")).await;
    let client = loopback_client(&base);
    let clock = manual_clock();
    // Seeded as the transport portal's file.
    let cache = seeded(&clock, "transport", "https://transport.data.gov.tn/x.csv").await;
    let downloads = Arc::new(Downloads::new(None));
    let own = tn_ckan_server::read_tabular(
        &client,
        &PortalProfile::of(PortalId::Transport),
        &cache,
        &downloads,
        &read_args(5, 0),
    )
    .await
    .expect("the transport portal's own entry");
    assert_eq!(own.data.source_url, "https://transport.data.gov.tn/x.csv");
    assert_eq!(*asked.lock().unwrap(), 0);
    // The national catalog has no entry under that id: it asks the portal, which names a
    // host off the allowlist, so the read fails instead of answering with the other file.
    let other = tn_ckan_server::read_tabular(
        &client,
        &PortalProfile::of(PortalId::DataGovTn),
        &cache,
        &downloads,
        &read_args(5, 0),
    )
    .await;
    assert!(
        other.is_err(),
        "another portal was served this portal's file"
    );
    assert_eq!(*asked.lock().unwrap(), 1);
}

/// With the entry past its freshness window but inside its grace, a failing metadata call
/// still answers from the cache, labelled stale; a portal that answers again after a
/// changed URL is asked once and its new record is what is downloaded.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_failing_metadata_call_serves_the_cached_file_labelled_stale() {
    use tn_ckan_server::{Downloads, PortalId, PortalProfile};
    let (base, asked) =
        upstream(|_, _| ("500 Internal Server Error", "text/plain", Vec::new())).await;
    let client = loopback_client(&base);
    let clock = manual_clock();
    let cache = seeded(&clock, "data-gov-tn", "https://data.gov.tn/files/x.csv").await;
    // Past the 24 h window, inside the further 24 h of grace.
    clock.advance_secs(30 * 60 * 60);
    let read = tn_ckan_server::read_tabular(
        &client,
        &PortalProfile::of(PortalId::DataGovTn),
        &cache,
        &Arc::new(Downloads::new(None)),
        &read_args(5, 0),
    )
    .await
    .expect("served stale");
    assert_eq!(read.data.returned, 5);
    assert!(*asked.lock().unwrap() >= 1, "the refresh did not ask");
    let text = serde_json::to_string(&read).expect("serialises");
    assert!(text.contains("stale"), "not labelled stale: {text}");
}

/// A stale entry is refreshed from the portal's current record: the re-pointed URL is the
/// one tried (here refused as off the allowlist, which proves which URL was read), and
/// the entry is served stale because the refresh failed.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stale_entry_is_refreshed_from_the_records_current_url() {
    use tn_ckan_server::{Downloads, PortalId, PortalProfile};
    let (base, asked) = upstream(|_, _| resource_record("https://example.com/moved.csv")).await;
    let client = loopback_client(&base);
    let clock = manual_clock();
    let cache = seeded(&clock, "data-gov-tn", "https://data.gov.tn/files/x.csv").await;
    clock.advance_secs(30 * 60 * 60);
    let read = tn_ckan_server::read_tabular(
        &client,
        &PortalProfile::of(PortalId::DataGovTn),
        &cache,
        &Arc::new(Downloads::new(None)),
        &read_args(5, 0),
    )
    .await
    .expect("served stale after a refused refresh");
    assert_eq!(
        *asked.lock().unwrap(),
        1,
        "one metadata call for the refresh"
    );
    assert_eq!(read.data.source_url, "https://data.gov.tn/files/x.csv");
    let text = serde_json::to_string(&read).expect("serialises");
    assert!(text.contains("stale"), "not labelled stale: {text}");
}
