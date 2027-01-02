//! A local stand-in for every publisher that `find_geographic_features` reads, with the answers
//! recorded in `fixtures/geo`.

#![allow(dead_code, unreachable_pub)]

use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use tn_geo_server::GeoMcpServer;
use tn_geo_server::features::offline;

/// 2027-01-02 12:00 UTC, after the recordings.
pub const NOON: u64 = 1_798_891_200;

/// A clock that a test moves.
#[derive(Debug)]
pub struct Hands(AtomicU64);

impl Hands {
    /// A clock that stands at `unix` until it is moved.
    pub fn at(unix: u64) -> Self {
        Self(AtomicU64::new(unix))
    }

    pub fn forward(&self, seconds: u64) {
        self.0.fetch_add(seconds, Ordering::SeqCst);
    }
}

impl tn_cache::Clock for Hands {
    fn now_unix(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// The first bytes of a file, and how long it is.
type Head = (Vec<u8>, u64);

/// The recorded answers, and every address that was asked for.
#[derive(Clone)]
pub struct MapServices {
    answers: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    /// Files of which only the first bytes are ever asked for, each with its whole length.
    heads: Arc<Mutex<HashMap<String, Head>>>,
    asked: Arc<Mutex<Vec<String>>>,
    addr: std::net::SocketAddr,
}

/// What a client sends of an address after the host.
fn path_and_query(address: &str) -> String {
    let url = url::Url::parse(address).expect("an address");
    url.query().map_or_else(
        || url.path().to_owned(),
        |query| format!("{}?{query}", url.path()),
    )
}

/// A recording, when there is one.
pub fn recorded(name: &str) -> Option<Vec<u8>> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/geo")
            .join(name),
    )
    .ok()
}

/// What the program asks for a part of a layer, as the stand-in sees it.
pub fn request(layer: &str, part: usize) -> String {
    offline::requests()
        .into_iter()
        .find(|(id, n, _)| *id == layer && *n == part)
        .map(|(_, _, url)| path_and_query(url))
        .unwrap_or_else(|| panic!("no part {part} of {layer}"))
}

/// The recorded answer to each request, from `folder` where that has one. The two layers that
/// have none, the schools and the hill lakes, do not answer, as from abroad.
pub fn answers(folder: &str) -> HashMap<String, Vec<u8>> {
    let mut answers = HashMap::new();
    for (id, part, url) in offline::requests() {
        let answer = [
            format!("{folder}/{id}-{part}.json"),
            format!("{id}-{part}.json"),
            format!("{id}.csv"),
            format!("{id}.xls"),
        ]
        .iter()
        .find_map(|name| recorded(name));
        if let Some(answer) = answer {
            answers.insert(path_and_query(url), answer);
        }
    }
    answers.insert(
        format!("{}&resultOffset=4", request("sousse-streets", 1)),
        recorded("sousse-streets-1-page-2.json").expect("the second page"),
    );
    answers
}

impl MapServices {
    /// Every layer answers that has a recording.
    pub fn start() -> Self {
        let answers = answers(".");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let services = Self {
            answers: Arc::new(Mutex::new(answers)),
            heads: Arc::default(),
            asked: Arc::default(),
            addr: listener.local_addr().expect("addr"),
        };
        let serving = services.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut buf = [0_u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                let path = request.split(' ').nth(1).unwrap_or_default().to_owned();
                serving.asked.lock().unwrap().push(path.clone());
                let head = serving.heads.lock().unwrap().get(&path).cloned();
                let (line, body) = match serving.answers.lock().unwrap().get(&path).cloned() {
                    _ if head.is_some() => {
                        let (bytes, whole) = head.unwrap_or_default();
                        let last = bytes.len() - 1;
                        let part = format!("206 Part\r\nContent-Range: bytes 0-{last}/{whole}");
                        (part, bytes)
                    }
                    Some(body) => ("200 OK".to_owned(), body),
                    None => ("503 Service Unavailable".to_owned(), b"down".to_vec()),
                };
                let head = format!(
                    "HTTP/1.1 {line}\r\nContent-Type: application/octet-stream\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        services
    }

    /// The server with this stand-in and a clock that stands at [`NOON`].
    pub fn server(&self) -> (GeoMcpServer, Arc<Hands>) {
        let hands = Arc::new(Hands::at(NOON));
        let at = url::Url::parse(&format!("http://{}/", self.addr)).expect("url");
        (GeoMcpServer::over(at, Arc::clone(&hands) as _), hands)
    }

    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    pub fn put(&self, request: &str, body: &[u8]) {
        let mut answers = self.answers.lock().unwrap();
        answers.insert(request.to_owned(), body.to_vec());
    }

    /// Every answer becomes what `change` makes of the address asked for and the answer.
    pub fn change(&self, change: impl Fn(&str, &[u8]) -> Vec<u8>) {
        for (request, answer) in self.answers.lock().unwrap().iter_mut() {
            *answer = change(request, answer);
        }
    }

    /// A file at `path` of `whole` bytes that begins with `start`.
    pub fn put_head(&self, path: &str, start: &[u8], whole: u64) {
        let mut heads = self.heads.lock().unwrap();
        heads.insert(path.to_owned(), (start.to_vec(), whole));
    }

    /// The publisher of a part of a layer stops answering.
    pub fn silence(&self, layer: &str, part: usize) {
        self.answers.lock().unwrap().remove(&request(layer, part));
    }
}
