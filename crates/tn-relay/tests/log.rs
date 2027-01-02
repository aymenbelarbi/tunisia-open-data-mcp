//! What a relay writes to its log (#699).
//!
//! Alone in its file: whether a line is logged at all is remembered for the whole process the
//! first time it is reached, so a test beside this one that logs to nowhere would silence it.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::{Arc, Mutex};

use common::{StandIn, TOKEN, post, relay_to, say};
use tn_relay::robots::Rules;

/// What a run writes to its log, kept to be read.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The site, the token's name, the status and the size are logged. What was asked is not.
#[test]
fn the_log_of_a_run_holds_no_path_no_query_and_no_address_of_a_caller() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    // One thread, so that every line of the run reaches this subscriber.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tracing::subscriber::with_default(subscriber, || {
        runtime.block_on(async {
            let site = StandIn::answering("200 OK", b"data".to_vec()).await;
            let rules = Rules::read("Disallow: /closed/", &[]);
            let relay = relay_to(site.as_a_site(rules, 1 << 20), 50).await;
            for (url, token) in [
                (
                    format!("http://{}/secret-path?near=36.8,10.2", site.address),
                    Some(TOKEN),
                ),
                (
                    format!("http://{}/closed/secret-path", site.address),
                    Some(TOKEN),
                ),
                (
                    "https://secret-host.example.org/secret-path".to_owned(),
                    Some(TOKEN),
                ),
                (format!("http://{}/secret-path", site.address), None),
                ("http://127.0.0.1:9/secret-path".to_owned(), Some(TOKEN)),
            ] {
                let _ = say(&relay, &post(&format!(r#"{{"url":"{url}"}}"#), token)).await;
            }
        });
    });
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    let ours: Vec<&str> = log
        .lines()
        .filter(|line| line.contains("tn_relay") || line.contains("tn_http"))
        .collect();
    assert!(
        ours.iter().any(|line| line.contains("caller=\"office\"")
            && line.contains("site=\"127.0.0.1\"")
            && line.contains("answer=\"200\"")
            && line.contains("bytes=4")
            && line.contains("duration_ms=")),
        "{log}"
    );
    for line in &ours {
        for secret in ["secret", "near=", "36.8", "closed/", TOKEN] {
            assert!(!line.contains(secret), "{secret} is in: {line}");
        }
    }
    assert!(
        ours.iter().filter(|line| line.contains("asked")).count() == 5,
        "one line for each request: {log}"
    );
}
