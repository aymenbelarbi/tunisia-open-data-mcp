//! A portal on a local socket, for tests of what the client sends and how it reads the answer.

#![allow(
    dead_code,
    unreachable_pub,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use std::sync::{Arc, Mutex};

use tn_ckan_client::{Capabilities, CkanClient, CkanClientConfig};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

/// A portal on a local socket. `answer` gets the request line and returns the HTTP status
/// line text and the body; every request line is kept.
pub struct Fake {
    base: String,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Fake {
    pub async fn serving(answer: impl Fn(&str) -> (&'static str, String) + Send + 'static) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let base = format!("http://{}", listener.local_addr().expect("address"));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut request = vec![0_u8; 16 * 1024];
                let read = socket.read(&mut request).await.unwrap_or(0);
                let line = String::from_utf8_lossy(&request[..read])
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                seen.lock().unwrap().push(line.clone());
                let (status, body) = answer(&line);
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.shutdown().await;
            }
        });
        Self { base, requests }
    }

    /// A client of this portal, its configuration changed by `set`.
    pub fn client(&self, set: impl FnOnce(&mut CkanClientConfig)) -> CkanClient {
        Self::client_of(&self.base, set)
    }

    /// A client of whatever listens at `base`, its configuration changed by `set`.
    pub fn client_of(base: &str, set: impl FnOnce(&mut CkanClientConfig)) -> CkanClient {
        let allowlist = tn_http::HostAllowlist::from_hosts([base.trim_start_matches("http://")]);
        let http = tn_http::PortalClient::with_profile(
            tn_http::TlsProfile::PlaintextHttp,
            allowlist.clone(),
            tn_http::PortalClientConfig {
                request_timeout: std::time::Duration::from_secs(10),
                retry: tn_http::RetryPolicy::none(),
                requests_per_second: 1_000,
                burst: 1_000,
                ..tn_http::PortalClientConfig::default()
            },
        )
        .expect("client builds");
        let mut config = CkanClientConfig::new(base).expect("base URL");
        config.allowlist = allowlist;
        set(&mut config);
        CkanClient::over(
            http,
            config,
            Capabilities {
                datastore: true,
                dcat_bulk: true,
                ..Capabilities::default()
            },
        )
    }

    pub fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}
