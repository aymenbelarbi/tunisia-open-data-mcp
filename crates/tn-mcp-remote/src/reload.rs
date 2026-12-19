//! Re-reading the token file while the edge runs (#219, ADR-0007).
//!
//! # The mechanism
//!
//! A background task looks at the file named by `TN_MCP_TOKEN_FILE` every five seconds
//! (`TN_MCP_TOKEN_FILE` only: tokens from `TN_MCP_TOKEN` need a restart). When its
//! modification time or its size differs from the last look, the file is read again,
//! checked by the same rules as at start, and swapped in whole. A token removed from the
//! file is refused from the first request after the swap, so within one interval of the
//! edit and well inside the 30 seconds the decision allows.
//!
//! # A bad file changes nothing
//!
//! A file that cannot be read, holds no token, or holds a weak or repeated one keeps the
//! last good set in force, and one warning gives the reason (never a token). Fail-safe in
//! the sense the edge always is: an editor that saved half a file does not lock every client
//! out, and an empty file does not open anything. The file is looked at again on its next
//! change.

use std::path::Path;
use std::time::{Duration, SystemTime};

use tokio_util::sync::CancellationToken;

use crate::auth::Authenticator;
use crate::tokens;

/// What a look at the file saw: when it was last written, and how long it is.
type Stamp = (Option<SystemTime>, u64, u64);

/// What one look came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The file is as it was.
    Unchanged,
    /// The file changed and the new set is in force, with this many tokens.
    Reloaded {
        /// How many tokens are now accepted.
        tokens: usize,
    },
    /// The file changed but names the same tokens.
    SameTokens,
    /// The file could not be used; the previous set stays in force.
    Kept {
        /// Why, without any token.
        reason: String,
    },
}

/// Who owns the file and who may touch it, so that a `chmod` or `chown` (which leaves the
/// modification time alone) makes the file worth another look (#320). `0` without Unix modes.
fn access_of(meta: &std::fs::Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        (u64::from(meta.uid()) << 32) | u64::from(meta.permissions().mode())
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        0
    }
}

/// Watches one file and swaps its tokens into an [`Authenticator`].
#[derive(Debug)]
pub struct TokenFileWatcher {
    authenticator: Authenticator,
    path: std::path::PathBuf,
    stamp: Option<Stamp>,
}

impl TokenFileWatcher {
    /// A watcher that has not looked yet, so its first look reads the file once more and
    /// closes any gap between the start-up read and this call.
    #[must_use]
    pub fn new(authenticator: Authenticator, path: impl AsRef<Path>) -> Self {
        Self {
            authenticator,
            path: path.as_ref().to_path_buf(),
            stamp: None,
        }
    }

    /// Look at the file once, and reload it if it changed.
    pub async fn poll(&mut self) -> Outcome {
        let (meta, stamp) = match tokio::fs::metadata(&self.path).await {
            Ok(meta) => {
                let stamp = (meta.modified().ok(), meta.len(), access_of(&meta));
                (meta, stamp)
            }
            Err(e) => {
                // Do not forget the old stamp: a file that comes back unchanged is not news.
                return self.refuse(format!("cannot look at the token file: {}", e.kind()), None);
            }
        };
        if self.stamp == Some(stamp) {
            return Outcome::Unchanged;
        }
        // The same ownership, permission and size checks as at start (#320, ADR-0007).
        match tokens::check_file(&meta) {
            Ok(tokens::FileCheck::Fine) => {}
            Ok(tokens::FileCheck::Warn(warning)) => tracing::warn!("{warning}"),
            Err(reason) => return self.refuse(reason, Some(stamp)),
        }
        let text = match tokio::fs::read_to_string(&self.path).await {
            Ok(text) => text,
            Err(e) => {
                return self.refuse(
                    format!("cannot read the token file: {}", e.kind()),
                    Some(stamp),
                );
            }
        };
        match tokens::parse(&text) {
            Ok(entries) => {
                self.stamp = Some(stamp);
                if self.authenticator.replace(&entries) {
                    Outcome::Reloaded {
                        tokens: entries.len(),
                    }
                } else {
                    Outcome::SameTokens
                }
            }
            Err(e) => self.refuse(e.to_string(), Some(stamp)),
        }
    }

    /// Keep the previous set. With a stamp, the same bad file is not reported again until
    /// it changes; without one (the file is missing), the report repeats each time it is
    /// still missing only if something changed since the last look.
    fn refuse(&mut self, reason: String, stamp: Option<Stamp>) -> Outcome {
        match stamp {
            Some(stamp) => {
                if self.stamp == Some(stamp) {
                    return Outcome::Unchanged;
                }
                self.stamp = Some(stamp);
            }
            None => {
                if self.stamp == Some((None, u64::MAX, 0)) {
                    return Outcome::Unchanged;
                }
                self.stamp = Some((None, u64::MAX, 0));
            }
        }
        Outcome::Kept { reason }
    }
}

/// Poll `path` every `interval` until `cancel` is cancelled, logging each change.
pub async fn watch(
    authenticator: Authenticator,
    path: String,
    interval: Duration,
    cancel: CancellationToken,
) {
    let mut watcher = TokenFileWatcher::new(authenticator.clone(), &path);
    loop {
        match watcher.poll().await {
            Outcome::Unchanged | Outcome::SameTokens => {}
            Outcome::Reloaded { tokens } => {
                let labels: Vec<String> = authenticator
                    .labels()
                    .iter()
                    .map(|l| l.to_string())
                    .collect();
                tracing::info!(
                    tokens,
                    labels = %labels.join(","),
                    "token file reloaded; the new set is in force"
                );
            }
            Outcome::Kept { reason } => {
                tracing::warn!(
                    reason = %reason,
                    "token file not reloaded; the previous tokens stay in force"
                );
            }
        }
        tokio::select! {
            () = cancel.cancelled() => return,
            () = tokio::time::sleep(interval) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    const A: &str = "0123456789abcdef0123456789abcdef";
    const B: &str = "fedcba9876543210fedcba9876543210";

    fn bearer(token: &str) -> String {
        format!("Bearer {token}")
    }

    #[tokio::test]
    async fn a_removed_token_is_refused_after_the_next_look() {
        let dir = tempdir();
        let path = dir.join("tokens");
        std::fs::write(&path, format!("a={A}\nb={B}\n")).unwrap();
        let auth = Authenticator::with_labels(
            &tokens::parse(&std::fs::read_to_string(&path).unwrap()).unwrap(),
        );
        let mut watcher = TokenFileWatcher::new(auth.clone(), &path);

        assert_eq!(watcher.poll().await, Outcome::SameTokens);
        assert_eq!(watcher.poll().await, Outcome::Unchanged);

        std::fs::write(&path, format!("b={B}\n")).unwrap();
        assert_eq!(watcher.poll().await, Outcome::Reloaded { tokens: 1 });
        assert!(auth.check(Some(&bearer(A))).is_err());
        assert_eq!(&*auth.check(Some(&bearer(B))).unwrap(), "b");
    }

    #[tokio::test]
    async fn a_bad_file_keeps_the_last_good_set_and_is_reported_once() {
        let dir = tempdir();
        let path = dir.join("tokens");
        std::fs::write(&path, format!("{A}\n")).unwrap();
        let auth = Authenticator::with_labels(&tokens::parse(A).unwrap());
        let mut watcher = TokenFileWatcher::new(auth.clone(), &path);
        let _ = watcher.poll().await;

        for bad in ["", "short\n", "# only a comment\n"] {
            std::fs::write(&path, bad).unwrap();
            // Different content has a different size or time; make sure of the size.
            let first = watcher.poll().await;
            assert!(matches!(first, Outcome::Kept { .. }), "{bad:?}: {first:?}");
            assert_eq!(watcher.poll().await, Outcome::Unchanged);
            assert!(auth.check(Some(&bearer(A))).is_ok(), "{bad:?}");
        }
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(watcher.poll().await, Outcome::Kept { .. }));
        assert_eq!(watcher.poll().await, Outcome::Unchanged);
        assert!(auth.check(Some(&bearer(A))).is_ok());
    }

    /// A reload applies the start-up checks: a file others can write, or an oversized one, is
    /// not read and the last good set stays (#320).
    #[cfg(unix)]
    #[tokio::test]
    async fn a_file_that_fails_the_start_up_checks_is_not_reloaded() {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = tempdir();
        let path = dir.join("tokens");
        std::fs::write(&path, format!("{A}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let auth = Authenticator::with_labels(&tokens::parse(A).unwrap());
        let mut watcher = TokenFileWatcher::new(auth.clone(), &path);
        let _ = watcher.poll().await;

        // Writable by others, holding a valid new set.
        std::fs::write(&path, format!("{B}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o666)).unwrap();
        let outcome = watcher.poll().await;
        assert!(
            matches!(&outcome, Outcome::Kept { reason } if reason.contains("can change the tokens")),
            "{outcome:?}"
        );
        assert!(auth.check(Some(&bearer(A))).is_ok());
        assert!(auth.check(Some(&bearer(B))).is_err());

        // Oversized.
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let big = format!("{B}\n{}", "#".repeat(70_000));
        std::fs::write(&path, big).unwrap();
        let outcome = watcher.poll().await;
        assert!(
            matches!(&outcome, Outcome::Kept { reason } if reason.contains("byte limit")),
            "{outcome:?}"
        );
        assert!(auth.check(Some(&bearer(A))).is_ok());

        // Back inside the rules, the new set is taken.
        std::fs::write(&path, format!("{B}\n")).unwrap();
        assert_eq!(watcher.poll().await, Outcome::Reloaded { tokens: 1 });
        assert!(auth.check(Some(&bearer(B))).is_ok());
    }

    /// Fixing the mode with `chmod` leaves the modification time alone, so the fix alone must
    /// be enough to take the file (#320).
    #[cfg(unix)]
    #[tokio::test]
    async fn fixing_only_the_mode_of_a_refused_file_reloads_it() {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = tempdir();
        let path = dir.join("tokens");
        std::fs::write(&path, format!("{A}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let auth = Authenticator::with_labels(&tokens::parse(A).unwrap());
        let mut watcher = TokenFileWatcher::new(auth.clone(), &path);
        let _ = watcher.poll().await;

        std::fs::write(&path, format!("{B}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o666)).unwrap();
        assert!(matches!(watcher.poll().await, Outcome::Kept { .. }));
        assert_eq!(watcher.poll().await, Outcome::Unchanged);

        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(watcher.poll().await, Outcome::Reloaded { tokens: 1 });
        assert!(auth.check(Some(&bearer(B))).is_ok());
    }

    fn tempdir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tn-reload-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
