//! A record of every request a fake portal received, and the read-only rule applied to it
//! (#212).
//!
//! `read_only.rs` scans source text for names of write operations, which cannot see a
//! name built at run time, another portal's write endpoint or an HTTP method. This is the
//! run-time half: the fake portals the sweeps drive every tool against log the method and
//! path of each request here, and the sweeps then assert that nothing but a `GET`, or a
//! `POST` to one of the INS query operations, ever arrived, and that no path looks like a
//! write.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

/// One request a fake portal received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    /// The HTTP method.
    pub method: String,
    /// The request target, path and query as sent.
    pub path: String,
}

/// The INS query operations: the only `POST`s this family sends.
///
/// Kept in step with `tn_http::READ_ONLY_POST_PATHS`; a test below asserts equality.
pub const INS_QUERY_PATHS: &[&str] = &[
    "/WebApi/GetStructure",
    "/WebApi/GetDimensionElements",
    "/WebApi/GetData",
    "/WebApi/GetDataBorders",
];

/// Fragments that make a path look like a write: CKAN's write actions, the interior
/// ministry's rating endpoint and the usual verbs.
const WRITE_LOOKING: &[&str] = &[
    "rating", "rate", "create", "update", "delete", "upsert", "patch", "purge", "revise", "insert",
    "remove", "submit", "vote", "comment",
];

fn registry() -> &'static Mutex<BTreeMap<String, Vec<Recorded>>> {
    static REGISTRY: OnceLock<Mutex<BTreeMap<String, Vec<Recorded>>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(BTreeMap::new()))
}

/// Record a request that reached the fake portal at `base`.
///
/// # Panics
///
/// If the registry's lock is poisoned.
pub fn record(base: &str, method: &str, path: &str) {
    registry()
        .lock()
        .expect("lock")
        .entry(base.to_owned())
        .or_default()
        .push(Recorded {
            method: method.to_owned(),
            path: path.to_owned(),
        });
}

/// Everything the fake portal at `base` received so far.
///
/// # Panics
///
/// If the registry's lock is poisoned.
#[must_use]
pub fn recorded(base: &str) -> Vec<Recorded> {
    registry()
        .lock()
        .expect("lock")
        .get(base)
        .cloned()
        .unwrap_or_default()
}

/// Why `request` breaks the read-only rule, if it does.
#[must_use]
pub fn violation(request: &Recorded) -> Option<String> {
    let path = request.path.split('?').next().unwrap_or_default();
    match request.method.as_str() {
        "GET" => {}
        "POST" if INS_QUERY_PATHS.contains(&path) => {}
        other => {
            return Some(format!(
                "{other} {}: not a GET or an INS query POST",
                request.path
            ));
        }
    }
    // Words of the last segment, not substrings of a whole path: a dataset slug may contain
    // any word. Split on punctuation and on a lower-to-upper case change, so `ajaxRating`
    // is read as `ajax`, `rating`.
    let last = path.rsplit('/').next().unwrap_or_default();
    let mut spaced = String::new();
    let mut previous_lower = false;
    for c in last.chars() {
        if c.is_uppercase() && previous_lower {
            spaced.push('_');
        }
        previous_lower = c.is_lowercase();
        spaced.push(c.to_ascii_lowercase());
    }
    WRITE_LOOKING
        .iter()
        .find(|word| spaced.split(['_', '-', '.']).any(|part| part == **word))
        .map(|word| {
            format!(
                "{} {}: last path segment looks like a write (`{word}`)",
                request.method, request.path
            )
        })
}

/// Fail unless the fake portal at `base` received at least `at_least` requests and every
/// one of them obeys the read-only rule.
///
/// # Panics
///
/// On a violation, or if too few requests arrived for the check to mean anything.
pub fn assert_read_only(base: &str, at_least: usize) {
    let seen = recorded(base);
    assert!(
        seen.len() >= at_least,
        "only {} requests reached the fake portal: the tools never asked, and their silence \
         proves nothing",
        seen.len()
    );
    let violations: Vec<String> = seen.iter().filter_map(violation).collect();
    assert!(
        violations.is_empty(),
        "a tool sent a request that is not read-only:\n  {}",
        violations.join("\n  ")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: &str, path: &str) -> Recorded {
        Recorded {
            method: method.to_owned(),
            path: path.to_owned(),
        }
    }

    #[test]
    fn gets_and_ins_queries_pass_and_everything_else_fails() {
        assert!(violation(&request("GET", "/api/3/action/package_show?id=x")).is_none());
        assert!(violation(&request("GET", "/fr/datas/some-dataset")).is_none());
        assert!(violation(&request("POST", "/WebApi/GetData")).is_none());
        assert!(violation(&request("POST", "/api/3/action/package_show")).is_some());
        assert!(violation(&request("POST", "/WebApi/DeleteCube")).is_some());
        assert!(violation(&request("PUT", "/anything")).is_some());
        assert!(violation(&request("DELETE", "/anything")).is_some());
    }

    #[test]
    fn a_write_looking_get_fails() {
        assert!(
            violation(&request(
                "GET",
                concat!("/fr/datas/ajax", "_rating?id=158&note=5")
            ))
            .is_some()
        );
        assert!(violation(&request("GET", "/api/3/action/package_create")).is_some());
        assert!(violation(&request("GET", "/api/3/action/datastore_upsert")).is_some());
        assert!(violation(&request("GET", "/fr/datas/ajaxRating?id=1")).is_some());
        assert!(violation(&request("GET", "/api/3/action/resourceCreate")).is_some());
        // A slug that merely contains a word is not a write.
        assert!(violation(&request("GET", "/fr/datas/ratings-of-schools")).is_none());
    }

    #[test]
    fn the_ins_paths_here_are_the_ones_the_http_client_permits() {
        assert_eq!(INS_QUERY_PATHS, tn_http::READ_ONLY_POST_PATHS);
    }
}
