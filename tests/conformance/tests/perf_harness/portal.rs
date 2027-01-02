//! A portal on a local socket that serves recorded bytes and counts what it was asked.
//!
//! No live portal is contacted and no live-test feature is involved: the socket is on the
//! loopback interface and every body is a fixture from the repository, or a file built in
//! memory from a stated recipe.

use std::io::{Read as _, Write as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// What a route answers.
pub(crate) type Answer = (u16, &'static str, Vec<u8>);

/// Decides the answer from the request line (`POST /WebApi/GetData HTTP/1.1`) and its body. For a
/// request of a part of a file, ` bytes=0-1023` follows the line, and an answer of 206 is sent as
/// that part.
pub(crate) type Handler = Arc<dyn Fn(&str, &str) -> Answer + Send + Sync>;

/// A running fake portal.
#[derive(Clone)]
pub(crate) struct Portal {
    /// `host:port`.
    pub(crate) address: String,
    requests: Arc<AtomicU64>,
    bytes_out: Arc<AtomicU64>,
    bytes_in: Arc<AtomicU64>,
}

/// The counters at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Counts {
    /// Requests the portal answered.
    pub(crate) requests: u64,
    /// Response body bytes the portal sent: what the server downloaded.
    pub(crate) bytes_down: u64,
    /// Request body bytes the portal received.
    pub(crate) bytes_up: u64,
}

impl Counts {
    pub(crate) fn since(self, earlier: Counts) -> Counts {
        Counts {
            requests: self.requests - earlier.requests,
            bytes_down: self.bytes_down - earlier.bytes_down,
            bytes_up: self.bytes_up - earlier.bytes_up,
        }
    }
}

impl Portal {
    pub(crate) fn counts(&self) -> Counts {
        Counts {
            requests: self.requests.load(Ordering::SeqCst),
            bytes_down: self.bytes_out.load(Ordering::SeqCst),
            bytes_up: self.bytes_in.load(Ordering::SeqCst),
        }
    }

    /// Start a portal answering with `handler`. The thread ends with the process.
    pub(crate) fn start(handler: Handler) -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let address = listener.local_addr().expect("address").to_string();
        let portal = Self {
            address,
            requests: Arc::default(),
            bytes_out: Arc::default(),
            bytes_in: Arc::default(),
        };
        let counters = portal.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let handler = Arc::clone(&handler);
                let counters = counters.clone();
                std::thread::spawn(move || serve_one(stream, &handler, &counters));
            }
        });
        portal
    }
}

fn serve_one(mut stream: std::net::TcpStream, handler: &Handler, counters: &Portal) {
    let mut head = Vec::new();
    let mut chunk = [0_u8; 8192];
    let body_at = loop {
        let Ok(n) = stream.read(&mut chunk) else {
            return;
        };
        if n == 0 {
            return;
        }
        head.extend_from_slice(chunk.get(..n).unwrap_or_default());
        if let Some(at) = head.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
    };
    let text = String::from_utf8_lossy(head.get(..body_at).unwrap_or_default()).into_owned();
    let wanted: usize = text
        .lines()
        .find_map(|l| {
            l.to_ascii_lowercase()
                .strip_prefix("content-length:")
                .map(|v| v.trim().parse().unwrap_or(0))
        })
        .unwrap_or(0);
    let mut body = head.get(body_at..).unwrap_or_default().to_vec();
    while body.len() < wanted {
        let Ok(n) = stream.read(&mut chunk) else {
            break;
        };
        if n == 0 {
            break;
        }
        body.extend_from_slice(chunk.get(..n).unwrap_or_default());
    }
    let mut line = text.lines().next().unwrap_or_default().to_owned();
    let range = text.lines().find_map(|l| {
        let (name, value) = l.split_once(':')?;
        name.eq_ignore_ascii_case("range").then(|| value.trim())
    });
    if let Some(range) = range {
        line = format!("{line} {range}");
    }
    let (status, content_type, payload) = handler(&line, &String::from_utf8_lossy(&body));
    counters.requests.fetch_add(1, Ordering::SeqCst);
    counters
        .bytes_in
        .fetch_add(body.len() as u64, Ordering::SeqCst);
    counters
        .bytes_out
        .fetch_add(payload.len() as u64, Ordering::SeqCst);
    let reason = match status {
        200 => "OK",
        206 => "Partial Content",
        _ => "Not Found",
    };
    // A file can end before the part that was asked for does. The answer then says how long the
    // file is, as a publisher's does.
    let asked: Option<(usize, usize)> = range
        .and_then(|range| range.strip_prefix("bytes=")?.split_once('-'))
        .and_then(|(first, last)| Some((first.parse().ok()?, last.parse().ok()?)));
    let part = match asked {
        Some((first, last)) if status == 206 => {
            let end = first + payload.len();
            let whole = if end > last {
                "*".to_owned()
            } else {
                end.to_string()
            };
            let last = end.saturating_sub(1);
            format!("Content-Range: bytes {first}-{last}/{whole}\r\n")
        }
        _ => String::new(),
    };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\
         {part}Connection: close\r\n\r\n",
        payload.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.write_all(&payload);
}
