//! Bearer-token authentication at the MCP edge.
//!
//! # Why there is auth at all
//!
//! Every upstream portal is public and keyless, so it is tempting to conclude
//! there is nothing to protect. There is: this server is a *rate-limited,
//! caching, retrying* front end to four fragile ministry websites. Left open,
//! it is a convenient amplifier pointed at them — and the INS portal has
//! already gone down once during this project from unthrottled requests.
//!
//! Authentication is therefore not about the data. It is about who gets to
//! spend the portals' capacity through us.
//!
//! # Two modes
//!
//! What is here is the default: static bearer tokens the operator configured, compared in
//! constant time. The other mode, [`crate::oauth`], is chosen by its own settings and
//! accepts access tokens an external authorization server issued for this server. The two
//! are never on together, and neither issues a token: a token-issuing endpoint nobody
//! needs would add attack surface, not remove it. Both read the `Authorization` header by the
//! same rules and name a refusal with [`AuthFailure`].
//!
//! # There is no mode without a token
//!
//! An earlier design had a public mode that served every request with no credential,
//! for hosted clients that cannot carry a bearer token. It was removed before the first
//! release (ADR-0001, ADR-0007, ADR-0008): a client that cannot send a bearer token cannot
//! reach the remote edge. An empty token list
//! still means "nothing matches", never "everything passes".

use std::sync::{Arc, RwLock};

use http::HeaderMap;
use http::header::AUTHORIZATION;
use subtle::ConstantTimeEq as _;

use crate::oauth::TokenProblem;
use crate::tokens::TokenEntry;

/// The tokens in force at one moment: the secret as bytes for constant-time comparison,
/// and the label its holder is logged under.
struct TokenSet {
    entries: Vec<(Arc<str>, Vec<u8>)>,
}

impl TokenSet {
    fn from_entries(entries: &[TokenEntry]) -> Self {
        Self {
            entries: entries
                .iter()
                .map(|e| (Arc::from(e.label.as_str()), e.token.as_bytes().to_vec()))
                .collect(),
        }
    }
}

/// How a request proves it may spend the portals' capacity: by presenting one of
/// the configured bearer tokens.
///
/// The set can be replaced while the edge runs ([`Self::replace`], used by
/// [`crate::reload`]); a clone shares it, so every connection sees the swap on its next
/// request.
#[derive(Clone)]
pub struct Authenticator {
    /// The accepted tokens. Swapped whole, never edited in place.
    tokens: Arc<RwLock<Arc<TokenSet>>>,
    /// Counts swaps, so a holder of derived state (the rate-limit buckets) can tell the
    /// tokens changed.
    generation: Arc<std::sync::atomic::AtomicU64>,
}

impl std::fmt::Debug for Authenticator {
    /// Never prints a token.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Authenticator")
            .field("tokens", &format_args!("{} configured", self.len()))
            .finish()
    }
}

/// Why a request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthFailure {
    /// No `Authorization` header, or one of another scheme than `Bearer`.
    Missing,
    /// `Bearer` without one well-formed token, or a header sent more than once.
    Malformed,
    /// Well-formed and wrong.
    Rejected,
    /// An OAuth access token that did not pass validation.
    Token(TokenProblem),
    /// A valid OAuth access token without a scope this server requires.
    InsufficientScope,
}

impl AuthFailure {
    /// The status this failure deserves.
    ///
    /// OAuth 2.1 section 5.3 and RFC 6750 section 3.1: `400` for a malformed bearer
    /// credential, `403` for a valid token that is not enough, `401` for the rest.
    #[must_use]
    pub const fn status(self) -> u16 {
        match self {
            Self::Missing | Self::Rejected | Self::Token(_) => 401,
            Self::Malformed => 400,
            Self::InsufficientScope => 403,
        }
    }

    /// The `error` parameter of the challenge. A request with no credential, or with one of a
    /// method not supported here, gets none (OAuth 2.1 section 5.3): it did nothing wrong yet.
    #[must_use]
    pub const fn error_code(self) -> Option<&'static str> {
        match self {
            Self::Missing => None,
            Self::Malformed => Some("invalid_request"),
            Self::Rejected | Self::Token(_) => Some("invalid_token"),
            Self::InsufficientScope => Some("insufficient_scope"),
        }
    }

    /// A short reason, for logs only.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "no_authorization_header",
            Self::Malformed => "not_a_bearer_token",
            Self::Rejected => "token_rejected",
            Self::Token(problem) => problem.as_str(),
            Self::InsufficientScope => "insufficient_scope",
        }
    }
}

/// The value of the request's one `Authorization` header.
///
/// # Errors
///
/// [`AuthFailure::Missing`] when there is none, [`AuthFailure::Malformed`] when there is
/// more than one: two values are two claims, and the edge does not choose. A value that is not
/// text is malformed after `Bearer`, and missing after another scheme.
pub fn authorization(headers: &HeaderMap) -> Result<&str, AuthFailure> {
    let mut values = headers.get_all(AUTHORIZATION).iter();
    let first = values.next().ok_or(AuthFailure::Missing)?;
    if values.next().is_some() {
        return Err(AuthFailure::Malformed);
    }
    first.to_str().map_err(|_| {
        if is_bearer(first.as_bytes()) {
            AuthFailure::Malformed
        } else {
            AuthFailure::Missing
        }
    })
}

/// Whether an `Authorization` value is of the `Bearer` scheme. The scheme ends at the first
/// character RFC 9110 does not allow in one, so `Bearer:` is a malformed `Bearer` and not
/// another scheme.
fn is_bearer(value: &[u8]) -> bool {
    value
        .split(|b| !(b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(b)))
        .next()
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case(b"bearer"))
}

/// What follows `Bearer` in an `Authorization` value, not yet known to be one token.
fn bearer_value(header: &str) -> Result<&str, AuthFailure> {
    // OAuth 2.1 section 5.3: a client that used another method is told where to get a
    // credential, as one that sent none.
    if !is_bearer(header.as_bytes()) {
        return Err(AuthFailure::Missing);
    }
    // `Bearer` is case-insensitive per RFC 7235; the token is not.
    let (scheme, presented) = header.split_once(' ').ok_or(AuthFailure::Malformed)?;
    let presented = presented.trim();
    if !scheme.eq_ignore_ascii_case("bearer") || presented.is_empty() {
        return Err(AuthFailure::Malformed);
    }
    Ok(presented)
}

/// Whether a value is one token as RFC 6750 section 2.1 writes it (`b64token`).
fn is_one_token(value: &str) -> bool {
    let body = value.trim_end_matches('=');
    !body.is_empty()
        && body
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~+/".contains(&b))
}

/// The token in an `Authorization` value.
///
/// # Errors
///
/// [`AuthFailure::Missing`] when the scheme is not `Bearer`, [`AuthFailure::Malformed`] when
/// what follows it is not one token.
pub fn bearer_token(header: &str) -> Result<&str, AuthFailure> {
    bearer_value(header).and_then(|value| {
        is_one_token(value)
            .then_some(value)
            .ok_or(AuthFailure::Malformed)
    })
}

impl Authenticator {
    /// Build from the configured tokens, labelled `token-1`, `token-2`, and so on.
    ///
    /// **An empty slice is the fail-safe**: no token matches, so nothing is served.
    /// Reinterpreting it as "open" would turn the safest possible mistake — forgetting
    /// to configure a credential — into the worst outcome this crate has.
    #[must_use]
    pub fn new(tokens: &[String]) -> Self {
        let entries: Vec<TokenEntry> = tokens
            .iter()
            .enumerate()
            .map(|(i, token)| TokenEntry {
                label: format!("token-{}", i + 1),
                token: token.clone(),
            })
            .collect();
        Self::with_labels(&entries)
    }

    /// Build from tokens that carry labels.
    #[must_use]
    pub fn with_labels(entries: &[TokenEntry]) -> Self {
        Self {
            tokens: Arc::new(RwLock::new(Arc::new(TokenSet::from_entries(entries)))),
            generation: Arc::new(std::sync::atomic::AtomicU64::new(1)),
        }
    }

    /// Swap in a new set. A request already being checked finishes against the old one;
    /// the next sees the new. Returns whether anything changed.
    pub fn replace(&self, entries: &[TokenEntry]) -> bool {
        let new = Arc::new(TokenSet::from_entries(entries));
        let Ok(mut guard) = self.tokens.write() else {
            // A poisoned lock leaves the previous set in force, which is the safe side.
            return false;
        };
        let same = guard.entries == new.entries;
        *guard = new;
        if !same {
            self.generation
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        !same
    }

    /// A number that changes whenever the set of tokens does.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn current(&self) -> Arc<TokenSet> {
        self.tokens.read().map_or_else(
            |_| {
                Arc::new(TokenSet {
                    entries: Vec::new(),
                })
            },
            |g| Arc::clone(&g),
        )
    }

    /// How many tokens are accepted.
    #[must_use]
    pub fn len(&self) -> usize {
        self.current().entries.len()
    }

    /// Whether no token would ever match, so that nothing is served.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The labels of the tokens accepted now, in order. Never a token.
    #[must_use]
    pub fn labels(&self) -> Vec<Arc<str>> {
        self.current()
            .entries
            .iter()
            .map(|(label, _)| Arc::clone(label))
            .collect()
    }

    /// The mode, for a log field and the readiness body: `"bearer"`, for static tokens.
    /// OAuth mode is `"oauth"` and does not use this type.
    #[must_use]
    pub const fn mode(&self) -> &'static str {
        "bearer"
    }

    /// Check an `Authorization` header value, and name the token that matched.
    ///
    /// # Errors
    ///
    /// [`AuthFailure`] describing which of the three ways it failed.
    pub fn check(&self, header: Option<&str>) -> Result<Arc<str>, AuthFailure> {
        let Some(header) = header else {
            return Err(AuthFailure::Missing);
        };

        let value = bearer_value(header)?;

        // Every token is compared, with no early exit on the first match, so
        // the time taken does not depend on *which* token was presented. The
        // per-token comparison is constant-time in the token's content;
        // differing lengths still short-circuit, which leaks only the length —
        // unavoidable without padding, and not useful against 128-bit hex.
        let presented = value.as_bytes();
        let set = self.current();
        let mut matched: Option<&Arc<str>> = None;
        for (label, candidate) in &set.entries {
            if bool::from(candidate.ct_eq(presented)) {
                matched = Some(label);
            }
        }

        // Judged only once nothing matched, so a configured token of an unusual shape
        // still works.
        matched.map_or_else(
            || {
                Err(if is_one_token(value) {
                    AuthFailure::Rejected
                } else {
                    AuthFailure::Malformed
                })
            },
            |label| Ok(Arc::clone(label)),
        )
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    const A: &str = "0123456789abcdef0123456789abcdef";
    const B: &str = "fedcba9876543210fedcba9876543210";

    fn auth() -> Authenticator {
        Authenticator::new(&[A.to_owned(), B.to_owned()])
    }

    #[test]
    fn a_correct_token_is_accepted() {
        assert!(auth().check(Some(&format!("Bearer {A}"))).is_ok());
    }

    #[test]
    fn every_configured_token_works_so_rotation_has_no_gap() {
        // The reason tokens are a list: add the new one, redeploy clients,
        // drop the old one, with no window where nothing works.
        let authenticator = auth();
        assert!(authenticator.check(Some(&format!("Bearer {A}"))).is_ok());
        assert!(authenticator.check(Some(&format!("Bearer {B}"))).is_ok());
        assert_eq!(authenticator.len(), 2);
        assert!(!authenticator.is_empty());
    }

    #[test]
    fn the_scheme_is_case_insensitive_but_the_token_is_not() {
        // RFC 7235 for the scheme. A case-insensitive *token* would divide the
        // keyspace by a large factor.
        let authenticator = auth();
        for scheme in ["Bearer", "bearer", "BEARER", "BeArEr"] {
            assert!(
                authenticator.check(Some(&format!("{scheme} {A}"))).is_ok(),
                "{scheme}"
            );
        }
        assert_eq!(
            authenticator.check(Some(&format!("Bearer {}", A.to_uppercase()))),
            Err(AuthFailure::Rejected)
        );
    }

    #[test]
    fn a_missing_header_is_distinguished_from_a_wrong_one_in_logs_only() {
        let authenticator = auth();
        assert_eq!(authenticator.check(None), Err(AuthFailure::Missing));
        assert_eq!(
            authenticator.check(Some(&format!("Bearer {}", "0".repeat(32)))),
            Err(AuthFailure::Rejected)
        );
        // Same status for both; only the challenge's `error` tells them apart, as RFC 6750
        // section 3.1 asks.
        assert_eq!(
            AuthFailure::Missing.status(),
            AuthFailure::Rejected.status()
        );
        assert_eq!(AuthFailure::Missing.error_code(), None);
        assert_eq!(AuthFailure::Rejected.error_code(), Some("invalid_token"));
        // #544: a header that is not a bearer credential is a bad request.
        assert_eq!(AuthFailure::Malformed.status(), 400);
        assert_eq!(AuthFailure::Malformed.error_code(), Some("invalid_request"));
    }

    /// #544: two tokens in one header, or two headers, are malformed; a configured token of
    /// an unusual shape still works.
    #[test]
    fn more_than_one_credential_is_malformed() {
        let authenticator = auth();
        for header in [format!("Bearer {A} {B}"), format!("Bearer {A}, Bearer {B}")] {
            assert_eq!(
                authenticator.check(Some(&header)),
                Err(AuthFailure::Malformed),
                "{header}"
            );
            assert_eq!(bearer_token(&header), Err(AuthFailure::Malformed));
        }
        assert_eq!(bearer_token(&format!("bearer  {A}")), Ok(A));
        assert_eq!(bearer_token("Bearer aZ09-._~+/=="), Ok("aZ09-._~+/=="));

        let mut headers = HeaderMap::new();
        assert_eq!(authorization(&headers), Err(AuthFailure::Missing));
        let value = http::HeaderValue::from_static("Bearer x");
        headers.append(AUTHORIZATION, value.clone());
        assert_eq!(authorization(&headers), Ok("Bearer x"));
        headers.append(AUTHORIZATION, value);
        assert_eq!(authorization(&headers), Err(AuthFailure::Malformed));

        let spaced = "a phrase of several words 0123456789";
        let authenticator = Authenticator::new(&[spaced.to_owned()]);
        assert!(
            authenticator
                .check(Some(&format!("Bearer {spaced}")))
                .is_ok()
        );
    }

    /// #547: another scheme is no bearer credential at all.
    #[test]
    fn other_schemes_are_missing_not_malformed() {
        let authenticator = auth();
        for header in [
            format!("Basic {A}"),
            format!("token {A}"),
            format!("Bearers {A}"),
            A.to_owned(),
            String::new(),
        ] {
            assert_eq!(
                authenticator.check(Some(&header)),
                Err(AuthFailure::Missing),
                "{header:?}"
            );
            assert_eq!(bearer_token(&header), Err(AuthFailure::Missing));
        }
        // Text or not, the scheme decides.
        for (bytes, failure) in [
            (&b"Basic \xff"[..], AuthFailure::Missing),
            (&b"bearer \xff"[..], AuthFailure::Malformed),
        ] {
            let mut headers = HeaderMap::new();
            headers.insert(AUTHORIZATION, http::HeaderValue::from_bytes(bytes).unwrap());
            assert_eq!(authorization(&headers), Err(failure));
        }
    }

    #[test]
    fn a_bearer_header_without_a_well_formed_token_is_malformed() {
        let authenticator = auth();
        for header in [
            "Bearer".to_owned(),
            "Bearer ".to_owned(),
            "Bearer    ".to_owned(),
            format!("Bearer:{A}"),
            format!("Bearer: {A}"),
            format!("Bearer\t{A}"),
            format!("Bearer \"{A}\""),
            format!("Bearer ={A}"),
            "Bearer ==".to_owned(),
        ] {
            assert_eq!(
                authenticator.check(Some(&header)),
                Err(AuthFailure::Malformed),
                "{header:?}"
            );
        }
    }

    #[test]
    fn a_prefix_of_a_valid_token_does_not_pass() {
        // The bug a naive `starts_with` would introduce, and the reason for an
        // equality comparison rather than a prefix one.
        let authenticator = auth();
        for length in [1, 8, 31] {
            let prefix = A.get(..length).unwrap();
            assert_eq!(
                authenticator.check(Some(&format!("Bearer {prefix}"))),
                Err(AuthFailure::Rejected),
                "{length}"
            );
        }
        // And neither does a valid token with something appended.
        assert_eq!(
            authenticator.check(Some(&format!("Bearer {A}x"))),
            Err(AuthFailure::Rejected)
        );
    }

    #[test]
    fn an_authenticator_with_no_tokens_accepts_nothing() {
        // `RemoteConfig` prevents this, but if one is ever built by hand it
        // must fail closed rather than open.
        let empty = Authenticator::new(&[]);
        assert!(empty.is_empty());
        assert_eq!(empty.mode(), "bearer");
        assert_eq!(
            empty.check(Some(&format!("Bearer {A}"))),
            Err(AuthFailure::Rejected)
        );
        assert_eq!(empty.check(None), Err(AuthFailure::Missing));
    }

    #[test]
    fn debug_never_prints_a_token() {
        let rendered = format!("{:?}", auth());
        assert!(!rendered.contains(A), "{rendered}");
        assert!(rendered.contains("2 configured"), "{rendered}");
    }
}
