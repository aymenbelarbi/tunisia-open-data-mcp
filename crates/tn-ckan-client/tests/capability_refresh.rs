//! A client that stays up through a portal change learns the change (#281).
//!
//! A fake portal on a local socket whose `status_show` is switched between calls. No
//! portal is contacted and no feature is needed.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tn_ckan_client::{
    Capabilities, CapabilityRefresh, CkanClient, CkanClientConfig, CkanError, StatusShow,
};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

/// What the portal currently says about itself.
struct Portal {
    datastore: AtomicBool,
    down: AtomicBool,
    stall: AtomicBool,
    status_requests: AtomicUsize,
    base: String,
}

impl Portal {
    async fn serving(datastore: bool) -> Arc<Self> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let portal = Arc::new(Self {
            datastore: AtomicBool::new(datastore),
            down: AtomicBool::new(false),
            stall: AtomicBool::new(false),
            status_requests: AtomicUsize::new(0),
            base: format!("http://{}", listener.local_addr().expect("address")),
        });
        let state = Arc::clone(&portal);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let state = Arc::clone(&state);
                tokio::spawn(async move {
                    let mut request = vec![0_u8; 16 * 1024];
                    let read = socket.read(&mut request).await.unwrap_or(0);
                    let text = String::from_utf8_lossy(&request[..read]).into_owned();
                    let line = text.lines().next().unwrap_or_default();
                    let (status, body) = if line.contains("status_show") {
                        state.status_requests.fetch_add(1, Ordering::SeqCst);
                        if state.stall.load(Ordering::SeqCst) {
                            tokio::time::sleep(Duration::from_secs(30)).await;
                        }
                        if state.down.load(Ordering::SeqCst) {
                            ("503 Service Unavailable", String::new())
                        } else {
                            let extensions: Vec<&str> = if state.datastore.load(Ordering::SeqCst) {
                                vec!["datastore", "xloader"]
                            } else {
                                vec!["scheming"]
                            };
                            let body = serde_json::json!({
                                "success": true,
                                "result": { "ckan_version": "2.10.4", "extensions": extensions },
                            });
                            ("200 OK", body.to_string())
                        }
                    } else {
                        let body = serde_json::json!({
                            "success": true,
                            "result": { "fields": [], "records": [], "total": 0 },
                        });
                        ("200 OK", body.to_string())
                    };
                    let response = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n\
                         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = socket.write_all(response.as_bytes()).await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        portal
    }

    /// A client that detected `known` at connect and refreshes by `policy`.
    fn client(&self, known: Capabilities, policy: CapabilityRefresh) -> CkanClient {
        let allowlist =
            tn_http::HostAllowlist::from_hosts([self.base.trim_start_matches("http://")]);
        let http = tn_http::PortalClient::with_profile(
            tn_http::TlsProfile::PlaintextHttp,
            allowlist.clone(),
            tn_http::PortalClientConfig {
                request_timeout: Duration::from_secs(10),
                retry: tn_http::RetryPolicy::none(),
                requests_per_second: 1_000,
                burst: 1_000,
                ..tn_http::PortalClientConfig::default()
            },
        )
        .expect("client builds");
        let mut config = CkanClientConfig::new(&self.base).expect("base URL");
        config.allowlist = allowlist;
        CkanClient::over(http, config, known).with_capability_refresh(policy)
    }

    fn status_requests(&self) -> usize {
        self.status_requests.load(Ordering::SeqCst)
    }
}

fn from_extensions(names: &[&str]) -> Capabilities {
    let status: StatusShow = serde_json::from_value(serde_json::json!({
        "ckan_version": "2.10.4",
        "extensions": names,
    }))
    .expect("a status_show");
    Capabilities::from_status(&status)
}

const HOUR: Duration = Duration::from_secs(3600);

fn is_unsupported<T>(outcome: &Result<T, CkanError>) -> bool {
    matches!(outcome, Err(CkanError::Unsupported { .. }))
}

#[tokio::test]
async fn gating_changes_after_the_refresh_trigger_and_not_before_it() {
    let portal = Portal::serving(false).await;
    let policy = CapabilityRefresh {
        max_age: HOUR,
        min_gap: Duration::from_millis(300),
    };
    let client = portal.client(from_extensions(&["scheming"]), policy);

    // The portal now has a DataStore. Within `min_gap` of the last probe the client
    // still goes by what it knows, and asks nothing.
    portal.datastore.store(true, Ordering::SeqCst);
    assert!(is_unsupported(&client.datastore_search("r", 10, 0).await));
    assert_eq!(portal.status_requests(), 0, "no probe before the trigger");
    assert!(!client.capabilities().datastore);

    // Past `min_gap`, the first refused call probes, sees the change and goes ahead.
    tokio::time::sleep(Duration::from_millis(350)).await;
    client
        .datastore_search("r", 10, 0)
        .await
        .expect("the refusal was stale");
    assert_eq!(portal.status_requests(), 1);
    assert!(client.capabilities().datastore);

    // And the other way: a removed DataStore is learned at `max_age`.
    let aging = portal.client(
        from_extensions(&["datastore"]),
        CapabilityRefresh {
            max_age: Duration::from_millis(300),
            min_gap: HOUR,
        },
    );
    portal.datastore.store(false, Ordering::SeqCst);
    aging
        .datastore_search("r", 10, 0)
        .await
        .expect("fresh enough");
    tokio::time::sleep(Duration::from_millis(350)).await;
    assert!(is_unsupported(&aging.datastore_search("r", 10, 0).await));
    assert!(!aging.capabilities().datastore);
}

#[tokio::test]
async fn a_failed_reprobe_leaves_the_previous_capabilities_in_place() {
    let portal = Portal::serving(true).await;
    let client = portal.client(
        from_extensions(&["datastore"]),
        CapabilityRefresh {
            max_age: Duration::ZERO,
            min_gap: Duration::ZERO,
        },
    );
    portal.down.store(true, Ordering::SeqCst);
    // The probe fails, and the call goes on with what the client knew.
    client
        .datastore_search("r", 10, 0)
        .await
        .expect("a portal that is briefly down does not erase working knowledge");
    assert!(client.capabilities().datastore);
    assert!(portal.status_requests() >= 1);
    assert!(
        client.refresh_failure().is_some(),
        "the failure is recorded"
    );

    portal.down.store(false, Ordering::SeqCst);
    client.refresh_capabilities().await.expect("recovered");
    assert_eq!(client.refresh_failure(), None);
}

#[tokio::test]
async fn concurrent_calls_during_a_refresh_see_one_list_or_the_other() {
    let portal = Portal::serving(true).await;
    let client = portal.client(
        from_extensions(&["scheming"]),
        CapabilityRefresh {
            max_age: Duration::ZERO,
            min_gap: Duration::ZERO,
        },
    );
    let old = (*client.capabilities()).clone();
    let new = from_extensions(&["datastore", "xloader"]);
    let mut tasks = Vec::new();
    for i in 0..32 {
        let client = client.clone();
        let (old, new) = (old.clone(), new.clone());
        tasks.push(tokio::spawn(async move {
            let outcome = client.datastore_search("r", 10, 0).await;
            assert!(outcome.is_ok() || is_unsupported(&outcome));
            let seen = (*client.capabilities()).clone();
            assert!(seen == old || seen == new, "a mixed list in call {i}");
        }));
    }
    for task in tasks {
        task.await.expect("no panic");
    }
    assert!(client.capabilities().datastore, "the refresh landed");
}

#[tokio::test]
async fn a_refresh_that_changes_the_list_tells_the_observer_once() {
    let portal = Portal::serving(false).await;
    let seen: Arc<Mutex<Vec<(bool, bool)>>> = Arc::default();
    let sink = Arc::clone(&seen);
    let client = portal
        .client(from_extensions(&["scheming"]), CapabilityRefresh::default())
        .with_capability_observer(Arc::new(move |before, after| {
            sink.lock()
                .unwrap()
                .push((before.datastore, after.datastore));
        }));
    assert!(
        !client.refresh_capabilities().await.expect("probe"),
        "same list"
    );
    portal.datastore.store(true, Ordering::SeqCst);
    assert!(
        client.refresh_capabilities().await.expect("probe"),
        "changed"
    );
    assert!(
        !client.refresh_capabilities().await.expect("probe"),
        "same list"
    );
    assert_eq!(*seen.lock().unwrap(), vec![(false, true)]);
}

#[tokio::test]
async fn a_call_dropped_while_it_probes_does_not_stop_later_probes() {
    // A caller that gives up (a timeout, a cancelled request) drops the future that was
    // probing. The next call must still be able to probe.
    let portal = Portal::serving(true).await;
    let client = portal.client(
        from_extensions(&["scheming"]),
        CapabilityRefresh {
            max_age: Duration::ZERO,
            min_gap: Duration::ZERO,
        },
    );
    portal.stall.store(true, Ordering::SeqCst);
    let abandoned = tokio::time::timeout(
        Duration::from_millis(200),
        client.datastore_search("r", 10, 0),
    )
    .await;
    assert!(abandoned.is_err(), "the probe was still waiting");
    assert_eq!(portal.status_requests(), 1);

    portal.stall.store(false, Ordering::SeqCst);
    client
        .datastore_search("r", 10, 0)
        .await
        .expect("a later call probes and sees the DataStore");
    assert!(client.capabilities().datastore);
}
