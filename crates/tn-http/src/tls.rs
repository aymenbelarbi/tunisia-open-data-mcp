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

/// The vendored TunTrust intermediate, with its provenance in the file header.
const TUNTRUST_SERVICES_CA_PEM: &[u8] = include_bytes!("../assets/tuntrust-services-ca.pem");

/// The constraint set this client evaluates for the TunTrust anchor.
///
/// # What these bytes are
///
/// The certificate's own Name Constraints extension, with exactly one
/// `GeneralSubtree` removed. Its extension decodes to:
///
/// ```text
/// 30 4D                                     NameConstraints ::= SEQUENCE
///    A0 19                                    permittedSubtrees [0]
///       30 04 82 02 74 6E                       dNSName "tn"          <-- kept
///       30 11 A4 0F 30 0D 31 0B 30 09 …         directoryName C=TN    <-- DROPPED
///    A1 30                                    excludedSubtrees [1]
///       30 0A 87 08 00×8                        iPAddress 0.0.0.0/0   <-- kept
///       30 22 87 20 00×32                       iPAddress ::/0        <-- kept
/// ```
///
/// The constant below is that, minus the nine-teen-byte `directoryName`
/// subtree, and minus the outer `SEQUENCE` header — rustls takes the *contents*.
/// `the_vendored_constraints_are_the_certificates_own_minus_one_subtree` compares
/// it byte for byte against the extension actually in the file, so it cannot
/// drift into something more permissive by hand.
///
/// # What dropping that subtree gives up
///
/// `directoryName C=TN` constrains the **subject DN** of anything this CA
/// issues to carry `C = TN`. Dropping it means a certificate from this CA with,
/// say, `C = FR` in its subject would now be accepted where the CA said it
/// should not be.
///
/// That is a real reduction and it is worth being exact about how small it is:
///
/// - The `DNS:tn` subtree is **kept and enforced**, so the anchor still cannot
///   vouch for any name outside `.tn`.
///   `the_anchor_cannot_vouch_for_a_name_outside_tn` proves it by verifying the
///   same chain against a constraint set permitting only `.xx`, and watching it
///   fail.
/// - The IP exclusions are **kept**, so an IP-address SAN is still refused.
/// - The anchor is used **only** for the hosts [`TlsProfile::for_host`] routes
///   to [`TlsProfile::TunTrust`] — four as of 2026-12-28 — and for those it is
///   the only anchor trusted: `build_client` does not merge it into the
///   platform store, it replaces it. Every other host keeps the ordinary store,
///   and `ordinary_portals_use_the_standard_trust_store` holds that line
///   against lookalikes.
/// - Ordinary hostname verification is untouched.
///   `the_anchor_does_not_vouch_for_a_different_host` covers it.
///
/// The alternative was leaving national data portals permanently unreachable
/// over a subtree constraining a country code that is already implied by the
/// DNS subtree we do enforce.
///
/// # Assembled, not typed out
///
/// Because typing it out got it wrong: the first draft of this constant had
/// thirty-six zero bytes where the IPv6 subtree needs thirty-two, and rustls
/// answered `BadEncoding` — a message that says nothing about which of
/// fifty-eight hand-typed bytes is the problem. Assembling it makes every
/// length follow from its part instead of from counting commas.
///
/// `indexing_slicing` is allowed here and nowhere near here. This body runs at
/// compile time: an index past the end of `out` is a build failure, not a
/// panic in a running server, and that is exactly the property being relied on
/// — if the arithmetic is wrong the crate does not compile.
#[allow(clippy::indexing_slicing)]
pub const TUNTRUST_NAME_CONSTRAINTS: &[u8] = &{
    // GeneralSubtree ::= SEQUENCE { base GeneralName }
    const DNS_TN: [u8; 6] = [0x30, 0x04, 0x82, 0x02, b't', b'n'];
    // iPAddress constraints are address ++ mask: 4+4 for v4, 16+16 for v6.
    const IPV4_ANY: [u8; 12] = [0x30, 0x0A, 0x87, 0x08, 0, 0, 0, 0, 0, 0, 0, 0];
    const IPV6_ANY: [u8; 36] = [
        0x30, 0x22, 0x87, 0x20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];

    let mut out = [0u8; 2 + DNS_TN.len() + 2 + IPV4_ANY.len() + IPV6_ANY.len()];
    let mut at = 0;
    // permittedSubtrees [0]
    out[at] = 0xA0;
    out[at + 1] = DNS_TN.len() as u8;
    at += 2;
    let mut i = 0;
    while i < DNS_TN.len() {
        out[at + i] = DNS_TN[i];
        i += 1;
    }
    at += DNS_TN.len();
    // excludedSubtrees [1]
    out[at] = 0xA1;
    out[at + 1] = (IPV4_ANY.len() + IPV6_ANY.len()) as u8;
    at += 2;
    i = 0;
    while i < IPV4_ANY.len() {
        out[at + i] = IPV4_ANY[i];
        i += 1;
    }
    at += IPV4_ANY.len();
    i = 0;
    while i < IPV6_ANY.len() {
        out[at + i] = IPV6_ANY[i];
        i += 1;
    }
    out
};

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
    /// HTTPS anchored **only** at the vendored TunTrust Services CA.
    ///
    /// For the hosts whose chains are complete and correct but carry a
    /// `directoryName` name constraint rustls-webpki refuses to evaluate:
    /// `catalog.agridata.tn`, `catalogue-data.transport.tn`,
    /// `www.marchespublics.gov.tn` and `www.finances.gov.tn`. TunTrust is Tunisia's national CA, so expect
    /// this set to keep growing as more download hosts are exercised. See
    /// [`TUNTRUST_NAME_CONSTRAINTS`] for what is and is not enforced, and
    /// `assets/tuntrust-services-ca.pem` for why merging an extra root — the fix
    /// that works for [`Self::Pinned`] — cannot work here.
    ///
    /// Narrower than [`Self::Standard`], not wider: for these hosts nothing but
    /// this one CA is trusted.
    TunTrust,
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
        // `opendata.interieur.gov.tn` is here for the same reason and with the
        // same certificate authority as the `data.gov.tn` hosts: its leaf
        // (`CN=*.interieur.gov.tn`) is issued by Sectigo Public Server
        // Authentication CA DV R36 and the server does not send it. Measured
        // 2026-08-15 — on `Standard` the client gets `UnknownIssuer`, on
        // `Pinned` the listing page returns 51,946 bytes. The intermediate was
        // already vendored; only this mapping was missing, and the portal had
        // been recorded as needing a crawler nobody could reach.
        if host == "data.gov.tn"
            || host.ends_with(".data.gov.tn")
            || host == "interieur.gov.tn"
            || host.ends_with(".interieur.gov.tn")
        {
            Self::Pinned
        } else if host == "agridata.tn"
            || host.ends_with(".agridata.tn")
            || host == "transport.tn"
            || host.ends_with(".transport.tn")
            // `www.marchespublics.gov.tn` is a resource-download host rather
            // than a portal API, which is the only reason it took longer to
            // find: nothing pointed a verifying client at it until
            // `live_resource_host_tls.rs` did, and it failed immediately.
            //
            // Its chain is the same one as agridata's — leaf `CN =
            // www.marchespublics.gov.tn`, `O = PRESIDENCE DU GOUVERNEMENT`,
            // issued by `TunTrust Services CA` under `TunTrust Root CA`, whose
            // critical name-constraints extension carries a `directoryName`
            // subtree rustls-webpki will not evaluate. Confirmed against the
            // peer's own certificate with `openssl s_client` before changing
            // anything, per the rule at the top of `tests/live_tls.rs`.
            //
            // Exact hosts, not a `.gov.tn` suffix: every other government host
            // here verifies through the ordinary trust store, and a suffix rule
            // would hand this narrow anchor to all of them.
            || host == "marchespublics.gov.tn"
            || host == "www.marchespublics.gov.tn"
            // The finance ministry, exactly one name for the same reason. Measured
            // 2026-12-28: the ordinary store refuses its chain and this anchor accepts it.
            // The chain is recorded in `fixtures/tls/finances-chain-2026-12-28.pem`, and
            // `tests/tuntrust_chain.rs` reproduces both answers without a network.
            || host == "www.finances.gov.tn"
        {
            Self::TunTrust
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

/// The single trust anchor used by every host on the TunTrust chain.
///
/// Four of them as of 2026-12-28: `catalog.agridata.tn`,
/// `catalogue-data.transport.tn`, `www.marchespublics.gov.tn` and
/// `www.finances.gov.tn`. The count has grown twice already and will again — TunTrust is Tunisia's national CA, so
/// treat it as "whichever hosts `for_host` routes here" rather than a fixed
/// pair.
///
/// Built rather than parsed: [`rustls::RootCertStore::add`] would read the
/// constraints straight out of the certificate, which is the behaviour that
/// makes those hosts unreachable. The subject and public key come from the
/// vendored certificate — nothing about the key is invented — and only the
/// constraint set is supplied separately.
pub(crate) fn tuntrust_anchor() -> Result<rustls_pki_types::TrustAnchor<'static>, HttpError> {
    let der = CertificateDer::pem_slice_iter(TUNTRUST_SERVICES_CA_PEM)
        .next()
        .ok_or_else(|| {
            HttpError::PinnedCertificate(
                "the vendored TunTrust PEM contained no certificate".to_owned(),
            )
        })?
        .map_err(|e| {
            HttpError::PinnedCertificate(format!("the vendored TunTrust PEM did not parse: {e}"))
        })?;

    let mut store = rustls::RootCertStore::empty();
    store.add(der).map_err(|e| {
        HttpError::PinnedCertificate(format!(
            "the vendored TunTrust certificate is unusable: {e}"
        ))
    })?;
    let extracted = store.roots.first().ok_or_else(|| {
        HttpError::PinnedCertificate(
            "the vendored TunTrust certificate yielded no anchor".to_owned(),
        )
    })?;

    Ok(rustls_pki_types::TrustAnchor {
        subject: extracted.subject.clone(),
        subject_public_key_info: extracted.subject_public_key_info.clone(),
        name_constraints: Some(rustls_pki_types::Der::from_slice(TUNTRUST_NAME_CONSTRAINTS)),
    })
}

/// Whether reaching this URL would move the exchange into the clear.
///
/// **The one place that decides**, called from both sides: the plaintext gate in
/// `client.rs`, on the URL a caller supplied, and the redirect policy below, on a hop the
/// portal chose. Those are the same question, and a redirect gets no more latitude than a
/// caller — so they are not two rules that must be kept in step, they are one function.
///
/// For a host the family knows, the per-host table decides; for anything else the profile
/// this client was built with does. That fallback is not a loophole: production
/// allowlists are built from those same lists, so it is unreachable with any of them, and
/// reaching it means a caller deliberately supplied a narrower allowlist of their own —
/// which is what [`crate::HostAllowlist::from_hosts`] is for, and what the loopback tests
/// in `tests/redirect_allowlist.rs` use.
///
/// A free function rather than a closure body because `reqwest::redirect::Attempt` cannot
/// be constructed outside `reqwest` — so the policy cannot be called from a test, and the
/// decision inside it would otherwise be reachable only by serving TLS on loopback. This
/// is the part worth checking against the real host table, and it is checked below.
pub(crate) fn would_downgrade(
    scheme: &str,
    host: &str,
    client_profile: TlsProfile,
    allowlist: &crate::HostAllowlist,
) -> bool {
    // A host recorded as serving no HTTPS is asked over HTTPS first and then without it,
    // which the client decides (`client.rs`, `ask_the_site`).
    if scheme != "http" || allowlist.is_plain(host) {
        return false;
    }
    // Spelled as the allowlist spells it. A redirect to `http://catalog.data.gov.tn./`
    // passed the allowlist, which ignores a trailing dot, and then missed this table, which
    // did not: the family's own pinned host was treated as an unknown one and followed into
    // the clear (M10 review).
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let host = host.as_str();
    let known = crate::allowlist::every_host().any(|name| name == host);
    if known {
        !TlsProfile::for_host(host).is_plaintext()
    } else {
        !client_profile.is_plaintext()
    }
}

/// Whether a redirect hop moves the exchange into the clear.
///
/// Two ways. The hop's own host may serve TLS ([`would_downgrade`]); or the exchange was
/// encrypted and the hop is not, whatever the host. The second is new: a hop from an HTTPS
/// family host to `http://www.openculture.gov.tn/…` was followed, because openculture may
/// be reached in plaintext — and the result was caveated for the HTTPS host the caller
/// asked, so it said nothing of the plaintext leg (M10 review). A chain that started
/// encrypted stays encrypted; a plaintext host is reached in plaintext only when it is
/// asked for directly, which is what the caveat describes.
///
/// It also makes `TN_REFUSE_PLAINTEXT=1` whole on hops without a rule of its own: under it,
/// every request starts as HTTPS, so every plaintext hop is a step down from HTTPS.
pub(crate) fn hop_downgrades(
    from_scheme: Option<&str>,
    scheme: &str,
    host: &str,
    client_profile: TlsProfile,
    allowlist: &crate::HostAllowlist,
) -> bool {
    (from_scheme == Some("https") && scheme == "http")
        || would_downgrade(scheme, host, client_profile, allowlist)
}

/// How many redirects to follow before giving up, unchanged from `Policy::limited(5)`.
///
/// The count was never the weak part; see `build_client`.
const MAX_REDIRECTS: usize = 5;

/// A rustls config trusting the TunTrust anchor and nothing else.
fn tuntrust_client_config() -> Result<rustls::ClientConfig, HttpError> {
    let roots = rustls::RootCertStore {
        roots: vec![tuntrust_anchor()?],
    };
    Ok(
        rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(|e| {
            HttpError::PinnedCertificate(format!("rustls rejected the protocol set: {e}"))
        })?
        .with_root_certificates(roots)
        .with_no_client_auth(),
    )
}

/// Check the pinned certificate has not expired, and how close it is.
///
/// Returns the remaining lifetime. Callers should log a warning when it drops below
/// `EXPIRY_WARNING_WINDOW`; an expired pin is a hard error with an actionable message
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

/// The proxy variables that are set to something, by name: the ones reqwest reads when
/// the client is built (`HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, each in both cases).
/// `lookup` gives a variable's value. Values are never returned: a proxy URL may hold
/// credentials.
fn proxy_variables_set(lookup: impl Fn(&str) -> Option<String>) -> Vec<&'static str> {
    [
        "HTTP_PROXY",
        "http_proxy",
        "HTTPS_PROXY",
        "https_proxy",
        "ALL_PROXY",
        "all_proxy",
    ]
    .into_iter()
    .filter(|name| lookup(name).is_some_and(|value| !value.trim().is_empty()))
    .collect()
}

/// Say once per process that a proxy variable is in effect, and what that does to the
/// address check (#287).
///
/// With a proxy the proxy resolves the portal's name, so `PublicOnly` is not consulted
/// (`tests/proxy_bypass.rs` shows it). The allowlist still applies to every name and
/// redirect hop; filtering the addresses behind it is the proxy's to do.
fn warn_if_a_proxy_is_in_effect() {
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| {
        let set = proxy_variables_set(|name| std::env::var(name).ok());
        if !set.is_empty() {
            tracing::warn!(
                variables = %set.join(", "),
                "an HTTP proxy is configured for portal requests: the proxy resolves the portals' \
                 names, so this process's check that a portal name does not resolve to a \
                 loopback, private or other non-public address does not run; the proxy must \
                 filter egress by address"
            );
        }
    });
}

/// Build a `reqwest` client for the given profile.
///
/// # Two of the three HTTPS profiles use the platform verifier
///
/// Worth stating precisely, because it is easy to assume otherwise and two earlier
/// versions of this comment did. The first got the mechanism wrong; the second was
/// headed *"Both HTTPS profiles"* and stayed that way after [`TlsProfile::TunTrust`] was
/// added, so it undercounted the profiles **and** described the one it had left out as
/// doing the opposite of what it does.
///
/// [`TlsProfile::Pinned`] and [`TlsProfile::Standard`] go through reqwest. Reading
/// reqwest 0.13.4's `ClientBuilder::build`, the verifier there is chosen by
/// `tls_certs_only`, **not** by `tls_backend_rustls`:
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
/// [`TlsProfile::TunTrust`] does **not** use the platform verifier. It supplies a
/// hand-built [`rustls::ClientConfig`] whose root store holds one anchor, verified by
/// rustls' ordinary webpki verifier — narrower than the platform store, not wider, and
/// the reason is in [`tuntrust_client_config`].
///
/// # One cryptographic provider, for every profile
///
/// Every profile verifies with **aws-lc-rs**: [`TlsProfile::Pinned`] and
/// [`TlsProfile::Standard`] through reqwest's rustls backend, and
/// [`TlsProfile::TunTrust`] because [`tuntrust_client_config`] names it in
/// `builder_with_provider`.
///
/// Until 2026-12-07 the TunTrust profile used **ring**: the workspace asked for `rustls`
/// with the `ring` feature while reqwest's resolved to aws-lc-rs, so both providers shipped
/// in every binary and which one verified a handshake depended on the host. rustls 0.23.48
/// deprecated `ring::default_provider` (it offers no post-quantum key exchange), and the
/// split had only ever been an accident of feature resolution, so the workspace now asks for
/// aws-lc-rs and `ring` is no longer compiled. One provider means one set of advisories to
/// read, and no cipher-suite difference between agridata and data.gov.tn.
///
/// The provider is still named explicitly rather than left to `ClientConfig::builder()`,
/// which panics unless exactly one provider feature is enabled or one has been installed
/// process-wide. A dependency enabling `ring` again would make that ambiguous, and naming
/// the provider keeps this code independent of link order.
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
    allowlist: &crate::HostAllowlist,
) -> Result<reqwest::Client, HttpError> {
    // Every hop is checked, not just the first.
    //
    // This used to be `Policy::limited(5)` under a comment reading *"Portal metadata is
    // untrusted and redirects could leave the allowlisted host"* — which names the threat
    // exactly and then caps the hop *count* and nothing else. The allowlist was consulted
    // once, on the URL a caller supplied; the redirect chain is chosen by the portal, and
    // portal responses are the untrusted input this whole crate is built around.
    //
    // What that allowed: any portal able to answer with a 302 — and one of them,
    // `catalog.industrie.gov.tn`, is *recorded in this repository* as redirecting every
    // URL — could send the client to loopback, to a private range, or to a cloud
    // metadata endpoint, and the body came back to the model as portal data. The reach
    // was the resource-download path, where the URL comes from portal metadata to begin
    // with.
    //
    // Refusing inside the policy rather than checking the final URL afterwards is the
    // point: by the time a response exists the request has already been sent, and for
    // SSRF the request *is* the damage.
    let redirect_allowlist = allowlist.clone();
    let redirect_profile = profile;
    let redirect = reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= MAX_REDIRECTS {
            // An error, not `stop()`: stopping hands back the last 3xx response, which the
            // caller would then read as the resource (#210).
            let host = attempt
                .previous()
                .last()
                .and_then(|u| u.host_str().map(str::to_owned))
                .unwrap_or_else(|| "the request".to_owned());
            return attempt.error(HttpError::TooManyRedirects {
                host,
                limit: MAX_REDIRECTS,
            });
        }
        // Two questions, because the host is only half of it. A redirect from
        // `https://catalog.data.gov.tn/…` to `http://catalog.data.gov.tn/…` stays on the
        // allowlist and still moves the exchange into the clear — and the
        // `PlaintextNotPermitted` gate in `client.rs` sees only the URL the caller
        // supplied, so it never runs on a hop. The first version of this policy checked
        // the host alone and let that through.
        let checked = redirect_allowlist.check(attempt.url());
        let downgraded = hop_downgrades(
            attempt.previous().last().map(url::Url::scheme),
            attempt.url().scheme(),
            attempt.url().host_str().unwrap_or_default(),
            redirect_profile,
            &redirect_allowlist,
        );
        if checked.is_ok() && !downgraded {
            return attempt.follow();
        }
        // A hop to a family host on another port is refused for its port, and said so: it
        // is not a host outside the family, which is what the model would otherwise be
        // told (M10 review).
        if let Err(refusal @ HttpError::PortNotAllowed { .. }) = checked {
            return attempt.error(refusal);
        }
        // Read both hosts out before consuming `attempt`.
        let from = attempt
            .previous()
            .last()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_else(|| "the request".to_owned());
        // With the port when the hop names one, so a redirect refused for its port does
        // not read as a refusal of a host that is on the list.
        let to = match (attempt.url().host_str(), attempt.url().port()) {
            (Some(host), Some(port)) => format!("{host}:{port}"),
            (Some(host), None) => host.to_owned(),
            (None, _) => "<no host>".to_owned(),
        };
        if downgraded {
            return attempt.error(HttpError::RedirectDowngradedToPlaintext { from, to });
        }
        attempt.error(HttpError::RedirectedOffAllowlist { from, to })
    });

    warn_if_a_proxy_is_in_effect();
    let builder = reqwest::Client::builder()
        .user_agent(user_agent)
        .connect_timeout(connect_timeout)
        .timeout(request_timeout)
        .redirect(redirect)
        // A name on the allowlist that resolves only to loopback, private or other
        // non-public addresses is not connected to (SEC-22). See `resolve.rs`.
        .dns_resolver(std::sync::Arc::new(
            crate::resolve::PublicOnly::for_allowlist(allowlist),
        ));

    let builder = match profile {
        TlsProfile::Pinned => {
            let _ = pinned_certificate_remaining_life()?;
            builder
                .tls_backend_rustls()
                .tls_certs_merge(pinned_certificates()?)
        }
        // A hand-built rustls config, because no reqwest certificate API can
        // express this: every one of them adds a root by parsing the whole
        // certificate, which is exactly how the unevaluable constraint gets in.
        // The anchor here carries the subject and public key from the vendored
        // certificate and the constraint set from `TUNTRUST_NAME_CONSTRAINTS`.
        //
        // Note what is *not* used: `dangerous()`, `with_custom_certificate_verifier`,
        // or any bypass. This is rustls' ordinary verifier doing its ordinary
        // job against a root store containing one anchor.
        TlsProfile::TunTrust => builder.use_preconfigured_tls(tuntrust_client_config()?),
        // Standard keeps reqwest's default verifier, so OS trust policy applies.
        // PlaintextHttp has nothing to configure: no TLS is negotiated at all.
        TlsProfile::Standard | TlsProfile::PlaintextHttp => builder,
    };

    builder.build().map_err(HttpError::ClientBuild)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn proxy_variables_are_named_when_set_to_something_and_never_valued() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        assert!(proxy_variables_set(env(&[])).is_empty());
        assert!(
            proxy_variables_set(env(&[("HTTPS_PROXY", "  "), ("NO_PROXY", "x")])).is_empty(),
            "an empty value is no proxy, and NO_PROXY is not one"
        );
        assert_eq!(
            proxy_variables_set(env(&[
                ("https_proxy", "http://user:secret@10.0.0.1:3128"),
                ("ALL_PROXY", "socks5://10.0.0.2:1080"),
            ])),
            ["https_proxy", "ALL_PROXY"]
        );
    }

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
    fn the_interior_ministry_gets_the_same_pin() {
        // Same certificate authority as the data.gov.tn hosts, same missing
        // intermediate, and it went unnoticed because nothing had tried: the
        // portal was recorded as needing a crawler and no crawler was built.
        for host in [
            "opendata.interieur.gov.tn",
            "interieur.gov.tn",
            "OPENDATA.INTERIEUR.GOV.TN.",
        ] {
            assert_eq!(TlsProfile::for_host(host), TlsProfile::Pinned, "{host}");
        }
        assert_eq!(
            TlsProfile::for_host("interieur.gov.tn.evil.example"),
            TlsProfile::Standard,
            "a lookalike must not inherit the pin"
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

    /// The TLS decision on record for every host this process may contact.
    ///
    /// # Why this is a table and not a default
    ///
    /// `for_host` ends in an `else` that hands back [`TlsProfile::Standard`],
    /// and twice now a host landing in that `else` by accident has produced a
    /// false statement about a government portal:
    ///
    /// - `catalog.agridata.tn` and `catalogue-data.transport.tn` were recorded
    ///   as *refusing the connection* for nine days. They were answering; this
    ///   client was rejecting their TunTrust chain.
    /// - `opendata.interieur.gov.tn` was recorded as needing "a crawler nobody
    ///   could reach". Its leaf is issued by the Sectigo intermediate already
    ///   vendored for `*.data.gov.tn`; only the mapping was missing.
    ///
    /// In both cases the code was silent, the default was wrong, and the
    /// project wrote down a portal's failure instead of its own. So `Standard`
    /// stays a perfectly good answer — it just has to be an answer somebody
    /// gave, which is what listing it here means.
    ///
    /// Note this records the *decision*, not that each was exercised live.
    /// `tests/live_tls.rs` covers four of these against the real portals; the
    /// rest are reasoned from a shared suffix or from the ordinary trust store
    /// being sufficient, and are marked accordingly.
    const TLS_DECISION: &[(&str, TlsProfile, &str)] = &[
        // --- API hosts -----------------------------------------------------
        ("catalog.data.gov.tn", TlsProfile::Pinned, "live"),
        (
            "registre.data.gov.tn",
            TlsProfile::Pinned,
            "suffix of data.gov.tn",
        ),
        (
            "opendata.interieur.gov.tn",
            TlsProfile::Pinned,
            "live 2026-08-15",
        ),
        ("catalog.agridata.tn", TlsProfile::TunTrust, "live"),
        (
            "catalogue-data.transport.tn",
            TlsProfile::TunTrust,
            "suffix of transport.tn; reached live by the 2026-08-15 characterisation",
        ),
        ("www.openculture.gov.tn", TlsProfile::PlaintextHttp, "live"),
        (
            "openculture.gov.tn",
            TlsProfile::PlaintextHttp,
            "alias of the above",
        ),
        ("dataportal.ins.tn", TlsProfile::PlaintextHttp, "live"),
        (
            "www.environnement.gov.tn",
            TlsProfile::Standard,
            "ordinary chain; characterised 2026-08-06 over HTTPS without incident",
        ),
        (
            "data.humdata.org",
            TlsProfile::Standard,
            "ordinary chain; read by the live suite of tn-ckan-server, 2027-01-01",
        ),
        // --- Resource-download hosts ---------------------------------------
        (
            "s3.us-east-1.amazonaws.com",
            TlsProfile::Standard,
            "ordinary chain; read by the live suite of tn-ckan-server, 2027-01-01",
        ),
        (
            "firms.modaps.eosdis.nasa.gov",
            TlsProfile::Standard,
            "ordinary chain; read by the live suite of tn-ckan-server, 2027-01-01",
        ),
        (
            "hot.storage.heigit.org",
            TlsProfile::Standard,
            "ordinary chain; read by the live suite of tn-ckan-server, 2027-01-01",
        ),
        (
            "data.transport.tn",
            TlsProfile::TunTrust,
            "suffix of transport.tn",
        ),
        (
            "s3-data.transport.tn",
            TlsProfile::TunTrust,
            "suffix of transport.tn",
        ),
        (
            "www.commune-metouia.gov.tn",
            TlsProfile::Standard,
            "ordinary chain, not yet exercised",
        ),
        (
            "www.commune-jendouba.gov.tn",
            TlsProfile::Standard,
            "ordinary chain, not yet exercised",
        ),
        (
            "www.marchespublics.gov.tn",
            TlsProfile::TunTrust,
            "live 2026-08-16: rejected under Standard, issuer confirmed as TunTrust Services CA",
        ),
        // --- Publishers of files -------------------------------------------
        (
            "www.finances.gov.tn",
            TlsProfile::TunTrust,
            "live 2026-12-28: rejected under Standard; chain recorded in \
             fixtures/tls/finances-chain-2026-12-28.pem",
        ),
        (
            "www.energiemines.gov.tn",
            TlsProfile::Standard,
            "live 2026-12-28: the server sends its whole Sectigo chain",
        ),
        (
            "www.onagri.nat.tn",
            TlsProfile::Standard,
            "live 2026-12-28: Let's Encrypt, ordinary chain",
        ),
        (
            "www.bct.gov.tn",
            TlsProfile::Standard,
            "live 2027-01-01, from Tunis and from abroad: DigiCert's GeoTrust chain, sent whole",
        ),
        (
            "www.ins.tn",
            TlsProfile::Standard,
            "live 2027-01-01 from Tunis: Sectigo, ordinary chain",
        ),
        (
            "ec.europa.eu",
            TlsProfile::Standard,
            "live 2027-01-01: ordinary chain",
        ),
        (
            "comtradeapi.un.org",
            TlsProfile::Standard,
            "live 2027-01-01: ordinary chain",
        ),
        (
            "www.watchwater.tn",
            TlsProfile::Standard,
            "live 2027-01-01, from Tunis and from abroad: Let's Encrypt, ordinary chain",
        ),
        // --- Map services and catalogues of places ------------------------
        (
            "services-eu1.arcgis.com",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "services5.arcgis.com",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "earthquake.usgs.gov",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "geo.vliz.be",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "ggis.un-igrac.org",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "services.seismofaults.eu",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "maps.effis.emergency.copernicus.eu",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        // --- Grids --------------------------------------------------------
        (
            "copernicus-dem-30m.s3.eu-central-1.amazonaws.com",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "deafrica-input-datasets.s3.af-south-1.amazonaws.com",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "deafrica-services.s3.af-south-1.amazonaws.com",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "opentopography.s3.sdsc.edu",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "esa-worldcover.s3.eu-central-1.amazonaws.com",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "io-10m-annual-lulc.s3.amazonaws.com",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "isdasoil.s3.amazonaws.com",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "storage.googleapis.com",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "s3.waw4-1.cloudferro.com",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "cdn.proj.org",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "dmsdata.cr.usgs.gov",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "data.worldpop.org",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "rest.emodnet-bathymetry.eu",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
        (
            "gis.ngdc.noaa.gov",
            TlsProfile::Standard,
            "live 2027-01-02: ordinary chain",
        ),
    ];

    #[test]
    fn every_allowlisted_host_has_a_tls_decision_on_record() {
        for host in crate::allowlist::every_host() {
            let Some((_, expected, _)) = TLS_DECISION.iter().find(|(h, _, _)| *h == host) else {
                panic!(
                    "{host} is in the allowlist with no TLS decision on record. Add it to \
                     TLS_DECISION with the profile it should get and how you know. \
                     `Standard` is a fine answer; defaulting into it silently is not — \
                     that is how agridata spent nine days recorded as refusing us."
                );
            };
            assert_eq!(
                TlsProfile::for_host(host),
                *expected,
                "{host} resolves to a different profile than the one on record"
            );
        }
    }

    #[test]
    fn the_tls_decision_table_has_no_entries_for_hosts_we_never_contact() {
        // The other direction, so the table cannot accumulate hosts that were
        // removed from the allowlist and now read as current knowledge.
        for (host, _, why) in TLS_DECISION {
            assert!(
                crate::allowlist::every_host().any(|known| known == *host),
                "{host} has a TLS decision but is not allowlisted — delete the entry"
            );
            assert!(!why.is_empty(), "{host} records no basis for its profile");
        }
    }

    #[test]
    fn ordinary_portals_use_the_standard_trust_store() {
        // A lookalike must not inherit any of the special profiles.
        for lookalike in [
            "data.gov.tn.evil.example",
            "agridata.tn.evil.example",
            "transport.tn.evil.example",
            "notagridata.tn",
            // `marchespublics.gov.tn` is matched exactly rather than by
            // suffix, so these must not inherit its narrow anchor — and
            // neither must the rest of `.gov.tn`, which verifies normally.
            "marchespublics.gov.tn.evil.example",
            "notmarchespublics.gov.tn",
            "www.environnement.gov.tn",
            // Matched exactly too, for the same reason.
            "www.finances.gov.tn.evil.example",
            "notfinances.gov.tn",
            "douane.finances.gov.tn",
        ] {
            assert_eq!(
                TlsProfile::for_host(lookalike),
                TlsProfile::Standard,
                "`{lookalike}` must not be given a vendored anchor"
            );
        }
    }

    #[test]
    fn every_tuntrust_chained_host_gets_the_tuntrust_anchor() {
        for host in [
            "catalog.agridata.tn",
            "agridata.tn",
            "catalogue-data.transport.tn",
            "transport.tn",
            "CATALOG.AGRIDATA.TN.",
            // Found 2026-08-16 by `live_resource_host_tls.rs`, which pointed a
            // verifying client at the download hosts for the first time. It is
            // a resource host rather than a portal API, which is why it went
            // unnoticed while the two portals got nine days of attention.
            "www.marchespublics.gov.tn",
            "www.finances.gov.tn",
            "WWW.FINANCES.GOV.TN.",
            "marchespublics.gov.tn",
            "WWW.MARCHESPUBLICS.GOV.TN.",
        ] {
            assert_eq!(
                TlsProfile::for_host(host),
                TlsProfile::TunTrust,
                "`{host}` chains through TunTrust Services CA"
            );
        }
    }

    #[test]
    fn the_tuntrust_anchor_carries_our_constraints_and_the_certificates_key() {
        // The anchor is hand-assembled, and the thing that must not happen is
        // the key coming from anywhere but the vendored certificate.
        let anchor = tuntrust_anchor().expect("the vendored certificate must yield an anchor");
        assert_eq!(
            anchor.name_constraints.as_deref(),
            Some(TUNTRUST_NAME_CONSTRAINTS),
            "the anchor must carry the constraint set, not the certificate's own"
        );

        let der = CertificateDer::pem_slice_iter(TUNTRUST_SERVICES_CA_PEM)
            .next()
            .expect("one certificate")
            .expect("it parses");
        let mut store = rustls::RootCertStore::empty();
        store.add(der).expect("adds");
        let straight_from_the_certificate = store.roots.first().expect("one anchor");
        assert_eq!(
            anchor.subject_public_key_info, straight_from_the_certificate.subject_public_key_info,
            "the anchor's key must be the vendored certificate's, unmodified"
        );
        assert_eq!(anchor.subject, straight_from_the_certificate.subject);
    }

    /// The redirect downgrade rule, against the real host table.
    ///
    /// Checked here rather than over a socket because the hosts that matter are the ones
    /// the family knows, and none of them can be served from a loopback listener. The
    /// allowlist half of the same policy *is* driven end to end, in
    /// `tests/redirect_allowlist.rs`.
    #[test]
    fn a_redirect_into_plaintext_is_a_downgrade_for_every_tls_host() {
        let family = crate::HostAllowlist::portal_family();
        // The three profiles that mean "this host serves TLS", one host each.
        for host in [
            "catalog.data.gov.tn",      // Pinned
            "catalog.agridata.tn",      // TunTrust
            "www.environnement.gov.tn", // Standard
            // A publisher of files is known to this rule too, though it is on another list.
            "www.finances.gov.tn",
            "www.energiemines.gov.tn",
            "www.onagri.nat.tn",
            "www.bct.gov.tn",
            "www.ins.tn",
            "ec.europa.eu",
            "comtradeapi.un.org",
            "www.watchwater.tn",
        ] {
            assert!(
                would_downgrade("http", host, TlsProfile::Standard, &family),
                "{host} serves TLS; a redirect to http:// is a downgrade"
            );
            // And the client's own profile must not be able to excuse it — this is the
            // exact confusion the plaintext gate had, where a PlaintextHttp client was
            // permitted to reach every family host in the clear.
            assert!(
                would_downgrade("http", host, TlsProfile::PlaintextHttp, &family),
                "{host} serves TLS, and a plaintext client must not make that acceptable"
            );
            assert!(
                !would_downgrade("https", host, TlsProfile::Standard, &family),
                "{host} over https is not a downgrade"
            );
        }

        // The two hosts that genuinely serve no TLS must stay reachable.
        for host in ["www.openculture.gov.tn", "dataportal.ins.tn"] {
            assert!(
                !would_downgrade("http", host, TlsProfile::Standard, &family),
                "{host} serves no TLS at all; refusing it takes the portal offline"
            );
        }
    }

    #[test]
    fn a_tuntrust_client_builds() {
        // It has more moving parts than the other profiles — a hand-built root
        // store and an explicit provider — and a failure here would surface as
        // every agridata call erroring at construction.
        build_client(
            TlsProfile::TunTrust,
            Duration::from_secs(5),
            Duration::from_secs(5),
            "test",
            &crate::HostAllowlist::portal_family(),
        )
        .expect("the TunTrust client must build");
    }

    /// M10 review: the allowlist ignores a trailing dot and case, so the downgrade check must
    /// too, or a redirect to `http://catalog.data.gov.tn./` passes the one and misses the
    /// other.
    #[test]
    fn a_redirect_to_a_tls_hosts_dotted_name_is_still_a_downgrade() {
        let family = crate::HostAllowlist::portal_family();
        // A plaintext client following a hop to a TLS host's dotted or capitalised name.
        for spelled in [
            "catalog.data.gov.tn.",
            "CATALOG.data.gov.TN",
            "catalog.data.gov.tn..",
        ] {
            assert!(
                hop_downgrades(
                    Some("http"),
                    "http",
                    spelled,
                    TlsProfile::PlaintextHttp,
                    &family
                ),
                "{spelled}"
            );
        }
        // And the two plaintext hosts stay reachable however they are spelled.
        assert!(!would_downgrade(
            "http",
            "WWW.openculture.gov.tn.",
            TlsProfile::PlaintextHttp,
            &family
        ));
    }

    /// M10 review: a chain that started encrypted never steps down, even onto a host that
    /// may be reached in plaintext; a plaintext host asked for directly still is.
    #[test]
    fn an_encrypted_chain_never_steps_down_to_plaintext() {
        let family = crate::HostAllowlist::portal_family();
        for host in ["www.openculture.gov.tn", "dataportal.ins.tn"] {
            assert!(
                hop_downgrades(Some("https"), "http", host, TlsProfile::Pinned, &family),
                "{host} from HTTPS"
            );
            assert!(
                !hop_downgrades(
                    Some("http"),
                    "http",
                    host,
                    TlsProfile::PlaintextHttp,
                    &family
                ),
                "{host} from plaintext"
            );
        }
        assert!(hop_downgrades(
            Some("http"),
            "http",
            "catalog.data.gov.tn",
            TlsProfile::PlaintextHttp,
            &family
        ));
        assert!(!hop_downgrades(
            Some("https"),
            "https",
            "catalog.data.gov.tn",
            TlsProfile::Pinned,
            &family
        ));
    }
}
