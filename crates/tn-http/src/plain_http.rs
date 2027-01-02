//! Sites that serve no HTTPS, and how one of them is read.
//!
//! On 2027-01-01, 41 of the 90 Tunisian public sites that answered a probe in Tunis served only
//! plain HTTP: nothing listened on port 443 (`docs/07-reference/GEO-RECON-2027-01.md`). They
//! may be read on four conditions (ADR-0037): the site's name is on a list, every answer says
//! that the connection was not encrypted, no figure is called confirmed on that reading alone,
//! and the site is read over HTTPS from the day it serves it.
//!
//! [`PLAIN_HTTP_HOSTS`] is the list. What the client does with a host on it:
//!
//! 1. It asks over HTTPS, on every request, whichever scheme the address names.
//! 2. If no HTTPS connection can be made, it asks for the same address over plain HTTP. An
//!    answer over HTTPS ends it, whatever its status. So does a refused certificate: a site
//!    that serves HTTPS badly is not one that serves none.
//! 3. It notes the host for the answer being built
//!    ([`tn_observability::route::note_in_the_clear`]), and the dispatcher writes that down.
//!
//! A program that refuses plain HTTP (`TN_REFUSE_PLAINTEXT`) stops after the first step.
//! For every other host plain HTTP is refused as before, and a redirect is held to the same
//! list.
//!
//! The two portals that serve no HTTPS and were read before this list existed, culture and the
//! statistics portal, have [`crate::TlsProfile::PlaintextHttp`] and are not on it.

use url::Url;

/// The sites read without encryption because they serve no HTTPS. Empty: none is read yet.
///
/// A name enters with three things in the same change: a dated measurement that nothing
/// answers on its port 443, in `docs/07-reference/`; its entry on the list of the program that
/// reads it, in `allowlist.rs`; and the terms of its data in the register of terms. It leaves
/// when the live check `a_host_read_in_the_clear_still_serves_no_https` finds that it serves
/// HTTPS.
pub const PLAIN_HTTP_HOSTS: &[&str] = &[];

/// The same address with another scheme. A port that the address names is kept, which only a
/// test's stand-in has: the host list permits no site another port than its scheme's own.
pub(crate) fn with_scheme(url: &Url, scheme: &str) -> Url {
    let mut other = url.clone();
    // Refused only between kinds of scheme, and http and https are of one kind.
    let _ = other.set_scheme(scheme);
    other
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use tn_observability::route;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::{TcpListener, TcpStream};

    use super::*;
    use crate::{
        HostAllowlist, HttpError, PortalClient, PortalClientConfig, RetryPolicy, TlsProfile,
    };

    /// A site on this machine that serves plain HTTP, and counts what it was asked.
    struct Site {
        address: String,
        /// Connections that opened with a TLS greeting, which the site does not understand.
        greetings: Arc<AtomicUsize>,
        pages: Arc<AtomicUsize>,
    }

    /// Serve `reply` to every plain request, and hang up on a TLS greeting.
    async fn plain_site(reply: impl Fn(&str) -> String + Send + Sync + 'static) -> Site {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("address").to_string();
        let (greetings, pages) = (Arc::default(), Arc::default());
        let site = Site {
            address: address.clone(),
            greetings: Arc::clone(&greetings),
            pages: Arc::clone(&pages),
        };
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut head = vec![0_u8; 4096];
                let read = stream.read(&mut head).await.unwrap_or(0);
                // A TLS record of the kind "handshake" starts with this byte.
                if head.first() == Some(&0x16) {
                    greetings.fetch_add(1, Ordering::SeqCst);
                    continue;
                }
                pages.fetch_add(1, Ordering::SeqCst);
                let head = String::from_utf8_lossy(head.get(..read).unwrap_or_default());
                answer(&mut stream, &reply(&head)).await;
            }
        });
        site
    }

    async fn answer(stream: &mut TcpStream, reply: &str) {
        let _ = stream.write_all(reply.as_bytes()).await;
        let _ = stream.shutdown().await;
    }

    fn ok(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    fn config(refuse_plaintext: bool) -> PortalClientConfig {
        PortalClientConfig {
            connect_timeout: Duration::from_secs(2),
            request_timeout: Duration::from_secs(5),
            requests_per_second: 100,
            burst: 100,
            retry: RetryPolicy::none(),
            refuse_plaintext,
            relay: None,
            ..PortalClientConfig::default()
        }
    }

    fn list(site: &Site, plain: &[&str]) -> HostAllowlist {
        HostAllowlist::from_hosts([site.address.clone()]).with_plain_hosts(plain)
    }

    async fn read(
        list: HostAllowlist,
        refuse_plaintext: bool,
        url: &str,
    ) -> (Result<String, HttpError>, Vec<String>) {
        let client =
            PortalClient::with_profile(TlsProfile::Standard, list, config(refuse_plaintext))
                .expect("client builds");
        let url = Url::parse(url).expect("an address");
        let (body, trip) = route::collect(client.get_bytes(&url)).await;
        (
            body.map(|body| String::from_utf8(body).expect("text")),
            trip.in_the_clear.into_iter().collect(),
        )
    }

    /// Asked over HTTPS first whichever scheme the address names, then without it, and noted.
    #[tokio::test]
    async fn a_listed_site_without_https_is_read_in_the_clear_and_noted() {
        for scheme in ["https", "http"] {
            let site = plain_site(|head| {
                assert!(head.starts_with("GET /a?b=c HTTP/1.1\r\n"), "{head}");
                ok("of the site")
            })
            .await;
            let url = format!("{scheme}://{}/a?b=c", site.address);
            let (body, noted) = read(list(&site, &["127.0.0.1"]), false, &url).await;
            assert_eq!(body.expect("read"), "of the site", "{scheme}");
            assert_eq!(noted, ["127.0.0.1"], "{scheme}");
            let counts = (&site.greetings, &site.pages);
            assert_eq!(
                (
                    counts.0.load(Ordering::SeqCst),
                    counts.1.load(Ordering::SeqCst)
                ),
                (1, 1),
                "{scheme}: HTTPS first, then once without it"
            );
        }
    }

    /// The same site, not on the list: neither scheme brings a page.
    #[tokio::test]
    async fn a_site_that_is_not_listed_is_not_read_in_the_clear() {
        let site = plain_site(|_| ok("of the site")).await;
        let (body, noted) = read(
            list(&site, &[]),
            false,
            &format!("https://{}/", site.address),
        )
        .await;
        assert!(matches!(body, Err(HttpError::Transport { .. })), "{body:?}");
        assert!(noted.is_empty());
        let (body, _) = read(
            list(&site, &[]),
            false,
            &format!("http://{}/", site.address),
        )
        .await;
        assert!(
            matches!(body, Err(HttpError::PlaintextNotPermitted { .. })),
            "{body:?}"
        );
        assert_eq!(site.pages.load(Ordering::SeqCst), 0);
    }

    /// `TN_REFUSE_PLAINTEXT` covers the list too. HTTPS is still tried.
    #[tokio::test]
    async fn a_program_that_refuses_plain_http_sends_a_listed_site_nothing_in_the_clear() {
        let site = plain_site(|_| ok("of the site")).await;
        let (body, noted) = read(
            list(&site, &["127.0.0.1"]),
            true,
            &format!("http://{}/", site.address),
        )
        .await;
        assert!(
            matches!(body, Err(HttpError::PlaintextRefused { .. })),
            "{body:?}"
        );
        assert!(noted.is_empty());
        assert_eq!(site.greetings.load(Ordering::SeqCst), 1);
        assert_eq!(site.pages.load(Ordering::SeqCst), 0);
    }

    /// A redirect inside the site is followed in the clear. One to a host that is not on the
    /// list of hosts is refused, and nothing is sent there.
    #[tokio::test]
    async fn a_listed_site_cannot_send_the_client_elsewhere() {
        let site = plain_site(|head| {
            if head.starts_with("GET /moved ") {
                "HTTP/1.1 302 Found\r\nlocation: /here\r\ncontent-length: 0\r\nconnection: \
                 close\r\n\r\n"
                    .to_owned()
            } else if head.starts_with("GET /away ") {
                "HTTP/1.1 302 Found\r\nlocation: https://elsewhere.example/\r\ncontent-length: \
                 0\r\nconnection: close\r\n\r\n"
                    .to_owned()
            } else {
                ok("here")
            }
        })
        .await;
        let plain = || list(&site, &["127.0.0.1"]);
        let (body, noted) = read(plain(), false, &format!("https://{}/moved", site.address)).await;
        assert_eq!(body.expect("followed"), "here");
        assert_eq!(noted, ["127.0.0.1"]);
        let (body, _) = read(plain(), false, &format!("https://{}/away", site.address)).await;
        assert!(
            matches!(&body, Err(HttpError::RedirectedOffAllowlist { to, .. }) if to == "elsewhere.example"),
            "{body:?}"
        );
    }

    /// The day the site serves HTTPS it is read over HTTPS, with no change to the list, and
    /// nothing is noted.
    #[tokio::test]
    async fn a_listed_site_that_serves_https_is_read_over_it() {
        let (address, certificate) = encrypted_site().await;
        let list = HostAllowlist::from_hosts([address.clone()]).with_plain_hosts(&["127.0.0.1"]);
        let client = PortalClient::with_profile(TlsProfile::Standard, list, config(false))
            .expect("client builds")
            .over(
                reqwest::Client::builder()
                    .tls_backend_rustls()
                    .tls_certs_only([
                        reqwest::Certificate::from_der(&certificate).expect("a certificate")
                    ])
                    .build()
                    .expect("client builds"),
            );
        // Asked with the old address, as a catalogue that still names it would.
        let url = Url::parse(&format!("http://{address}/")).expect("an address");
        let (body, trip) = route::collect(client.get_bytes(&url)).await;
        assert_eq!(body.expect("read"), b"encrypted");
        assert!(trip.in_the_clear.is_empty());
    }

    /// A certificate that does not verify keeps the site out. Falling back would hand anybody
    /// on the way the means to have the site read in the clear.
    ///
    /// The one test that meets a refused certificate without a proxy in between, where the
    /// verdict lies one layer deeper (`error::layers`).
    #[tokio::test]
    async fn a_listed_site_whose_certificate_is_refused_is_not_read_in_the_clear() {
        let (address, _) = encrypted_site().await;
        let list = HostAllowlist::from_hosts([address.clone()]).with_plain_hosts(&["127.0.0.1"]);
        let (body, noted) = read(list, false, &format!("https://{address}/")).await;
        assert!(
            matches!(body, Err(HttpError::CertificateRejected { .. })),
            "{body:?}"
        );
        assert!(noted.is_empty());
    }

    /// A site on this machine that serves HTTPS with a certificate of its own making.
    async fn encrypted_site() -> (String, rustls_pki_types::CertificateDer<'static>) {
        let (certificate, key) = certificate_of_this_machine();
        let server = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .expect("versions")
        .with_no_client_auth()
        .with_single_cert(vec![certificate.clone()], key)
        .expect("a server");
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(server));
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("address").to_string();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let Ok(mut stream) = acceptor.accept(stream).await else {
                    continue;
                };
                let mut head = [0_u8; 4096];
                let _ = stream.read(&mut head).await;
                let _ = stream.write_all(ok("encrypted").as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        });
        (address, certificate)
    }

    /// A certificate for 127.0.0.1, signed with its own new key, and that key.
    fn certificate_of_this_machine() -> (
        rustls_pki_types::CertificateDer<'static>,
        rustls_pki_types::PrivateKeyDer<'static>,
    ) {
        use aws_lc_rs::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair as _};
        // DER: a tag, the length, the content. Nothing here is longer than two length bytes.
        fn der(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
            let content = parts.concat();
            let length = u16::try_from(content.len()).expect("short");
            let [high, low] = length.to_be_bytes();
            let mut out = match length {
                0..=127 => vec![tag, low],
                128..=255 => vec![tag, 0x81, low],
                _ => vec![tag, 0x82, high, low],
            };
            out.extend(content);
            out
        }
        const SEQUENCE: u8 = 0x30;
        const ECDSA_WITH_SHA256: &[u8] = &[6, 8, 0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 3, 2];
        const EC_PUBLIC_KEY: &[u8] = &[6, 7, 0x2a, 0x86, 0x48, 0xce, 0x3d, 2, 1];
        const P256: &[u8] = &[6, 8, 0x2a, 0x86, 0x48, 0xce, 0x3d, 3, 1, 7];
        const COMMON_NAME: &[u8] = &[6, 3, 0x55, 4, 3];
        const SUBJECT_ALT_NAME: &[u8] = &[6, 3, 0x55, 0x1d, 0x11];

        let random = aws_lc_rs::rand::SystemRandom::new();
        let pkcs8 =
            EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &random).expect("a key");
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref())
            .expect("the same key");

        let algorithm = der(SEQUENCE, &[ECDSA_WITH_SHA256]);
        let name = der(
            SEQUENCE,
            &[&der(
                0x31,
                &[&der(SEQUENCE, &[COMMON_NAME, &der(0x0c, &[b"a test"])])],
            )],
        );
        let validity = der(
            SEQUENCE,
            &[
                &der(0x17, &[b"250101000000Z"]),
                &der(0x17, &[b"491231235959Z"]),
            ],
        );
        let public_key = der(
            SEQUENCE,
            &[
                &der(SEQUENCE, &[EC_PUBLIC_KEY, P256]),
                &der(3, &[&[0], pair.public_key().as_ref()]),
            ],
        );
        let address = der(SEQUENCE, &[&der(0x87, &[&[127, 0, 0, 1]])]);
        let extension = der(SEQUENCE, &[SUBJECT_ALT_NAME, &der(4, &[&address])]);
        let signed = der(
            SEQUENCE,
            &[
                // Version 3, serial number 1.
                &der(0xa0, &[&[2, 1, 2]]),
                &[2, 1, 1],
                &algorithm,
                &name,
                &validity,
                &name,
                &public_key,
                &der(0xa3, &[&der(SEQUENCE, &[&extension])]),
            ],
        );
        let signature = pair.sign(&random, &signed).expect("a signature");
        let certificate = der(
            SEQUENCE,
            &[&signed, &algorithm, &der(3, &[&[0], signature.as_ref()])],
        );
        (
            certificate.into(),
            rustls_pki_types::PrivateKeyDer::Pkcs8(pkcs8.as_ref().to_vec().into()),
        )
    }

    /// A host of the list is one a program may contact at all, and not one of the two portals
    /// whose profile already says plain HTTP.
    #[test]
    fn every_listed_host_is_on_another_list_and_has_the_standard_profile() {
        for host in PLAIN_HTTP_HOSTS {
            assert!(
                crate::allowlist::every_host().any(|name| name == *host),
                "{host} is on no list of hosts"
            );
            assert_eq!(TlsProfile::for_host(host), TlsProfile::Standard, "{host}");
        }
    }

    #[test]
    fn a_name_that_may_not_be_contacted_is_not_made_readable_by_this_list() {
        let list = HostAllowlist::from_hosts(["a.example"]).with_plain_hosts(&[
            "a.example",
            "b.example",
            "www.agridata.tn",
        ]);
        assert!(list.is_plain("A.example."));
        assert!(!list.is_plain("b.example") && !list.is_plain("www.agridata.tn"));
    }
}
