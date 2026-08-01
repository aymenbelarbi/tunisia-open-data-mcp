//! Shared HTTP transport: TLS, retries and rate limiting.
//!
//! # The pinned intermediate
//!
//! `*.data.gov.tn` presents a certificate chain that cannot be built. The leaf
//! is issued by `Sectigo Public Server Authentication CA DV R36`, but the
//! server sends the unrelated legacy `Sectigo RSA Domain Validation Secure
//! Server CA`. Browsers recover by following the leaf's Authority Information
//! Access extension; **rustls does not implement AIA fetching**, so the correct
//! intermediate is vendored and added as an extra trust anchor.
//!
//! Certificate verification is never disabled. CI fails the build if
//! `danger_accept_invalid_certs` appears anywhere in the tree.
//!
//! # Retries are mandatory
//!
//! Measured upstream behaviour, not hypothetical:
//!
//! - `registre.data.gov.tn` returned 502 on ~10 consecutive attempts.
//! - `opendata.interieur.gov.tn` round-robins three IPs and resets TCP
//!   connections. It also rejects `HEAD`, so probes must use `GET`.
//! - `dataportal.ins.tn` returned a transient DNS failure that succeeded on
//!   immediate retry.
//!
//! A client without backoff reports these portals as down when they are merely
//! flaky.
//!
//! # Plaintext portals
//!
//! `www.openculture.gov.tn` and `dataportal.ins.tn` serve no HTTPS at all —
//! port 443 resets. Plain HTTP is supported for those specific hosts, but the
//! downgrade is explicit in configuration and logs, never silent.
