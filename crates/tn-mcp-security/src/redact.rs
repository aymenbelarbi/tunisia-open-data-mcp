//! Keeping secrets out of logs.
//!
//! `tn-http` is already careful — its retry path logs `host`, never the full
//! URL. This module exists so that nine server crates written later stay
//! careful too, without each having to rediscover the rule.

use std::fmt;

use url::Url;

/// A value that never appears in log output.
///
/// Both [`fmt::Debug`] and [`fmt::Display`] print a placeholder, so a
/// `#[derive(Debug)]` on the enclosing struct — the usual way a secret leaks —
/// cannot expose it. Reading the value takes the deliberately conspicuous
/// [`expose`](Redacted::expose).
///
/// # Examples
///
/// ```
/// use tn_mcp_security::Redacted;
///
/// #[derive(Debug)]
/// struct Config {
///     host: String,
///     token: Redacted<String>,
/// }
///
/// let c = Config {
///     host: "catalog.data.gov.tn".into(),
///     token: Redacted::new("s3cret".to_owned()),
/// };
/// assert!(!format!("{c:?}").contains("s3cret"));
/// assert_eq!(c.token.expose(), "s3cret");
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Redacted<T>(T);

impl<T> Redacted<T> {
    /// Wrap a value.
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    /// Read the value. Named to be visible in review.
    pub const fn expose(&self) -> &T {
        &self.0
    }

    /// Take the value back out.
    ///
    /// Not `const`: a generic `T` carries drop glue, which `const fn` forbids.
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> fmt::Debug for Redacted<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

impl<T> fmt::Display for Redacted<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

impl<T> From<T> for Redacted<T> {
    fn from(value: T) -> Self {
        Self(value)
    }
}

/// Render a URL for logging with its credentials and query string removed.
///
/// Scheme, host, port and path are kept — they are what makes a log line
/// useful, and the path carries only dataset and resource identifiers. The
/// query string is dropped wholesale rather than filtered by parameter name:
/// CKAN deployments differ in where they accept an API key, so an allowlist of
/// "safe" parameters would be a guess.
///
/// # Examples
///
/// ```
/// use tn_mcp_security::redact_url;
/// use url::Url;
///
/// let u = Url::parse("https://user:pw@catalog.data.gov.tn/api/3/action/package_show?id=x&key=abc")?;
/// assert_eq!(
///     redact_url(&u),
///     "https://catalog.data.gov.tn/api/3/action/package_show"
/// );
/// # Ok::<(), url::ParseError>(())
/// ```
#[must_use]
pub fn redact_url(url: &Url) -> String {
    let mut clean = url.clone();
    clean.set_query(None);
    clean.set_fragment(None);
    // `set_username`/`set_password` return Err for cannot-be-a-base URLs, where
    // there is no userinfo to strip in the first place.
    let _ = clean.set_username("");
    let _ = clean.set_password(None);

    let rendered = clean.to_string();
    // `Url` keeps the `@` separator when only the username was cleared.
    rendered.replace("://@", "://")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn debug_and_display_both_hide_the_value() {
        let secret = Redacted::new("api-key-1234");
        assert_eq!(format!("{secret:?}"), "<redacted>");
        assert_eq!(format!("{secret}"), "<redacted>");
        assert_eq!(*secret.expose(), "api-key-1234");
    }

    #[test]
    fn a_derived_debug_on_the_parent_cannot_leak_it() {
        #[derive(Debug)]
        struct Config {
            host: &'static str,
            token: Redacted<&'static str>,
        }
        let config = Config {
            host: "catalog.data.gov.tn",
            token: Redacted::new("api-key-1234"),
        };
        let rendered = format!("{config:?}");
        assert_eq!(config.host, "catalog.data.gov.tn");
        // The value is still usable — it is hidden from logs, not destroyed.
        assert_eq!(*config.token.expose(), "api-key-1234");
        assert!(rendered.contains("catalog.data.gov.tn"));
        assert!(!rendered.contains("api-key-1234"), "leaked: {rendered}");
    }

    #[test]
    fn query_strings_and_credentials_are_stripped() {
        let url = Url::parse(
            "https://user:pw@catalog.data.gov.tn/api/3/action/package_show?id=x&api_key=secret",
        )
        .unwrap();
        let redacted = redact_url(&url);
        assert_eq!(
            redacted,
            "https://catalog.data.gov.tn/api/3/action/package_show"
        );
        assert!(!redacted.contains("secret"));
        assert!(!redacted.contains("pw"));
    }

    #[test]
    fn a_plain_url_survives_unchanged() {
        // The two plaintext-HTTP portals must still be recognisable in logs.
        let url = Url::parse("http://dataportal.ins.tn/WebApi/GetStructure").unwrap();
        assert_eq!(
            redact_url(&url),
            "http://dataportal.ins.tn/WebApi/GetStructure"
        );
    }

    #[test]
    fn fragments_go_too() {
        let url = Url::parse("https://catalog.data.gov.tn/dataset/x#section").unwrap();
        assert_eq!(redact_url(&url), "https://catalog.data.gov.tn/dataset/x");
    }
}
