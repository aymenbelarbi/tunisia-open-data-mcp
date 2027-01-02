//! One client for each publisher's host, for the two tools that read at the source.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use tn_http::{HostAllowlist, PortalClient, PortalClientConfig, TlsProfile};
use tn_mcp_common::{ToolErrorKind, ToolFailure};
use url::Url;

/// What takes the place of every publisher in a test.
#[derive(Debug, Clone)]
pub(crate) struct StandIn {
    /// A server on this machine.
    pub address: Url,
    /// The relay to ask when that server does not answer.
    pub relay: Option<Arc<tn_http::Relay>>,
}

/// The clients, built on first use: most questions need one host of the many.
#[derive(Debug, Clone)]
pub(crate) struct Publishers {
    clients: Arc<Mutex<HashMap<String, PortalClient>>>,
    stand_in: Option<StandIn>,
    metrics: Arc<tn_observability::Metrics>,
}

impl Publishers {
    /// The publishers, or `stand_in` in their place.
    pub(crate) fn new(metrics: Arc<tn_observability::Metrics>, stand_in: Option<StandIn>) -> Self {
        Self {
            clients: Arc::default(),
            stand_in,
            metrics,
        }
    }

    /// The address to ask: the one of the table, or the same path on the stand-in.
    ///
    /// # Errors
    ///
    /// An `internal` failure when the table holds something that is not an address.
    pub(crate) fn aim(&self, address: &str) -> Result<Url, ToolFailure> {
        let wrong = |_| {
            ToolFailure::new(
                ToolErrorKind::Internal,
                format!("the table of layers has an address that is not one: {address}"),
            )
        };
        let url = Url::parse(address).map_err(wrong)?;
        let Some(stand_in) = &self.stand_in else {
            return Ok(url);
        };
        let mut aimed = stand_in.address.clone();
        aimed.set_path(url.path());
        aimed.set_query(url.query());
        Ok(aimed)
    }

    /// The client of the host of `address`.
    ///
    /// # Errors
    ///
    /// When the client cannot be built.
    pub(crate) fn client(&self, address: &str) -> Result<PortalClient, ToolFailure> {
        let host = host_of(address).unwrap_or_default();
        let mut clients = self.clients.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(client) = clients.get(&host) {
            return Ok(client.clone());
        }
        let observer: Arc<dyn tn_http::TransportObserver> = Arc::clone(&self.metrics) as _;
        let config = PortalClientConfig {
            observer: Some(observer),
            ..PortalClientConfig::default()
        };
        let client = match &self.stand_in {
            None => PortalClient::for_host(&host, HostAllowlist::geographic(), config)?,
            Some(stand_in) => PortalClient::with_profile(
                TlsProfile::PlaintextHttp,
                HostAllowlist::from_hosts([stand_in.address.authority()]),
                PortalClientConfig {
                    requests_per_second: 1_000,
                    burst: 1_000,
                    retry: tn_http::RetryPolicy::none(),
                    refuse_plaintext: false,
                    relay: stand_in.relay.clone(),
                    ..config
                },
            )?,
        };
        clients.insert(host, client.clone());
        Ok(client)
    }
}

/// The host of an address of a table.
pub(crate) fn host_of(address: &str) -> Option<String> {
    Url::parse(address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
}

/// Whether a failure is about what the publisher sent and not about the moment.
pub(crate) fn will_repeat(failure: &ToolFailure) -> bool {
    matches!(
        failure.kind(),
        ToolErrorKind::UnsupportedResource | ToolErrorKind::UpstreamRejected
    )
}
