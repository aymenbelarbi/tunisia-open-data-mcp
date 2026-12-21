//! Noticing when a portal changes shape under us.
//!
//! # Why this matters more here than generic telemetry
//!
//! Five of the nine documented endpoints for this family had already drifted or
//! died before a line of code was written. Drift is not an edge case in this
//! project; it is the weather.
//!
//! And it is the *quiet* failure. A portal that goes down produces an error the
//! model reads and reports. A portal that silently drops `ckanext-scheming`,
//! or renames a resource id, or stops loading a table into the DataStore, keeps
//! answering — with less, or with different, data. Nobody gets an exception.
//! The model gets a plausible answer that is wrong, and passes it on.
//!
//! So each signal here is a **silent-wrong-answer risk**, which is exactly the
//! class of failure metrics have to catch because exceptions never will.
//!
//! # Startup-to-startup comparison
//!
//! Three of the five signals are only visible by comparing against what was
//! true last time. [`Baseline`] is a small JSON file of fingerprints for that
//! purpose. It is deliberately *not* built on `tn-cache`: a baseline has no
//! TTL, must never be evicted, and is compared rather than served — none of
//! that crate's machinery applies, and depending on it would make this crate
//! non-leaf for no gain.
//!
//! **A missing baseline is not drift.** The first run on a new machine has
//! nothing to compare against, and alarming then would train an operator to
//! ignore the signal — which is the only failure mode that matters for an
//! alert.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::metrics::Metrics;

/// Something changed upstream that could make an answer quietly wrong.
///
/// Every variant carries enough detail to act on without a second lookup: an
/// alert that only says "drift detected" costs an operator the same
/// investigation every time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DriftSignal {
    /// A portal's detected CKAN extensions changed between startups.
    ///
    /// `scheming` disappearing means non-vanilla fields stop arriving;
    /// `spatial` disappearing means geographic filters silently match nothing.
    CkanCapabilitiesChanged {
        /// Portal identifier, as the registry names it.
        portal: String,
        /// Extensions present now and absent before.
        added: Vec<String>,
        /// Extensions present before and absent now. The dangerous direction.
        removed: Vec<String>,
    },
    /// A resource id pinned in a server's source no longer resolves.
    ///
    /// Portal-specific domain tools (the place listings of `tn-ckan-server`, which
    /// emits this) are built on these pinned ids, so a disappeared id turns a working
    /// tool into one that always fails. No `resources.toml` file is read.
    MappedResourceMissing {
        /// Portal identifier.
        portal: String,
        /// The tool or mapping that referenced it.
        referenced_by: String,
        /// The id that no longer resolves.
        resource_id: String,
    },
    /// A resource stopped being `datastore_active`.
    ///
    /// Row-level querying silently degrades to file download, which returns
    /// different data in a different shape.
    DatastoreDeactivated {
        /// Portal identifier.
        portal: String,
        /// The resource that lost its DataStore table.
        resource_id: String,
    },
    /// A scraper's selector matched nothing on a page that previously had
    /// matches.
    ///
    /// The environment ministry publishes exactly seven workbooks. Zero is
    /// never a plausible answer, so it means a redesign, not a withdrawal.
    SelectorMatchedNothing {
        /// The page that was harvested.
        page: String,
        /// The selector, or a description of the file filter.
        selector: String,
        /// How many were expected.
        expected: usize,
        /// How many were found.
        found: usize,
    },
    /// The pinned Sectigo intermediate is approaching its `notAfter`.
    ///
    /// It expires in 2036, so this should never fire — but a pin that expires
    /// unnoticed takes two portals offline at once, and the check costs
    /// nothing.
    PinnedCertificateExpiring {
        /// Days until the vendored certificate expires.
        days_remaining: u64,
    },
}

impl DriftSignal {
    /// The stable `drift_kind` value, for alert rules that must not break when
    /// the human-readable message is reworded.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::CkanCapabilitiesChanged { .. } => "ckan_capabilities_changed",
            Self::MappedResourceMissing { .. } => "mapped_resource_missing",
            Self::DatastoreDeactivated { .. } => "datastore_deactivated",
            Self::SelectorMatchedNothing { .. } => "selector_matched_nothing",
            Self::PinnedCertificateExpiring { .. } => "pinned_certificate_expiring",
        }
    }

    /// Log this signal at `warn`, and count it.
    ///
    /// One event, with `drift_kind` always present, so a single alert rule
    /// (`drift_kind` exists AND level >= WARN) covers every case including ones
    /// added later.
    pub fn emit(&self, metrics: &Metrics) {
        metrics.record_drift();
        let detail = serde_json::to_string(self)
            .unwrap_or_else(|_| format!("{{\"kind\":\"{}\"}}", self.kind()));

        tracing::warn!(
            drift_kind = self.kind(),
            drift_detail = %detail,
            "portal drift detected"
        );
    }
}

/// What was true last time this process family started.
///
/// A fingerprint per subject — one per portal, typically. Comparison is exact
/// string equality: a fingerprint that tried to be clever about *which* changes
/// matter would encode today's opinion about danger into a file that outlives
/// it.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Baseline {
    #[serde(default)]
    fingerprints: BTreeMap<String, String>,
    /// Ignored on read; present so a human opening the file knows what it is.
    #[serde(default = "default_note")]
    note: String,
}

fn default_note() -> String {
    "Portal fingerprints accepted so far. A reported change stays reported until TN_DRIFT_ACCEPT=1 accepts it for one run; delete this file to re-baseline everything.".to_owned()
}

/// Reading or writing a baseline failed.
#[derive(Debug, thiserror::Error)]
pub enum BaselineError {
    /// The file could not be read or written.
    #[error("baseline file {path}: {source}")]
    Io {
        /// The file involved.
        path: PathBuf,
        /// The underlying failure.
        #[source]
        source: std::io::Error,
    },
    /// Another process held the baseline's lock for the whole wait.
    #[error("baseline file {path} is locked by another process")]
    Locked {
        /// The baseline file whose lock could not be taken.
        path: PathBuf,
    },
    /// The file exists but is not a baseline.
    #[error("baseline file {path} is not valid JSON: {source}")]
    Malformed {
        /// The file involved.
        path: PathBuf,
        /// The parse failure.
        #[source]
        source: serde_json::Error,
    },
}

/// How long [`Baseline::update`] waits for another process's lock.
pub const LOCK_WAIT: Duration = Duration::from_secs(2);

/// A staging name for `path` that no other writer, in this process or another, shares.
fn staging_path(path: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!(
        "{name}.{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

/// Remove staging files a writer that was killed mid-write left next to `path`. Called under
/// the lock, when no writer of ours can be mid-write.
fn remove_stray_staging_files(path: &Path) {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return;
    };
    let prefix = format!("{}.", name.to_string_lossy());
    let Ok(entries) = std::fs::read_dir(if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    }) else {
        return;
    };
    for entry in entries.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        if file.starts_with(&prefix) && file.ends_with(".tmp") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

impl Baseline {
    /// Where the baseline lives, or `None` if there is nowhere sensible.
    ///
    /// `TN_DRIFT_BASELINE` wins. Otherwise the platform's state directory,
    /// which is where a tool is supposed to keep data it would like to survive
    /// a restart but that nobody would miss.
    ///
    /// Returning `None` — and detecting no cross-restart drift — is the right
    /// answer when no such directory exists. These are stdio servers spawned by
    /// a desktop client; guessing at a writable path and scattering files
    /// through someone's home directory would be worse than the missing signal.
    #[must_use]
    pub fn default_path() -> Option<PathBuf> {
        Self::resolve_path(|key| std::env::var(key).ok())
    }

    /// [`Self::default_path`] with the environment injected.
    ///
    /// Separated so the precedence can be tested: reading it back from the real
    /// environment would mean `set_var`, which is `unsafe` under edition 2024
    /// and forbidden workspace-wide.
    #[must_use]
    pub fn resolve_path(get: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
        const FILE: &str = "drift-baseline.json";
        const APP: &str = "tunisia-open-data-mcp";

        if let Some(explicit) = get("TN_DRIFT_BASELINE").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(explicit));
        }
        if let Some(state) = get("XDG_STATE_HOME").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(state).join(APP).join(FILE));
        }
        // Windows has no XDG_STATE_HOME and usually no HOME.
        if let Some(local) = get("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(local).join(APP).join(FILE));
        }
        if let Some(home) = get("HOME").filter(|v| !v.is_empty()) {
            return Some(
                PathBuf::from(home)
                    .join(".local")
                    .join("state")
                    .join(APP)
                    .join(FILE),
            );
        }
        None
    }

    /// An empty baseline. Every first observation is recorded, none reported.
    #[must_use]
    pub fn new() -> Self {
        Self {
            fingerprints: BTreeMap::new(),
            note: default_note(),
        }
    }

    /// Load from `path`, treating a missing file as an empty baseline.
    ///
    /// # Errors
    ///
    /// [`BaselineError::Io`] if the file exists but cannot be read;
    /// [`BaselineError::Malformed`] if it is not valid JSON. Neither is
    /// swallowed: a baseline that silently resets on a typo would report no
    /// drift forever, which looks exactly like a healthy portal.
    pub fn load(path: &Path) -> Result<Self, BaselineError> {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map_err(|source| BaselineError::Malformed {
                path: path.to_path_buf(),
                source,
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::new()),
            Err(source) => Err(BaselineError::Io {
                path: path.to_path_buf(),
                source,
            }),
        }
    }

    /// Write to `path`, creating parent directories.
    ///
    /// Written to a temporary file and renamed, so an interrupted write leaves
    /// the previous baseline intact rather than a truncated file that fails to
    /// parse on the next start.
    ///
    /// # Errors
    ///
    /// [`BaselineError::Io`] if the directory cannot be created, or the file
    /// cannot be written or renamed.
    pub fn save(&self, path: &Path) -> Result<(), BaselineError> {
        let io = |source: std::io::Error| BaselineError::Io {
            path: path.to_path_buf(),
            source,
        };

        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(io)?;
        }

        let json = serde_json::to_string_pretty(self)
            .map_err(|e| io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;

        // A name no other writer shares, in the directory of the target so the rename stays
        // on one filesystem; flushed before the rename so a crash leaves the old file or the
        // whole new one; removed on any failure (the pattern of `tn-cache`'s disk store).
        let temporary = staging_path(path);
        let written = std::fs::File::create(&temporary)
            .and_then(|mut file| {
                use std::io::Write as _;
                file.write_all(json.as_bytes())?;
                file.sync_all()
            })
            .and_then(|()| std::fs::rename(&temporary, path));
        if let Err(source) = written {
            let _ = std::fs::remove_file(&temporary);
            return Err(io(source));
        }
        Ok(())
    }

    /// Load the baseline at `path`, let `change` observe and edit it, and save it, all while
    /// holding an advisory lock on `<path>.lock`, so processes started together (the CKAN
    /// binaries share one default path) take turns and none loses another's keys.
    ///
    /// Staging files an interrupted writer left behind are removed first. The lock waits
    /// up to [`LOCK_WAIT`]; past that the update is not made and [`BaselineError::Locked`]
    /// says so, because a baseline write must never stall a server's startup. `change`
    /// returns what the caller wants to hand back (a drift signal); the file is saved
    /// whatever it returns.
    ///
    /// # Errors
    ///
    /// [`BaselineError::Locked`], and everything [`Self::load`] and [`Self::save`] return.
    pub fn update<R>(path: &Path, change: impl FnOnce(&mut Self) -> R) -> Result<R, BaselineError> {
        let io = |source: std::io::Error| BaselineError::Io {
            path: path.to_path_buf(),
            source,
        };
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(io)?;
        }
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.with_extension("json.lock"))
            .map_err(io)?;
        let deadline = std::time::Instant::now() + LOCK_WAIT;
        // Released when `lock` is dropped, or by the kernel if this process dies.
        while lock.try_lock().is_err() {
            if std::time::Instant::now() >= deadline {
                return Err(BaselineError::Locked {
                    path: path.to_path_buf(),
                });
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        remove_stray_staging_files(path);
        let mut baseline = Self::load(path)?;
        let result = change(&mut baseline);
        baseline.save(path)?;
        Ok(result)
    }

    /// Compare `fingerprint` against what was accepted for `subject`.
    ///
    /// Returns the accepted fingerprint when it differs, and `None` both when nothing
    /// changed and when there was nothing to compare: a first observation is recorded and
    /// is not drift. **A difference is not recorded**: the accepted fingerprint stays until
    /// [`Self::accept`] replaces it, so a change that was reported once is reported again by
    /// the next run, and a log line nobody read cannot turn it into the new normal (#240).
    pub fn observe(&mut self, subject: &str, fingerprint: &str) -> Option<String> {
        match self.fingerprints.get(subject) {
            None => {
                self.fingerprints
                    .insert(subject.to_owned(), fingerprint.to_owned());
                None
            }
            Some(accepted) if accepted != fingerprint => Some(accepted.clone()),
            Some(_) => None,
        }
    }

    /// Accept `fingerprint` as the new normal for `subject`: what an operator's explicit
    /// "this change is expected" does (`TN_DRIFT_ACCEPT`).
    pub fn accept(&mut self, subject: &str, fingerprint: &str) {
        self.fingerprints
            .insert(subject.to_owned(), fingerprint.to_owned());
    }

    /// Accept a portal's current extension list as its baseline, clearing a reported drift.
    pub fn accept_capabilities(&mut self, portal: &str, extensions: &[String]) {
        self.accept(
            &capability_subject(portal),
            &capability_fingerprint(extensions),
        );
    }

    /// Compare a portal's CKAN extension list against the last startup.
    ///
    /// The convenience wrapper the registry actually calls: it turns two
    /// sorted lists into the added/removed split an operator needs, rather than
    /// an opaque "the fingerprint changed".
    pub fn observe_capabilities(
        &mut self,
        portal: &str,
        extensions: &[String],
    ) -> Option<DriftSignal> {
        let mut sorted: Vec<&str> = extensions.iter().map(String::as_str).collect();
        sorted.sort_unstable();
        sorted.dedup();
        let previous = self.observe(
            &capability_subject(portal),
            &capability_fingerprint(extensions),
        )?;

        let before: Vec<&str> = previous.split(',').filter(|s| !s.is_empty()).collect();
        let added = sorted
            .iter()
            .filter(|e| !before.contains(e))
            .map(|e| (*e).to_owned())
            .collect();
        let removed = before
            .iter()
            .filter(|e| !sorted.contains(e))
            .map(|e| (*e).to_owned())
            .collect();

        Some(DriftSignal::CkanCapabilitiesChanged {
            portal: portal.to_owned(),
            added,
            removed,
        })
    }

    /// How many subjects are being tracked.
    #[must_use]
    pub fn len(&self) -> usize {
        self.fingerprints.len()
    }

    /// Whether nothing has been observed yet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fingerprints.is_empty()
    }
}

fn capability_subject(portal: &str) -> String {
    format!("ckan_extensions:{portal}")
}

fn capability_fingerprint(extensions: &[String]) -> String {
    let mut sorted: Vec<&str> = extensions.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    sorted.dedup();
    sorted.join(",")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_first_observation_is_never_drift() {
        // The rule that decides whether an operator trusts this signal. A
        // fresh install alarming on every portal teaches them to mute it.
        let mut baseline = Baseline::new();
        let signal = baseline.observe_capabilities("datagovtn", &strings(&["scheming", "spatial"]));
        assert_eq!(signal, None);
        assert_eq!(baseline.len(), 1);
    }

    #[test]
    fn an_unchanged_portal_is_silent() {
        let mut baseline = Baseline::new();
        baseline.observe_capabilities("datagovtn", &strings(&["scheming", "spatial"]));
        let signal = baseline.observe_capabilities("datagovtn", &strings(&["scheming", "spatial"]));
        assert_eq!(signal, None);
    }

    #[test]
    fn extension_order_is_not_drift() {
        // CKAN reports extensions in whatever order it pleases. Reporting that
        // as drift would be a false positive on every other startup.
        let mut baseline = Baseline::new();
        baseline.observe_capabilities("datagovtn", &strings(&["spatial", "scheming"]));
        let signal = baseline.observe_capabilities("datagovtn", &strings(&["scheming", "spatial"]));
        assert_eq!(signal, None);
    }

    #[test]
    fn a_lost_extension_is_reported_as_removed() {
        // The dangerous direction: `scheming` gone means non-vanilla fields
        // stop arriving, and every response still looks well-formed.
        let mut baseline = Baseline::new();
        baseline.observe_capabilities("datagovtn", &strings(&["scheming", "spatial", "harvest"]));
        let signal = baseline
            .observe_capabilities("datagovtn", &strings(&["spatial", "harvest"]))
            .expect("a removed extension is drift");

        let DriftSignal::CkanCapabilitiesChanged {
            portal,
            added,
            removed,
        } = signal
        else {
            panic!("wrong variant");
        };
        assert_eq!(portal, "datagovtn");
        assert!(added.is_empty());
        assert_eq!(removed, ["scheming"]);
    }

    #[test]
    fn a_gained_extension_is_reported_too() {
        let mut baseline = Baseline::new();
        baseline.observe_capabilities("agridata", &strings(&["spatial"]));
        let signal = baseline
            .observe_capabilities("agridata", &strings(&["spatial", "dcat"]))
            .unwrap();
        let DriftSignal::CkanCapabilitiesChanged { added, removed, .. } = signal else {
            panic!("wrong variant");
        };
        assert_eq!(added, ["dcat"]);
        assert!(removed.is_empty());
    }

    #[test]
    fn portals_are_tracked_independently() {
        let mut baseline = Baseline::new();
        baseline.observe_capabilities("a", &strings(&["scheming"]));
        baseline.observe_capabilities("b", &strings(&["spatial"]));
        // `b` changing must not implicate `a`.
        assert!(baseline.observe_capabilities("b", &strings(&[])).is_some());
        assert!(
            baseline
                .observe_capabilities("a", &strings(&["scheming"]))
                .is_none()
        );
    }

    #[test]
    fn a_baseline_survives_a_round_trip_through_disk() {
        // The whole point is startup-to-startup comparison, so persistence is
        // the feature, not an implementation detail.
        let directory =
            std::env::temp_dir().join(format!("tn-drift-{}-{}", std::process::id(), "roundtrip"));
        let path = directory.join("baseline.json");
        let _ = std::fs::remove_dir_all(&directory);

        let mut first = Baseline::new();
        first.observe_capabilities("datagovtn", &strings(&["scheming", "spatial"]));
        first.save(&path).expect("saves");

        let mut second = Baseline::load(&path).expect("loads");
        assert_eq!(second.len(), 1);
        let signal = second.observe_capabilities("datagovtn", &strings(&["spatial"]));
        assert!(signal.is_some(), "drift across a restart must be visible");

        std::fs::remove_dir_all(&directory).ok();
    }

    fn scratch(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("tn-drift-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("directory");
        directory
    }

    fn staging_files(directory: &Path) -> Vec<String> {
        std::fs::read_dir(directory)
            .expect("readable")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".tmp"))
            .collect()
    }

    /// Two or more writers on one baseline path (#240): every process of the family
    /// shares the default path, each loads the whole file and saves it back. Without the
    /// lock the last save wins and the others' keys are gone, or two writers collide on one
    /// staging name.
    #[test]
    fn concurrent_writers_keep_each_others_entries_and_leave_no_staging_file() {
        let directory = scratch("writers");
        let path = directory.join("baseline.json");
        let writers: Vec<_> = (0..8)
            .map(|n| {
                let path = path.clone();
                std::thread::spawn(move || {
                    for round in 0..5 {
                        Baseline::update(&path, |baseline| {
                            baseline.observe_capabilities(
                                &format!("portal{n}"),
                                &strings(&["scheming", &format!("round{round}")][..1]),
                            )
                        })
                        .expect("updated");
                    }
                })
            })
            .collect();
        for writer in writers {
            writer.join().expect("joined");
        }
        let text = std::fs::read_to_string(&path).expect("written");
        let value: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        let kept = value
            .get("fingerprints")
            .and_then(serde_json::Value::as_object)
            .expect("an object");
        assert_eq!(kept.len(), 8, "every writer's key survived: {text}");
        assert_eq!(staging_files(&directory), Vec::<String>::new());
        std::fs::remove_dir_all(&directory).ok();
    }

    #[test]
    fn a_failed_write_removes_its_staging_file() {
        let directory = scratch("failed");
        // A directory where the file belongs: the staging file is written, the rename fails.
        let path = directory.join("baseline.json");
        std::fs::create_dir(&path).expect("a directory in the way");
        let error = Baseline::new()
            .save(&path)
            .expect_err("cannot replace a directory");
        assert!(matches!(error, BaselineError::Io { .. }), "{error}");
        assert_eq!(staging_files(&directory), Vec::<String>::new());
        std::fs::remove_dir_all(&directory).ok();
    }

    #[test]
    fn staging_files_a_killed_writer_left_are_cleared_by_the_next_update() {
        let directory = scratch("stray");
        let path = directory.join("baseline.json");
        std::fs::write(directory.join("baseline.json.99999-0.tmp"), "{ half").expect("stray");
        Baseline::update(&path, |_| ()).expect("updated");
        assert_eq!(staging_files(&directory), Vec::<String>::new());
        std::fs::remove_dir_all(&directory).ok();
    }

    #[test]
    fn a_lock_another_process_holds_degrades_to_an_error_not_a_hang() {
        let directory = scratch("locked");
        let path = directory.join("baseline.json");
        let held = std::fs::File::create(path.with_extension("json.lock")).expect("lock file");
        held.lock().expect("locked");
        let started = std::time::Instant::now();
        let error = Baseline::update(&path, |_| ()).expect_err("cannot lock");
        assert!(matches!(error, BaselineError::Locked { .. }), "{error}");
        assert!(started.elapsed() < LOCK_WAIT * 3);
        drop(held);
        Baseline::update(&path, |_| ()).expect("free again");
        std::fs::remove_dir_all(&directory).ok();
    }

    /// A change that was reported is reported again by the next run, until it is accepted
    /// (#240). Before, `observe` recorded the new value in the call that reported the
    /// difference, so one log line nobody read made it the new normal.
    #[test]
    fn a_reported_change_is_reported_again_until_it_is_accepted() {
        let directory = scratch("sticky");
        let path = directory.join("baseline.json");
        let lost = strings(&["spatial"]);
        let seen = |extensions: &[String]| {
            Baseline::update(&path, |baseline| {
                baseline.observe_capabilities("datagovtn", extensions)
            })
            .expect("updated")
        };
        assert_eq!(
            seen(&strings(&["scheming", "spatial"])),
            None,
            "first sight"
        );
        assert!(seen(&lost).is_some(), "the change is reported");
        assert!(seen(&lost).is_some(), "and again at the next start");
        // The operator accepts it.
        Baseline::update(&path, |baseline| {
            baseline.accept_capabilities("datagovtn", &lost)
        })
        .expect("updated");
        assert_eq!(seen(&lost), None, "accepted, so silent");
        std::fs::remove_dir_all(&directory).ok();
    }

    #[test]
    fn a_missing_baseline_file_is_an_empty_baseline_not_an_error() {
        let path = std::env::temp_dir().join("tn-drift-does-not-exist-9f3a/baseline.json");
        let baseline = Baseline::load(&path).expect("absent is fine");
        assert!(baseline.is_empty());
    }

    #[test]
    fn a_corrupt_baseline_is_an_error_rather_than_a_silent_reset() {
        // A silent reset would report no drift forever, which is
        // indistinguishable from a portal that never changes.
        let directory =
            std::env::temp_dir().join(format!("tn-drift-{}-corrupt", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("baseline.json");
        std::fs::write(&path, "{not json").unwrap();

        let err = Baseline::load(&path).unwrap_err();
        assert!(matches!(err, BaselineError::Malformed { .. }), "{err}");

        std::fs::remove_dir_all(&directory).ok();
    }

    #[test]
    fn every_signal_has_a_stable_kind_and_serialises_with_it() {
        // Alert rules key on `kind`. If a variant were added without one, it
        // would be invisible to every existing rule.
        let signals = [
            DriftSignal::CkanCapabilitiesChanged {
                portal: "p".to_owned(),
                added: vec![],
                removed: vec!["scheming".to_owned()],
            },
            DriftSignal::MappedResourceMissing {
                portal: "p".to_owned(),
                referenced_by: "t".to_owned(),
                resource_id: "r".to_owned(),
            },
            DriftSignal::DatastoreDeactivated {
                portal: "p".to_owned(),
                resource_id: "r".to_owned(),
            },
            DriftSignal::SelectorMatchedNothing {
                page: "u".to_owned(),
                selector: "s".to_owned(),
                expected: 7,
                found: 0,
            },
            DriftSignal::PinnedCertificateExpiring { days_remaining: 3 },
        ];

        let mut kinds = std::collections::BTreeSet::new();
        for signal in &signals {
            assert!(
                kinds.insert(signal.kind()),
                "duplicate kind {}",
                signal.kind()
            );
            let json = serde_json::to_value(signal).expect("serialises");
            assert_eq!(
                json.pointer("/kind").and_then(|k| k.as_str()),
                Some(signal.kind())
            );
        }
        assert_eq!(kinds.len(), signals.len());
    }

    #[test]
    fn an_explicit_baseline_path_wins() {
        let path = Baseline::resolve_path(|key| match key {
            "TN_DRIFT_BASELINE" => Some("/srv/state/mine.json".to_owned()),
            "XDG_STATE_HOME" => Some("/home/u/.local/state".to_owned()),
            _ => None,
        });
        assert_eq!(path, Some(PathBuf::from("/srv/state/mine.json")));
    }

    #[test]
    fn the_platform_state_directory_is_used_when_there_is_one() {
        let xdg =
            Baseline::resolve_path(|key| (key == "XDG_STATE_HOME").then(|| "/state".to_owned()))
                .expect("xdg");
        assert!(
            xdg.ends_with("tunisia-open-data-mcp/drift-baseline.json"),
            "{xdg:?}"
        );

        // Windows has no XDG_STATE_HOME and usually no HOME.
        let windows = Baseline::resolve_path(|key| {
            (key == "LOCALAPPDATA").then(|| "C:\\Users\\u\\AppData\\Local".to_owned())
        });
        assert!(windows.is_some());

        let home = Baseline::resolve_path(|key| (key == "HOME").then(|| "/home/u".to_owned()))
            .expect("home");
        assert!(home.starts_with("/home/u/.local/state"), "{home:?}");
    }

    #[test]
    fn nowhere_sensible_means_no_baseline_rather_than_a_guess() {
        // Scattering files through someone's home directory would be worse
        // than the missing signal.
        assert_eq!(Baseline::resolve_path(|_| None), None);
        // An empty variable is not a path.
        assert_eq!(Baseline::resolve_path(|_| Some(String::new())), None);
    }

    #[test]
    fn emitting_a_signal_counts_it() {
        let metrics = Metrics::new();
        DriftSignal::DatastoreDeactivated {
            portal: "p".to_owned(),
            resource_id: "r".to_owned(),
        }
        .emit(&metrics);
        assert_eq!(metrics.snapshot().drift_signals, 1);
    }
}
