//! The token list: how a file or a variable is read into labelled tokens.
//!
//! # Format
//!
//! One token per line, or several separated by commas. A line may be written
//! `label=token`; a line without a label is called `token-N`, where `N` is its position
//! in the list, counting from one. A blank line, a line starting with `#` and a leading
//! byte-order mark are skipped. The label is what a log line names instead of the token
//! (#219): it is the only thing about a token that is ever written down.
//!
//! A label is 1 to 32 characters of letters, digits, `-`, `_` and `.`. Text before the
//! first `=` that is not a label (a longer string, or one holding other characters), or
//! that leaves less than a whole token after it, is taken as part of the token, so a base64 token ending in `=` still reads as a token.
//!
//! Both start-up and a reload read through [`parse`], so the same strength rules apply
//! to both.

use crate::config::{
    ConfigError, MINIMUM_DISTINCT_TOKEN_CHARACTERS, MINIMUM_TOKEN_LENGTH, PLACEHOLDER_TOKEN_MARKERS,
};

/// The longest label.
const MAXIMUM_LABEL_LENGTH: usize = 32;

/// One accepted token and the name its holder is logged under.
#[derive(Clone, PartialEq, Eq)]
pub struct TokenEntry {
    /// The name used in logs and counters; never the token.
    pub label: String,
    /// The secret.
    pub token: String,
}

impl std::fmt::Debug for TokenEntry {
    /// Never prints the token.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenEntry")
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

fn is_label(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAXIMUM_LABEL_LENGTH
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Read a list of tokens, with the rules above, and refuse a list that is empty, holds
/// a weak token, or repeats a label.
///
/// # Errors
///
/// [`ConfigError`] for each of those; no message carries a token.
pub fn parse(text: &str) -> Result<Vec<TokenEntry>, ConfigError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut entries: Vec<TokenEntry> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        for item in line.split(',').map(str::trim).filter(|i| !i.is_empty()) {
            let position = entries.len() + 1;
            let (label, token) = match item.split_once('=') {
                Some((label, token))
                    if is_label(label) && token.trim().len() >= MINIMUM_TOKEN_LENGTH =>
                {
                    (label.to_owned(), token.trim().to_owned())
                }
                _ => (format!("token-{position}"), item.to_owned()),
            };
            entries.push(TokenEntry { label, token });
        }
    }

    if entries.is_empty() {
        return Err(ConfigError::NoToken);
    }
    // Before the strength checks: a placeholder is long and varied enough to pass them,
    // and the message should say what it is, not that it is short.
    for entry in &entries {
        let lower = entry.token.to_ascii_lowercase();
        if let Some(marker) = PLACEHOLDER_TOKEN_MARKERS
            .iter()
            .find(|marker| lower.contains(**marker))
        {
            return Err(ConfigError::PlaceholderToken { marker });
        }
    }
    if let Some(weak) = entries
        .iter()
        .find(|e| e.token.len() < MINIMUM_TOKEN_LENGTH)
    {
        return Err(ConfigError::WeakToken {
            length: weak.token.len(),
            minimum: MINIMUM_TOKEN_LENGTH,
        });
    }
    for entry in &entries {
        let distinct = entry
            .token
            .chars()
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        if distinct < MINIMUM_DISTINCT_TOKEN_CHARACTERS {
            return Err(ConfigError::RepetitiveToken {
                distinct,
                minimum: MINIMUM_DISTINCT_TOKEN_CHARACTERS,
            });
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for entry in &entries {
        if !seen.insert(entry.label.as_str()) {
            return Err(ConfigError::DuplicateTokenLabel {
                label: entry.label.clone(),
            });
        }
    }
    Ok(entries)
}

/// The largest token file read, in bytes. A token is about 70 bytes, so this holds hundreds;
/// a larger file is a mistake or a planted one (#320).
pub const MAXIMUM_FILE_BYTES: u64 = 64 * 1024;

/// What a look at the token file's metadata found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileCheck {
    /// Nothing to say.
    Fine,
    /// Usable, but worth a warning: readable by other users. Docker and Kubernetes secrets
    /// are often mounted `0444` and owned by root, so this is a warning, not a refusal.
    Warn(String),
}

/// Judge a token file by its metadata, at start-up and at every reload (#320, ADR-0007).
///
/// Refused: not a regular file, larger than [`MAXIMUM_FILE_BYTES`], writable by its group or
/// by everyone (whoever can add a line can mint a token), and, where the platform says who
/// the process is, owned by neither that user nor root. Warned: readable by group or others.
/// Without Unix permissions only the file type and size are checked.
///
/// # Errors
///
/// The reason, without any token, when the file must not be used.
pub fn check_file(meta: &std::fs::Metadata) -> Result<FileCheck, String> {
    if !meta.is_file() {
        return Err("the token file is not a regular file".to_owned());
    }
    if meta.len() > MAXIMUM_FILE_BYTES {
        return Err(format!(
            "the token file is {} bytes, over the {MAXIMUM_FILE_BYTES} byte limit",
            meta.len()
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        let mode = meta.permissions().mode() & 0o777;
        if mode & 0o022 != 0 {
            return Err(format!(
                "the token file has mode {mode:03o}, so users other than its owner can change \
                 the tokens; run `chmod 600` on it"
            ));
        }
        if let Some(me) = process_uid()
            && meta.uid() != me
            && meta.uid() != 0
        {
            return Err(format!(
                "the token file belongs to user {}, who is neither the user running the \
                 server ({me}) nor root",
                meta.uid()
            ));
        }
        if mode & 0o044 != 0 {
            return Ok(FileCheck::Warn(format!(
                "the token file has mode {mode:03o}, readable by other users; run `chmod 600` on it"
            )));
        }
    }
    Ok(FileCheck::Fine)
}

/// Who this process is, where `/proc` says (Linux). The workspace forbids `unsafe`, so
/// `geteuid` is not called; elsewhere the owner check is skipped.
#[cfg(unix)]
fn process_uid() -> Option<u32> {
    use std::os::unix::fs::MetadataExt as _;
    std::fs::metadata("/proc/self").ok().map(|m| m.uid())
}

/// Read the token file for start-up: checked by [`check_file`], then read, at most
/// [`MAXIMUM_FILE_BYTES`] of it. A warning is logged, never a token.
///
/// # Errors
///
/// The reason the file may not be used, as text for [`ConfigError::TokenFile`].
pub fn read_checked(path: &str) -> Result<String, String> {
    use std::io::Read as _;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if let FileCheck::Warn(warning) = check_file(&meta)? {
        tracing::warn!(path, "{warning}");
    }
    let mut text = String::new();
    file.take(MAXIMUM_FILE_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    const A: &str = "0123456789abcdef0123456789abcdef";
    const B: &str = "fedcba9876543210fedcba9876543210";

    /// #248: the placeholder the example file used to carry is refused, with its own error,
    /// and a random 64-character hex token is still accepted. The message never holds the
    /// token.
    #[test]
    fn a_known_placeholder_is_refused_without_printing_it() {
        let placeholder = "replace-me-with-openssl-rand-hex-32";
        for text in [
            placeholder.to_owned(),
            format!("laptop={placeholder}"),
            format!("{A}\n{}", placeholder.to_uppercase()),
            "please_CHANGEME_0123456789abcdefghijkl".to_owned(),
        ] {
            let err = parse(&text).unwrap_err();
            assert!(
                matches!(err, ConfigError::PlaceholderToken { .. }),
                "{text}: {err}"
            );
            let shown = err.to_string();
            assert!(
                !shown.contains(placeholder)
                    && !shown.to_lowercase().contains(&text.to_lowercase()),
                "{shown}"
            );
        }
        let random = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
        assert!(parse(random).is_ok());
        assert!(parse(&format!("{random}\n{A}")).is_ok());
    }

    fn labels(entries: &[TokenEntry]) -> Vec<&str> {
        entries.iter().map(|e| e.label.as_str()).collect()
    }

    #[test]
    fn a_plain_list_is_still_valid_and_gets_positional_labels() {
        let entries = parse(&format!("{A}\n{B}\n")).unwrap();
        assert_eq!(labels(&entries), ["token-1", "token-2"]);
        let entries = parse(&format!("{A}, {B}")).unwrap();
        assert_eq!(labels(&entries), ["token-1", "token-2"]);
    }

    #[test]
    fn a_label_names_its_token() {
        let entries = parse(&format!("alice={A}\n{B}\nci.bot-2={A}x")).unwrap();
        assert_eq!(labels(&entries), ["alice", "token-2", "ci.bot-2"]);
        assert_eq!(entries.first().unwrap().token, A);
    }

    #[test]
    fn comments_blank_lines_and_a_byte_order_mark_are_skipped() {
        let entries = parse(&format!(
            "\u{feff}# who has which\n\n  {A}  \r\n# spare\nbob={B}\r\n"
        ))
        .unwrap();
        assert_eq!(labels(&entries), ["token-1", "bob"]);
    }

    #[test]
    fn a_token_that_holds_an_equals_sign_is_not_mistaken_for_a_label() {
        let padded = format!("{}==", "AbCdEfGhIjKlMnOpQrStUvWxYz012345");
        let entries = parse(&padded).unwrap();
        assert_eq!(entries.first().unwrap().label, "token-1");
        assert_eq!(entries.first().unwrap().token, padded);
    }

    #[test]
    fn an_empty_weak_repetitive_or_duplicated_list_is_refused() {
        assert!(matches!(parse("# nothing\n"), Err(ConfigError::NoToken)));
        assert!(matches!(
            parse(&format!("{A}\nshort")),
            Err(ConfigError::WeakToken { .. })
        ));
        assert!(matches!(
            parse(&"a".repeat(40)),
            Err(ConfigError::RepetitiveToken { .. })
        ));
        assert!(matches!(
            parse(&format!("x={A}\nx={B}")),
            Err(ConfigError::DuplicateTokenLabel { .. })
        ));
    }

    #[test]
    fn debug_never_prints_a_token() {
        let rendered = format!("{:?}", parse(A).unwrap());
        assert!(!rendered.contains(A), "{rendered}");
    }
    /// A token file is checked for type, size, who may write it and who owns it, at start-up
    /// and on reload alike (#320, ADR-0007).
    #[cfg(unix)]
    mod file_checks {
        use std::os::unix::fs::PermissionsExt as _;

        use super::super::{FileCheck, MAXIMUM_FILE_BYTES, check_file, read_checked};

        const TOKEN: &str = "0123456789abcdef0123456789abcdef";

        fn file(name: &str, mode: u32, body: &str) -> std::path::PathBuf {
            let dir = std::env::temp_dir().join(format!(
                "tn-tokens-{}-{name}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("tokens");
            std::fs::write(&path, body).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
            path
        }

        fn meta(path: &std::path::Path) -> std::fs::Metadata {
            std::fs::metadata(path).unwrap()
        }

        #[test]
        fn an_owner_only_file_is_fine() {
            let path = file("fine", 0o600, TOKEN);
            assert_eq!(check_file(&meta(&path)), Ok(FileCheck::Fine));
            assert_eq!(read_checked(path.to_str().unwrap()).unwrap(), TOKEN);
        }

        #[test]
        fn a_file_others_can_read_is_used_with_a_warning() {
            for mode in [0o640, 0o604, 0o644] {
                let path = file("readable", mode, TOKEN);
                assert!(
                    matches!(check_file(&meta(&path)), Ok(FileCheck::Warn(w)) if w.contains("readable by other users")),
                    "{mode:o}"
                );
                assert!(read_checked(path.to_str().unwrap()).is_ok(), "{mode:o}");
            }
        }

        #[test]
        fn a_file_others_can_write_is_refused_at_start() {
            for mode in [0o620, 0o602, 0o666] {
                let path = file("writable", mode, TOKEN);
                let reason = read_checked(path.to_str().unwrap()).unwrap_err();
                assert!(
                    reason.contains("can change the tokens"),
                    "{mode:o}: {reason}"
                );
                assert!(!reason.contains(TOKEN));
            }
        }

        #[test]
        fn an_oversized_file_is_refused_and_not_read() {
            let big = "x".repeat(usize::try_from(MAXIMUM_FILE_BYTES).unwrap() + 1);
            let path = file("big", 0o600, &big);
            let reason = read_checked(path.to_str().unwrap()).unwrap_err();
            assert!(reason.contains("byte limit"), "{reason}");
        }

        #[test]
        fn a_directory_is_not_a_token_file() {
            let dir = file("dir", 0o600, TOKEN).parent().unwrap().to_path_buf();
            assert!(
                check_file(&meta(&dir))
                    .unwrap_err()
                    .contains("not a regular file")
            );
        }

        #[test]
        fn a_file_of_another_ordinary_user_is_refused() {
            let path = file("foreign", 0o600, TOKEN);
            if std::os::unix::fs::chown(&path, Some(54_321), None).is_err() {
                eprintln!("skipped: cannot chown here");
                return;
            }
            let reason = check_file(&meta(&path)).unwrap_err();
            assert!(reason.contains("belongs to user 54321"), "{reason}");
        }
    }
}
