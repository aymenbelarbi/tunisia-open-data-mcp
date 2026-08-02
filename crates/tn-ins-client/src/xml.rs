//! XML reading, and the two things that make this portal's XML hostile.
//!
//! # XXE safety
//!
//! `quick-xml` is a pull parser: it never resolves external entities and never
//! fetches a DTD, so the classic XXE read-a-local-file attack is not
//! expressible. That is a property of the parser, not of this code, and it
//! could change — so [`reject_dtd`] refuses any document declaring a DTD at
//! all, before parsing begins.
//!
//! Refusing rather than ignoring is deliberate. The portal has never sent a
//! DTD; a response that suddenly does is either a compromise or a platform
//! change, and both deserve a loud failure over a silent one.
//!
//! # Dirty text
//!
//! Upstream text is not clean and must not be assumed clean:
//!
//! - cube names contain literal tab characters;
//! - descriptions contain mojibake — `C_NSO`'s begins `Cِette`, a stray Arabic
//!   kasra wedged into a French word.
//!
//! Neither is a decoding error on our side, and neither may drop a response.
//! [`tidy`] normalises for display while leaving the characters intact.

use crate::error::InsError;

/// Refuse a document that declares a DTD.
///
/// # Errors
///
/// [`InsError::DtdRefused`] if a `<!DOCTYPE` appears before the root element.
pub(crate) fn reject_dtd(xml: &str, operation: &'static str) -> Result<(), InsError> {
    // Only the prolog can hold a DTD, and the prolog is short. Scanning it
    // beats parsing the whole document to find out.
    let prolog_end = xml.find('>').map_or(xml.len(), |i| (i + 1).min(xml.len()));
    let head = xml.get(..prolog_end.max(256).min(xml.len())).unwrap_or(xml);
    if head.to_ascii_uppercase().contains("<!DOCTYPE") {
        return Err(InsError::DtdRefused { operation });
    }
    Ok(())
}

/// Read an attribute as a `String`, defaulting to empty.
///
/// Decodes and unescapes by hand rather than via `Attribute::unescape_value`,
/// whose signature changes with quick-xml's `encoding` feature — which another
/// crate in the workspace enables under `--all-features`. Going through the raw
/// bytes keeps this compiling whatever the feature unification decides.
pub(crate) fn attr(event: &quick_xml::events::BytesStart<'_>, name: &str) -> String {
    event
        .attributes()
        .flatten()
        .find(|a| a.key.as_ref() == name.as_bytes())
        .map(|a| {
            let raw = String::from_utf8_lossy(&a.value);
            quick_xml::escape::unescape(&raw)
                .map(std::borrow::Cow::into_owned)
                .unwrap_or_else(|_| raw.into_owned())
        })
        .unwrap_or_default()
}

/// Read an attribute, returning `None` when absent or empty.
pub(crate) fn opt_attr(event: &quick_xml::events::BytesStart<'_>, name: &str) -> Option<String> {
    let value = attr(event, name);
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// Normalise upstream text for display.
///
/// Collapses the literal tabs and repeated whitespace that appear in cube
/// names, and trims. Deliberately does **not** attempt to repair mojibake: the
/// bytes are what the portal published, and silently "correcting" a statistics
/// agency's text would be worse than showing it as-is.
#[must_use]
pub fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !last_space {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    out.trim().to_owned()
}

/// Whether a parsed document's status attribute means success.
pub(crate) fn check_status(status: &str, operation: &'static str) -> Result<(), InsError> {
    if status.eq_ignore_ascii_case("Success") {
        Ok(())
    } else {
        Err(InsError::PortalStatus {
            operation,
            status: status.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_dtd_is_refused_before_parsing() {
        let bomb = r#"<?xml version="1.0"?><!DOCTYPE foo [<!ENTITY xxe SYSTEM "file:///etc/passwd">]><Structure/>"#;
        assert!(matches!(
            reject_dtd(bomb, "GetStructure"),
            Err(InsError::DtdRefused { .. })
        ));
    }

    #[test]
    fn a_doctype_in_any_casing_is_refused() {
        for doc in [
            r#"<!doctype x><Structure/>"#,
            r#"<?xml version="1.0"?><!DocType x><Structure/>"#,
        ] {
            assert!(reject_dtd(doc, "GetStructure").is_err(), "{doc}");
        }
    }

    #[test]
    fn the_real_prolog_is_accepted() {
        let real = r#"<?xml version="1.0" encoding="utf-8"?><Structure Status="Success"/>"#;
        assert!(reject_dtd(real, "GetStructure").is_ok());
    }

    #[test]
    fn tidy_collapses_the_tabs_the_portal_puts_in_cube_names() {
        assert_eq!(tidy("Emploi\tet\tchômage"), "Emploi et chômage");
        assert_eq!(tidy("  spaced   out  "), "spaced out");
        assert_eq!(tidy("Socio-économique"), "Socio-économique");
    }

    #[test]
    fn tidy_leaves_mojibake_alone() {
        // C_NSO's real description. The stray kasra is what the portal
        // published; repairing a statistics agency's text silently would be
        // worse than showing it.
        let real = "Cِette base contient les principaux indicateurs";
        assert_eq!(tidy(real), real);
    }

    #[test]
    fn a_failure_status_is_an_error_not_an_empty_result() {
        // `IncorrectRequest` arrives with HTTP 200, so the status line cannot
        // be trusted and the body must be checked.
        let err = check_status("IncorrectRequest", "GetData").unwrap_err();
        assert!(matches!(err, InsError::PortalStatus { .. }));
        assert!(check_status("Success", "GetData").is_ok());
    }
}
