//! The sites the relay reads, each with a client of its own.

use std::collections::BTreeMap;

use tn_http::relay::{Refusal, RelayRequest};
use tn_http::{
    Fetched, HostAllowlist, HttpError, PortalClient, PortalClientConfig, RateProfile, RetryPolicy,
    TlsProfile,
};
use url::Url;

use crate::robots::Rules;

/// The most requests a second the relay sends to one site, whoever asks. The programs' own
/// limit for most sites is 5; the relay stays below it because one relay serves several.
pub const PER_SITE_PER_SECOND: u32 = 2;

/// How many requests to one site may leave at once after a quiet moment.
pub const PER_SITE_BURST: u32 = 4;

/// How long a request waits for its turn at a site before it is refused.
const LONGEST_WAIT_FOR_A_TURN: std::time::Duration = std::time::Duration::from_secs(5);

/// One site: the client that asks it, and its robots rules.
#[derive(Debug)]
pub struct Site {
    client: PortalClient,
    rules: Rules,
}

impl Site {
    /// A site read by `client` and kept to `rules`.
    #[must_use]
    pub const fn new(client: PortalClient, rules: Rules) -> Self {
        Self { client, rules }
    }
}

/// Every site the relay reads, by host.
#[derive(Debug, Default)]
pub struct Sites(BTreeMap<String, Site>);

impl Sites {
    /// The Tunisian sites of the recorded lists, asked under the project's name, the words
    /// "via relay" and `contact`, which is where a publisher can write.
    ///
    /// # Errors
    ///
    /// [`HttpError`] when a client cannot be built.
    pub fn recorded(contact: &str) -> Result<Self, HttpError> {
        let hosts = tn_http::relay::relayed_hosts();
        let mut sites = BTreeMap::new();
        for host in &hosts {
            // A test holds the two lists to each other, so this skips nothing.
            let Some(rules) = Rules::of(host) else {
                continue;
            };
            let paced = RateProfile::for_host(host).apply(PortalClientConfig::default());
            let config = PortalClientConfig {
                requests_per_second: paced.requests_per_second.min(PER_SITE_PER_SECOND),
                burst: paced.burst.min(PER_SITE_BURST),
                max_queue_wait: LONGEST_WAIT_FOR_A_TURN,
                // The program that asked has the retries.
                retry: RetryPolicy::none(),
                user_agent: user_agent(contact),
                // The program's own TN_REFUSE_PLAINTEXT was applied before it asked.
                refuse_plaintext: false,
                // A relay that asked a relay could go round for ever.
                relay: None,
                ..paced
            };
            let client = PortalClient::with_profile(
                TlsProfile::for_host(host),
                // A redirect may lead to another site of the list and nowhere else.
                HostAllowlist::from_hosts(hosts.iter().copied()),
                config,
            )?;
            sites.insert((*host).to_owned(), Site::new(client, rules));
        }
        Ok(Self(sites))
    }

    /// Other sites, for a test whose stand-in has an address of its own.
    #[must_use]
    pub fn of(sites: impl IntoIterator<Item = (String, Site)>) -> Self {
        Self(sites.into_iter().collect())
    }

    /// The hosts, in order.
    pub fn hosts(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// The site that `url` is on, if the relay reads that address.
    ///
    /// # Errors
    ///
    /// [`Refusal::NotAllowed`] for a host off the list or a path that its robots rules close.
    pub fn admit(&self, url: &Url) -> Result<(&str, &Site), Refusal> {
        let host = url.host_str().ok_or(Refusal::BadRequest)?;
        let (host, site) = self.0.get_key_value(host).ok_or(Refusal::NotAllowed)?;
        let target = url.query().map_or_else(
            || url.path().to_owned(),
            |query| format!("{}?{query}", url.path()),
        );
        if site.rules.permit(&target) {
            Ok((host.as_str(), site))
        } else {
            Err(Refusal::NotAllowed)
        }
    }
}

impl Site {
    /// Ask the site once.
    ///
    /// # Errors
    ///
    /// [`Refusal`] when there is no answer of the site to hand on.
    pub async fn read(&self, request: &RelayRequest) -> Result<Fetched, Refusal> {
        self.client.fetch_once(request).await.map_err(|error| {
            tracing::debug!(%error, "the site was not read");
            refusal_for(&error)
        })
    }
}

/// How the relay names itself to a site.
#[must_use]
pub fn user_agent(contact: &str) -> String {
    format!(
        "tunisia-open-data-mcp/{} (via relay; +{contact})",
        env!("CARGO_PKG_VERSION")
    )
}

/// What a failure of the client is in the words of the exchange.
const fn refusal_for(error: &HttpError) -> Refusal {
    match error {
        HttpError::Transport { .. } | HttpError::RetryBudgetExhausted { .. } => Refusal::Unanswered,
        HttpError::CertificateRejected { .. } => Refusal::Certificate,
        HttpError::ResponseTooLarge { .. } => Refusal::TooLarge,
        HttpError::QueueWaitExceeded { .. } => Refusal::TooManyRequests,
        HttpError::PartTooLarge { .. } | HttpError::UrlMissingHost { .. } => Refusal::BadRequest,
        HttpError::HostNotAllowed { .. }
        | HttpError::PortNotAllowed { .. }
        | HttpError::AddressNotPublic { .. }
        | HttpError::RedirectedOffAllowlist { .. }
        | HttpError::RedirectDowngradedToPlaintext { .. }
        | HttpError::TooManyRedirects { .. }
        | HttpError::UnexpectedRedirectStatus { .. }
        | HttpError::PostNotPermitted { .. }
        | HttpError::PlaintextNotPermitted { .. }
        | HttpError::PlaintextRefused { .. } => Refusal::NotAllowed,
        _ => Refusal::Failed,
    }
}

/// Read a caller's request: [`RelayRequest`] in JSON, with an address that can be used.
///
/// # Errors
///
/// [`Refusal::BadRequest`] when it is not one: another form, an address that is not `http` or
/// `https`, or one that holds a user name, a password or a fragment.
pub fn read_request(body: &[u8]) -> Result<(RelayRequest, Url), Refusal> {
    let mut request: RelayRequest =
        serde_json::from_slice(body).map_err(|_| Refusal::BadRequest)?;
    let url = Url::parse(&request.url).map_err(|_| Refusal::BadRequest)?;
    let plain = matches!(url.scheme(), "http" | "https")
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none();
    if !plain {
        return Err(Refusal::BadRequest);
    }
    // What was checked is what is asked for: the address as parsed, not as written.
    url.as_str().clone_into(&mut request.url);
    Ok((request, url))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]

    use super::*;

    fn asked(url: &str) -> Result<(RelayRequest, Url), Refusal> {
        read_request(serde_json::json!({ "url": url }).to_string().as_bytes())
    }

    #[test]
    fn the_recorded_sites_are_admitted_and_no_other_host() {
        let sites = Sites::recorded("https://example.org/contact").unwrap();
        assert_eq!(
            sites.hosts().collect::<Vec<_>>(),
            tn_http::relay::relayed_hosts()
        );
        let admitted = |url: &str| {
            let (_, url) = asked(url).unwrap();
            sites.admit(&url).map(|(host, _)| host.to_owned())
        };
        assert_eq!(
            admitted("https://WWW.INS.TN/sites/a.xlsx").unwrap(),
            "www.ins.tn"
        );
        for elsewhere in [
            "https://example.org/",
            "https://www.ins.tn.example.org/",
            "https://earthquake.usgs.gov/fdsnws/event/1/query",
            "https://data.transport.tn/a.csv",
            "http://127.0.0.1/",
            "http://169.254.169.254/latest/meta-data/",
            "http://[::1]/",
            // Written to look like a site of the list.
            "https://example.org\\@www.ins.tn/",
            "https://www.ins.tn%2eexample.org/",
        ] {
            let refused = asked(elsewhere)
                .and_then(|(_, url)| sites.admit(&url).map(|(host, _)| host.to_owned()));
            assert!(refused.is_err(), "{elsewhere}: {refused:?}");
        }
        assert_eq!(
            admitted("https://www.ins.tn/a/../search/node"),
            Err(Refusal::NotAllowed),
            "the robots rules see the path that would be asked for"
        );
    }

    #[test]
    fn a_request_in_another_form_is_refused() {
        for body in [
            "",
            "{}",
            "[]",
            r#"{"url":"https://www.ins.tn/","method":"POST"}"#,
            r#"{"url":"ftp://www.ins.tn/"}"#,
            r#"{"url":"https://me:secret@www.ins.tn/"}"#,
            r#"{"url":"https://www.ins.tn/#top"}"#,
            r#"{"url":"/etc/passwd"}"#,
            r#"{"url":"file:///etc/passwd"}"#,
        ] {
            assert_eq!(
                read_request(body.as_bytes()).unwrap_err(),
                Refusal::BadRequest,
                "{body}"
            );
        }
    }

    #[test]
    fn a_site_is_told_who_asks_and_where_to_write() {
        let named = user_agent("https://example.org/contact");
        assert!(named.starts_with("tunisia-open-data-mcp/"));
        assert!(named.ends_with("(via relay; +https://example.org/contact)"));
    }
}
