//! A site, a relay to it, and what a caller says to the relay, for the tests beside this file.

#![allow(
    dead_code,
    unreachable_pub,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tn_http::relay::REFUSAL_HEADER;
use tn_http::{HostAllowlist, PortalClient, PortalClientConfig, RetryPolicy, TlsProfile};
use tn_mcp_remote::tokens::TokenEntry;
use tn_relay::robots::Rules;
use tn_relay::sites::Site;
use tn_relay::{Service, Sites};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

pub const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// A site that answers only inside the country: a request that does not come through the relay
/// has its connection cut, and one that does is answered.
pub struct StandIn {
    pub address: String,
    pub asked: Arc<Mutex<Vec<String>>>,
}

impl StandIn {
    /// Answers with `answer`, a head without its length, and `body`.
    pub async fn answering(answer: &'static str, body: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("address").to_string();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let told = Arc::clone(&asked);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut buffer = [0_u8; 8192];
                let read = socket.read(&mut buffer).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..read]).into_owned();
                if !request.contains("(via relay; +") {
                    continue;
                }
                told.lock().unwrap().push(request);
                let head = format!(
                    "HTTP/1.1 {answer}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(&body).await;
                let _ = socket.shutdown().await;
            }
        });
        Self { address, asked }
    }

    pub fn requests(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    /// The client that the relay asks this site with.
    pub fn as_a_site(&self, rules: Rules, most_bytes: u64) -> (String, Site) {
        let client = PortalClient::with_profile(
            TlsProfile::PlaintextHttp,
            HostAllowlist::from_hosts([self.address.clone()]),
            PortalClientConfig {
                user_agent: tn_relay::sites::user_agent("https://example.org/contact"),
                request_timeout: Duration::from_secs(2),
                max_response_bytes: most_bytes,
                retry: RetryPolicy::none(),
                refuse_plaintext: false,
                relay: None,
                ..PortalClientConfig::default()
            },
        )
        .expect("client");
        ("127.0.0.1".to_owned(), Site::new(client, rules))
    }
}

/// A running relay to one site, and its address.
pub async fn relay_to(site: (String, Site), requests_per_second: u32) -> String {
    let tokens = [TokenEntry {
        label: "office".to_owned(),
        token: TOKEN.to_owned(),
    }];
    let service = Service::new(Sites::of([site]), &tokens, requests_per_second);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address").to_string();
    tokio::spawn(tn_relay::serve_until(
        listener,
        service,
        std::future::pending(),
    ));
    address
}

/// Send `request` as it is and return the head and the body of the answer.
pub async fn say(address: &str, request: &str) -> (String, String) {
    let mut socket = TcpStream::connect(address).await.expect("connect");
    socket.write_all(request.as_bytes()).await.expect("sent");
    let mut answer = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(20), socket.read_to_end(&mut answer)).await;
    let answer = String::from_utf8_lossy(&answer).into_owned();
    let (head, body) = answer.split_once("\r\n\r\n").expect("an answer");
    (head.to_ascii_lowercase(), body.to_owned())
}

pub fn post(body: &str, token: Option<&str>) -> String {
    let authorization = token.map_or_else(String::new, |token| {
        format!("Authorization: Bearer {token}\r\n")
    });
    format!(
        "POST /fetch HTTP/1.1\r\nHost: relay\r\n{authorization}Content-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}

pub fn refusal_in(head: &str) -> Option<&str> {
    head.lines()
        .find_map(|line| line.strip_prefix(&format!("{REFUSAL_HEADER}: ")))
}
