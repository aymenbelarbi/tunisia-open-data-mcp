//! Input validation at the two boundaries where caller-supplied strings become
//! something else: a filesystem path, or a segment of an upstream URL.

use std::fmt;

use crate::error::SecurityError;

/// A string that is safe to use as a single filename component.
///
/// [`tn-cache`](https://docs.rs/tn-cache) stores one file per key and uses the
/// key **verbatim** as the filename rather than hashing it. That is deliberate:
/// a hash would need to stay byte-stable across compiler and dependency
/// upgrades to keep a persisted cache readable, and `DefaultHasher` explicitly
/// does not promise that. Legible filenames also make a cache directory
/// inspectable during an incident.
///
/// The cost is that every safety property has to be established here instead.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SafeKey(String);

impl SafeKey {
    /// Borrow the validated key.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consume the wrapper.
    #[must_use]
    pub fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Display for SafeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for SafeKey {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Longest accepted cache key.
///
/// Most filesystems cap a filename at 255 bytes and the cache appends
/// `.json.tmp` while writing, so this leaves room for the suffix and for
/// multi-byte characters.
const MAX_CACHE_KEY_BYTES: usize = 200;

/// Names Windows refuses to create regardless of extension.
///
/// The test matrix includes Windows, so this is not theoretical: a cache keyed
/// on something that normalises to `con` would fail on one platform only.
const WINDOWS_RESERVED: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Validate a cache key.
///
/// # Errors
///
/// [`SecurityError::UnsafeCacheKey`] if the key is empty, over-long, begins
/// with a dot, contains anything outside printable ASCII (which covers path
/// separators, NUL, control codes and bidi overrides alike), or collides with a
/// name Windows reserves.
///
/// # Examples
///
/// ```
/// use tn_mcp_security::validate;
///
/// assert!(validate::cache_key("catalog-metadata-data-gov-tn").is_ok());
/// assert!(validate::cache_key("../../etc/passwd").is_err());
/// assert!(validate::cache_key("/absolute").is_err());
/// ```
pub fn cache_key(key: &str) -> Result<SafeKey, SecurityError> {
    let reject = |reason: &'static str| {
        Err(SecurityError::UnsafeCacheKey {
            key: key.to_owned(),
            reason,
        })
    };

    if key.is_empty() {
        return reject("empty");
    }
    if key.len() > MAX_CACHE_KEY_BYTES {
        return reject("longer than 200 bytes");
    }
    if key.trim() != key {
        return reject("leading or trailing whitespace");
    }
    // A leading dot hides the file and also covers `.` and `..` in one check.
    if key.starts_with('.') {
        return reject("starts with a dot");
    }

    for ch in key.chars() {
        match ch {
            '/' | '\\' => return reject("contains a path separator"),
            ':' | '*' | '?' | '"' | '<' | '>' | '|' => {
                return reject("contains a reserved character");
            }
            // Printable ASCII only. Two reasons beyond the obvious one:
            //
            // - `char::is_control` covers category Cc but not Cf, so it lets
            //   `U+202E RIGHT-TO-LEFT OVERRIDE` through — a key that reads one
            //   way and renders another in a directory listing.
            // - macOS normalises filenames, so two keys differing only by
            //   Unicode composition would silently become one cache entry.
            //
            // Nothing is lost: every key in this family derives from a CKAN
            // slug or a literal, both of which are already ASCII.
            c if !c.is_ascii_graphic() => {
                return reject("contains a non-printable-ASCII character");
            }
            _ => {}
        }
    }

    // Windows matches reserved device names on the stem, before any extension,
    // and case-insensitively.
    let stem = key.split('.').next().unwrap_or(key).to_ascii_lowercase();
    if WINDOWS_RESERVED.contains(&stem.as_str()) {
        return reject("collides with a Windows reserved device name");
    }

    Ok(SafeKey(key.to_owned()))
}

/// Validate a CKAN dataset or organisation name.
///
/// CKAN generates these by slugifying a title, so the shape is stable across
/// all four portals in the family: lowercase ASCII, digits, hyphen and
/// underscore.
///
/// The 100-character ceiling is CKAN's own and cannot be tightened casually —
/// the longest name in the recorded fixtures is 94 characters
/// (`station-climatique-station-mahdia-…-fieldclimate`, present on both
/// data.gov.tn and agridata).
///
/// # Errors
///
/// [`SecurityError::InvalidIdentifier`] for anything outside that shape,
/// including the `/`, `?`, `#` and `%` that would let a caller reshape the
/// upstream request path.
pub fn ckan_name(name: &str) -> Result<&str, SecurityError> {
    let reject = |reason: &'static str| {
        Err(SecurityError::InvalidIdentifier {
            kind: "CKAN name",
            value: name.to_owned(),
            reason,
        })
    };

    if name.is_empty() {
        return reject("empty");
    }
    if name.chars().count() > 100 {
        return reject("longer than 100 characters");
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return reject("expected lowercase ASCII, digits, hyphen or underscore");
    }

    Ok(name)
}

/// Validate a CKAN UUID — a dataset, resource, organisation or group id.
///
/// Every id observed across the four portals is a canonical hyphenated UUID,
/// so the check is exact rather than lenient.
///
/// # Errors
///
/// [`SecurityError::InvalidIdentifier`] if the value is not `8-4-4-4-12`
/// lowercase-or-uppercase hexadecimal.
pub fn ckan_uuid(id: &str) -> Result<&str, SecurityError> {
    let reject = |reason: &'static str| {
        Err(SecurityError::InvalidIdentifier {
            kind: "CKAN id",
            value: id.to_owned(),
            reason,
        })
    };

    let groups: Vec<&str> = id.split('-').collect();
    if groups.len() != 5 {
        return reject("expected a hyphenated UUID");
    }
    let expected = [8_usize, 4, 4, 4, 12];
    for (group, want) in groups.iter().zip(expected.iter()) {
        if group.len() != *want || !group.chars().all(|c| c.is_ascii_hexdigit()) {
            return reject("expected a hyphenated UUID");
        }
    }

    Ok(id)
}

/// Validate an identifier that may be either a name or a UUID.
///
/// `package_show` and `resource_show` both accept either form, so tools that
/// pass a caller's string straight through need a check that accepts both and
/// nothing else.
///
/// # Errors
///
/// [`SecurityError::InvalidIdentifier`] if the value is neither shape.
pub fn ckan_name_or_uuid(value: &str) -> Result<&str, SecurityError> {
    if ckan_uuid(value).is_ok() {
        return Ok(value);
    }
    ckan_name(value).map_err(|_| SecurityError::InvalidIdentifier {
        kind: "CKAN name or id",
        value: value.to_owned(),
        reason: "expected a slug or a hyphenated UUID",
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn traversal_shaped_keys_are_refused() {
        for key in [
            "../../etc/passwd",
            "..",
            ".",
            ".hidden",
            "/absolute/path",
            "C:\\windows",
            "nested/key",
            "back\\slash",
            "",
        ] {
            assert!(cache_key(key).is_err(), "{key:?} should be refused");
        }
    }

    #[test]
    fn control_characters_and_nul_are_refused() {
        assert!(cache_key("with\0nul").is_err());
        assert!(cache_key("with\nnewline").is_err());
        assert!(cache_key("with\ttab").is_err());
        assert!(cache_key("with space").is_err());
    }

    #[test]
    fn unicode_is_refused_in_keys_even_though_it_is_kept_in_values() {
        // U+202E is category Cf, not Cc, so `char::is_control` does not catch
        // it: a key ending `\u{202e}gnp.exe` lists as `exe.png`.
        assert!(cache_key("safe\u{202e}gnp.exe").is_err());
        // And composed vs decomposed forms would collide on a normalising
        // filesystem, quietly merging two cache entries into one.
        assert!(cache_key("caf\u{e9}").is_err());
        assert!(cache_key("cafe\u{301}").is_err());
        // Arabic is first-class in tool *output* — see `Budget::sanitize_text`
        // — but a cache filename is ours to choose, so it stays ASCII.
        assert!(cache_key("إحصائيات").is_err());
    }

    #[test]
    fn windows_reserved_names_are_refused_on_every_platform() {
        // Refused everywhere, not just on Windows: a cache that works on Linux
        // and fails on Windows is worse than one that fails consistently.
        for key in ["con", "CON", "nul", "com1", "LPT9", "aux.json"] {
            assert!(cache_key(key).is_err(), "{key:?} should be refused");
        }
        assert!(
            cache_key("console").is_ok(),
            "only exact stems are reserved"
        );
    }

    #[test]
    fn realistic_keys_are_accepted() {
        for key in [
            "catalog-metadata-data-gov-tn",
            "ins_catalogue_78_cubes",
            "datastore-rows-7940df8b-7f90-4b59-83e4-fa58b37c8a7b",
            "environnement.inventaire_ANGED",
        ] {
            assert!(cache_key(key).is_ok(), "{key:?} should be accepted");
        }
    }

    #[test]
    fn over_long_keys_are_refused_before_the_filesystem_sees_them() {
        let long = "a".repeat(201);
        assert!(cache_key(&long).is_err());
        assert!(cache_key(&"a".repeat(200)).is_ok());
    }

    #[test]
    fn the_longest_real_dataset_name_still_validates() {
        // 94 characters, present on both data.gov.tn and agridata. If the cap
        // were lowered to 64 this portal would become unreachable.
        let name = "station-climatique-station-mahdia-gda-bir-ben-kemla-sous-serre-dggree-2024-mahdia-fieldclimate";
        assert_eq!(name.len(), 94);
        assert!(ckan_name(name).is_ok());
    }

    #[test]
    fn names_that_could_reshape_a_request_path_are_refused() {
        for name in [
            "../status_show",
            "dataset?q=1",
            "dataset#frag",
            "dataset%2f",
            "Dataset-With-Caps",
            "dataset name",
            "",
        ] {
            assert!(ckan_name(name).is_err(), "{name:?} should be refused");
        }
    }

    #[test]
    fn real_uuids_validate_and_near_misses_do_not() {
        assert!(ckan_uuid("7940df8b-7f90-4b59-83e4-fa58b37c8a7b").is_ok());
        assert!(ckan_uuid("A6787314-3207-40A6-BBC4-534B84571371").is_ok());

        for id in [
            "7940df8b7f904b5983e4fa58b37c8a7b",     // unhyphenated
            "7940df8b-7f90-4b59-83e4",              // truncated
            "7940df8b-7f90-4b59-83e4-fa58b37c8a7z", // non-hex
            "7940df8b-7f90-4b59-83e4-fa58b37c8a7b-",
            "",
        ] {
            assert!(ckan_uuid(id).is_err(), "{id:?} should be refused");
        }
    }

    #[test]
    fn package_show_style_identifiers_accept_both_forms() {
        assert!(ckan_name_or_uuid("referentiel-national-d-arret").is_ok());
        assert!(ckan_name_or_uuid("a6787314-3207-40a6-bbc4-534b84571371").is_ok());
        assert!(ckan_name_or_uuid("../../status_show").is_err());
    }
}
