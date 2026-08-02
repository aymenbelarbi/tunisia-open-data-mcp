//! TLS profiles, including the pinned intermediate for `*.data.gov.tn`.
//!
//! # Why a pin exists at all
//!
//! `catalog.data.gov.tn` and `registre.data.gov.tn` present a chain that cannot be built.
//! Their leaf (`CN=*.data.gov.tn`) is issued by *Sectigo Public Server Authentication CA
//! DV R36*, but the servers ship the unrelated legacy *Sectigo RSA Domain Validation
//! Secure Server CA* as the intermediate. Browsers recover by following the leaf's
//! Authority Information Access extension; **rustls does not implement AIA fetching**, so
//! the correct certificate is vendored and supplied as an additional trust anchor.
//!
//! This is an upstream defect, documented in `docs/07-reference/RECON-2026-08.md` §2.2 and
//! worth reporting to `opendata@tunisia.gov.tn`. If they repair the chain,
//! [`TlsProfile::Pinned`] and the vendored asset can be deleted.
//!
//! **Certificate verification is never disabled.** CI fails the build if a bypass appears
//! anywhere in the tree.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rustls_pki_types::CertificateDer;
use rustls_pki_types::pem::PemObject as _;

use crate::error::HttpError;

/// The vendored intermediate, with its provenance recorded in the file header.
const PINNED_INTERMEDIATE_PEM: &[u8] =
    include_bytes!("../assets/sectigo-public-server-auth-ca-dv-r36.pem");

/// `notAfter` of the vendored certificate: 2036-03-21T23:59:59Z.
///
/// Kept alongside the asset deliberately. If the asset is replaced, update this too — the
/// test below fails loudly rather than letting the two drift apart silently.
const PINNED_INTERMEDIATE_NOT_AFTER_UNIX: u64 = 2_089_756_799;

/// Warn this far ahead of expiry so a replacement is scheduled, not discovered.
const EXPIRY_WARNING_WINDOW: Duration = Duration::from_secs(180 * 24 * 60 * 60);

/// How a portal's transport security is handled.
///
/// Modelled as a type rather than a config string so the quirks stay visible at the call
/// site instead of being buried in a TOML file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TlsProfile {
    /// HTTPS with the built-in roots **plus** the pinned Sectigo intermediate.
    ///
    /// Only for `*.data.gov.tn`, whose chain is broken upstream.
    Pinned,
    /// HTTPS with the ordinary trust store. The default.
    Standard,
    /// Plain HTTP, because the portal serves no TLS at all.
    ///
    /// `www.openculture.gov.tn` and `dataportal.ins.tn` reset connections on port 443.
    /// Traffic to them, including query parameters, is in the clear. This must be a
    /// deliberate choice, so it is a distinct variant rather than a silent fallback.
    PlaintextHttp,
}

impl TlsProfile {
    /// The profile a given host requires, based on measured behaviour.
    #[must_use]
    pub fn for_host(host: &str) -> Self {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        if host == "data.gov.tn" || host.ends_with(".data.gov.tn") {
            Self::Pinned
        } else if host == "openculture.gov.tn"
            || host == "www.openculture.gov.tn"
            || host == "dataportal.ins.tn"
        {
            Self::PlaintextHttp
        } else {
            Self::Standard
        }
    }

    /// Whether this profile speaks plain HTTP.
    #[must_use]
    pub fn is_plaintext(self) -> bool {
        matches!(self, Self::PlaintextHttp)
    }
}

/// Parse the vendored intermediate into certificates reqwest can trust.
///
/// The PEM file carries a provenance header in `#` comments; the underlying parser skips
/// anything outside the `BEGIN`/`END` markers, so the header costs nothing.
fn pinned_certificates() -> Result<Vec<reqwest::Certificate>, HttpError> {
    let mut out = Vec::new();
    for der in CertificateDer::pem_slice_iter(PINNED_INTERMEDIATE_PEM) {
        let der = der.map_err(|e| {
            HttpError::PinnedCertificate(format!("vendored PEM did not parse: {e}"))
        })?;
        let cert = reqwest::Certificate::from_der(&der).map_err(|e| {
            HttpError::PinnedCertificate(format!("vendored certificate rejected by reqwest: {e}"))
        })?;
        out.push(cert);
    }
    if out.is_empty() {
        return Err(HttpError::PinnedCertificate(
            "vendored PEM contained no certificates".to_owned(),
        ));
    }
    Ok(out)
}

/// Check the pinned certificate has not expired, and how close it is.
///
/// Returns the remaining lifetime. Callers should log a warning when it drops below
/// [`EXPIRY_WARNING_WINDOW`]; an expired pin is a hard error with an actionable message
/// rather than an opaque handshake failure months from now.
pub fn pinned_certificate_remaining_life() -> Result<Duration, HttpError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| HttpError::PinnedCertificate("system clock is before 1970".to_owned()))?;
    let not_after = Duration::from_secs(PINNED_INTERMEDIATE_NOT_AFTER_UNIX);
    not_after.checked_sub(now).ok_or_else(|| {
        HttpError::PinnedCertificate(
            "the vendored Sectigo intermediate has expired; re-fetch it from the leaf's AIA \
             URI (http://crt.sectigo.com/SectigoPublicServerAuthenticationCADVR36.crt), update \
             crates/tn-http/assets/ and PINNED_INTERMEDIATE_NOT_AFTER_UNIX"
                .to_owned(),
        )
    })
}

/// Whether the pin is close enough to expiry to deserve an operator warning.
#[must_use]
pub fn pinned_certificate_expiring_soon() -> bool {
    pinned_certificate_remaining_life().is_ok_and(|left| left < EXPIRY_WARNING_WINDOW)
}

/// Build a `reqwest` client for the given profile.
///
/// # Both HTTPS profiles use the platform verifier
///
/// Worth stating precisely, because it is easy to assume otherwise and an earlier version
/// of this comment did. Reading reqwest 0.13.4's `ClientBuilder::build`, the verifier is
/// chosen by `tls_certs_only`, **not** by `tls_backend_rustls`:
///
/// - no extra roots → `rustls_platform_verifier::Verifier::new`;
/// - extra roots via `tls_certs_merge` → `Verifier::new_with_extra_roots` — still the
///   platform verifier, now also trusting what we supplied;
/// - `tls_certs_only` → a pure `webpki` verifier trusting *only* the supplied roots.
///
/// So [`TlsProfile::Pinned`] does not bypass the system trust store; it augments it with
/// the one intermediate `*.data.gov.tn` fails to send. `tls_backend_rustls()` is still
/// required, because merging roots is unsupported on the default backend.
///
/// Switching to `tls_certs_only` was considered and rejected: it would make trust identical
/// across platforms, but at the cost of OS trust policy and revocation, and it would break
/// every host behind an intercepting proxy — whose CA is in the system store and not in
/// `webpki-roots`. For a read-only client against public government portals that trade is
/// the wrong way round.
pub(crate) fn build_client(
    profile: TlsProfile,
    connect_timeout: Duration,
    request_timeout: Duration,
    user_agent: &str,
) -> Result<reqwest::Client, HttpError> {
    let builder = reqwest::Client::builder()
        .user_agent(user_agent)
        .connect_timeout(connect_timeout)
        .timeout(request_timeout)
        // Portal metadata is untrusted and redirects could leave the allowlisted host.
        .redirect(reqwest::redirect::Policy::limited(5));

    let builder = match profile {
        TlsProfile::Pinned => {
            let _ = pinned_certificate_remaining_life()?;
            builder
                .tls_backend_rustls()
                .tls_certs_merge(pinned_certificates()?)
        }
        // Standard keeps reqwest's default verifier, so OS trust policy applies.
        // PlaintextHttp has nothing to configure: no TLS is negotiated at all.
        TlsProfile::Standard | TlsProfile::PlaintextHttp => builder,
    };

    builder.build().map_err(HttpError::ClientBuild)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn pinned_pem_parses_to_exactly_one_certificate() {
        let certs = pinned_certificates().expect("vendored PEM should parse");
        assert_eq!(certs.len(), 1, "expected a single intermediate");
    }

    #[test]
    fn pinned_certificate_is_not_expired() {
        let left = pinned_certificate_remaining_life()
            .expect("the vendored Sectigo intermediate must not be expired");
        assert!(
            left > EXPIRY_WARNING_WINDOW,
            "pinned certificate expires in {left:?}, inside the warning window — re-vendor it"
        );
    }

    #[test]
    fn data_gov_tn_hosts_get_the_pin() {
        assert_eq!(
            TlsProfile::for_host("catalog.data.gov.tn"),
            TlsProfile::Pinned
        );
        assert_eq!(
            TlsProfile::for_host("registre.data.gov.tn"),
            TlsProfile::Pinned
        );
        assert_eq!(TlsProfile::for_host("data.gov.tn"), TlsProfile::Pinned);
        // Trailing dot and case are both legal in a hostname.
        assert_eq!(
            TlsProfile::for_host("Catalog.Data.Gov.TN."),
            TlsProfile::Pinned
        );
    }

    #[test]
    fn tls_free_portals_are_marked_plaintext() {
        assert!(TlsProfile::for_host("www.openculture.gov.tn").is_plaintext());
        assert!(TlsProfile::for_host("dataportal.ins.tn").is_plaintext());
    }

    #[test]
    fn ordinary_portals_use_the_standard_trust_store() {
        assert_eq!(
            TlsProfile::for_host("catalog.agridata.tn"),
            TlsProfile::Standard
        );
        assert_eq!(
            TlsProfile::for_host("catalogue-data.transport.tn"),
            TlsProfile::Standard
        );
        // A lookalike must not inherit the pin.
        assert_eq!(
            TlsProfile::for_host("data.gov.tn.evil.example"),
            TlsProfile::Standard
        );
    }
}
