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
//! # What this is not
//!
//! Not OAuth. The 2026-07-28 specification describes an authorization framework
//! for servers that need delegated user identity; nothing here does — there is
//! no per-user data and no third party to delegate from. A bearer token
//! checked in constant time is the whole requirement, and implementing a
//! token-issuing endpoint we do not need would add attack surface, not remove
//! it. If this ever serves per-user data, that is the point to revisit it.
//!
//! # There is no mode without a token
//!
//! An earlier design had a public mode that served every request with no credential,
//! for hosted clients that cannot carry a bearer token. It was removed before the first
//! release (ADR-0001, ADR-0007, ADR-0008): the remote edge serves one operator with static
//! bearer tokens, and a client that cannot send one cannot reach it. An empty token list
//! still means "nothing matches", never "everything passes".

use subtle::ConstantTimeEq as _;

/// How a request proves it may spend the portals' capacity: by presenting one of
/// the configured bearer tokens.
#[derive(Clone)]
pub struct Authenticator {
    /// The accepted tokens, as bytes for constant-time comparison.
    tokens: Vec<Vec<u8>>,
}

impl std::fmt::Debug for Authenticator {
    /// Never prints a token.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Authenticator")
            .field("tokens", &format_args!("{} configured", self.tokens.len()))
            .finish()
    }
}

/// Why a request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthFailure {
    /// No `Authorization` header.
    Missing,
    /// Present, but not `Bearer <token>`.
    Malformed,
    /// Well-formed and wrong.
    Rejected,
}

impl AuthFailure {
    /// The status this failure deserves.
    ///
    /// All three are `401`. Distinguishing "you sent nothing" from "you sent
    /// the wrong thing" in the *status* would be a free oracle; the difference
    /// is recorded in the log, where the operator can see it and an attacker
    /// cannot.
    #[must_use]
    pub const fn status(self) -> u16 {
        401
    }

    /// A short reason, for logs only.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "no_authorization_header",
            Self::Malformed => "not_a_bearer_token",
            Self::Rejected => "token_rejected",
        }
    }
}

impl Authenticator {
    /// Build from the configured tokens.
    ///
    /// **An empty slice is the fail-safe**: no token matches, so nothing is served.
    /// Reinterpreting it as "open" would turn the safest possible mistake — forgetting
    /// to configure a credential — into the worst outcome this crate has.
    #[must_use]
    pub fn new(tokens: &[String]) -> Self {
        Self {
            tokens: tokens.iter().map(|t| t.as_bytes().to_vec()).collect(),
        }
    }

    /// How many tokens are accepted.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    /// Whether no token would ever match, so that nothing is served.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    /// The authentication scheme, for a log field and the readiness body. Always
    /// `"bearer"`: it is the only one there is.
    #[must_use]
    pub const fn mode(&self) -> &'static str {
        "bearer"
    }

    /// Check an `Authorization` header value.
    ///
    /// # Errors
    ///
    /// [`AuthFailure`] describing which of the three ways it failed.
    pub fn check(&self, header: Option<&str>) -> Result<(), AuthFailure> {
        let Some(header) = header else {
            return Err(AuthFailure::Missing);
        };

        // `Bearer` is case-insensitive per RFC 7235; the token is not.
        let Some((scheme, presented)) = header.split_once(' ') else {
            return Err(AuthFailure::Malformed);
        };
        if !scheme.eq_ignore_ascii_case("bearer") {
            return Err(AuthFailure::Malformed);
        }
        let presented = presented.trim();
        if presented.is_empty() {
            return Err(AuthFailure::Malformed);
        }

        // Every token is compared, with no early exit on the first match, so
        // the time taken does not depend on *which* token was presented. The
        // per-token comparison is constant-time in the token's content;
        // differing lengths still short-circuit, which leaks only the length —
        // unavoidable without padding, and not useful against 128-bit hex.
        let presented = presented.as_bytes();
        let mut matched = 0u8;
        for candidate in &self.tokens {
            matched |= candidate.ct_eq(presented).unwrap_u8();
        }

        if matched == 1 {
            Ok(())
        } else {
            Err(AuthFailure::Rejected)
        }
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
        // Same status for both: the difference is for the operator, not the
        // caller, or it becomes a free oracle.
        assert_eq!(
            AuthFailure::Missing.status(),
            AuthFailure::Rejected.status()
        );
        assert_eq!(AuthFailure::Malformed.status(), 401);
    }

    #[test]
    fn other_schemes_are_malformed_not_rejected() {
        let authenticator = auth();
        for header in [
            format!("Basic {A}"),
            format!("token {A}"),
            A.to_owned(),
            "Bearer".to_owned(),
            "Bearer ".to_owned(),
            "Bearer    ".to_owned(),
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
