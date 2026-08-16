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
//! # And the one deployment that has no token
//!
//! Some clients cannot carry a bearer token at all. A hosted connector's
//! documented choices are OAuth or nothing, and this family has no OAuth — so
//! without [`Authenticator::Public`] those clients cannot reach these servers
//! by any route.
//!
//! That variant is therefore a real requirement, and it is also the failure
//! this module was written to prevent, which is why it is *only* reachable
//! through [`Authenticator::public`] and never by degrading: an empty token
//! list still means "nothing matches", not "everything passes". The
//! configuration that produces it demands two agreeing environment variables
//! and refuses either one alone, and the rate limiter in front of the portals
//! is untouched by it.

use subtle::ConstantTimeEq as _;

/// How a request proves it may spend the portals' capacity.
#[derive(Clone)]
pub enum Authenticator {
    /// A request must present one of these tokens.
    Bearer {
        /// The accepted tokens, as bytes for constant-time comparison.
        tokens: Vec<Vec<u8>>,
    },
    /// Every request is served, with no credential asked for.
    ///
    /// Only constructible through [`Authenticator::public`]. Nothing degrades
    /// into it — in particular an empty token list is a [`Self::Bearer`] that
    /// matches nothing, which is the opposite of this.
    Public,
}

impl std::fmt::Debug for Authenticator {
    /// Never prints a token, and never renders the open case like a closed one.
    ///
    /// `0 configured` for [`Self::Public`] would be indistinguishable from a
    /// `Bearer` that rejects everything — the two most opposite states this
    /// type has, and the pair a reader is most likely to be checking between.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bearer { tokens } => f
                .debug_struct("Authenticator")
                .field("tokens", &format_args!("{} configured", tokens.len()))
                .finish(),
            Self::Public => f
                .debug_struct("Authenticator")
                .field("auth", &format_args!("public"))
                .finish(),
        }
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
    /// **Always [`Self::Bearer`], including for an empty slice.** That case is
    /// the fail-safe: no token matches, so nothing is served. Reinterpreting it
    /// as "open" would turn the safest possible mistake — forgetting to
    /// configure a credential — into the worst outcome this crate has.
    #[must_use]
    pub fn new(tokens: &[String]) -> Self {
        Self::Bearer {
            tokens: tokens.iter().map(|t| t.as_bytes().to_vec()).collect(),
        }
    }

    /// Serve every request, with no credential asked for.
    ///
    /// The only way to build [`Self::Public`], and named so that the decision
    /// appears at the call site rather than as the shape of some argument. Its
    /// one caller is [`crate::serve_on`], from a [`crate::RemoteConfig`] that
    /// required two agreeing environment variables to get here.
    #[must_use]
    pub const fn public() -> Self {
        Self::Public
    }

    /// How many tokens are accepted. Zero when open, where none is needed.
    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Self::Bearer { tokens } => tokens.len(),
            Self::Public => 0,
        }
    }

    /// Whether no token would ever match.
    ///
    /// Present so a caller constructing an `Authenticator` by hand can assert
    /// it rather than serve everything.
    ///
    /// **This is not "is it open".** [`Self::Public`] matches everything and
    /// therefore answers `false` here; the two are opposites, and the pair
    /// `len() == 0 && !is_empty()` is exactly the open case. Use [`Self::mode`]
    /// to ask which mode is running.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Bearer { tokens } => tokens.is_empty(),
            Self::Public => false,
        }
    }

    /// Which mode is running, for a log field and the readiness body.
    #[must_use]
    pub const fn mode(&self) -> &'static str {
        match self {
            Self::Bearer { .. } => "bearer",
            Self::Public => "public",
        }
    }

    /// Check an `Authorization` header value.
    ///
    /// # Errors
    ///
    /// [`AuthFailure`] describing which of the three ways it failed. Never, in
    /// [`Self::Public`] mode, which is the whole of what that mode does.
    pub fn check(&self, header: Option<&str>) -> Result<(), AuthFailure> {
        let tokens = match self {
            Self::Public => return Ok(()),
            Self::Bearer { tokens } => tokens,
        };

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
        for candidate in tokens {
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
        // must fail closed rather than open. Now that an open mode exists, this
        // is also the test that keeps the two from being confused: adding
        // `Public` must not make an empty list mean anything new.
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
    fn public_mode_serves_every_request_however_it_is_addressed() {
        // Not just "no header". A client that carries a stale token from a
        // previous deployment, or a proxy that rewrites the header into
        // something malformed, must also be served — otherwise "public" would
        // mean "public unless you try to authenticate", which is the kind of
        // rule nobody can debug from the outside.
        let open = Authenticator::public();
        assert_eq!(open.mode(), "public");
        for header in [
            None,
            Some(format!("Bearer {A}")),
            Some("Bearer wrong".to_owned()),
            Some("Basic ".to_owned()),
            Some(String::new()),
        ] {
            assert_eq!(open.check(header.as_deref()), Ok(()), "{header:?}");
        }
    }

    #[test]
    fn open_and_fail_closed_are_opposites_rather_than_neighbours() {
        // `len() == 0` is true of both, which is why it is not the question to
        // ask. `is_empty()` means "no token would ever match" and separates
        // them; `mode()` names them.
        let open = Authenticator::public();
        let closed = Authenticator::new(&[]);

        assert_eq!(open.len(), closed.len());
        assert!(
            !open.is_empty(),
            "public rejects nothing, so nothing is unmatched"
        );
        assert!(closed.is_empty());
        assert_ne!(open.mode(), closed.mode());
    }

    #[test]
    fn debug_never_prints_a_token_and_never_renders_open_as_closed() {
        let rendered = format!("{:?}", auth());
        assert!(!rendered.contains(A), "{rendered}");
        assert!(rendered.contains("2 configured"), "{rendered}");

        // The pair most likely to be read side by side in an incident.
        let open = format!("{:?}", Authenticator::public());
        let closed = format!("{:?}", Authenticator::new(&[]));
        assert!(open.contains("public"), "{open}");
        assert_ne!(open, closed);
    }
}
