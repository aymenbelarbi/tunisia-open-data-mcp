//! A local stand-in for every publisher that `read_grid_values` reads, with the recorded answers,
//! and for the publishers of places too where a test asks for both.

#![allow(dead_code, unreachable_pub)]

pub mod recording;

use std::io::{Read as _, Write as _};
use std::sync::{Arc, Mutex};

use tn_geo_server::GeoMcpServer;

use self::recording::{Answer, Answers, OF_THE_USE_CASES, recorded, recorded_in};
use super::map_services::{self, Hands, NOON};

/// What a test changes about the publishers.
#[derive(Default)]
struct Changes {
    /// Addresses that hold this text do not answer.
    silent: Vec<String>,
    /// Addresses that hold the first text are answered as if they held the second.
    instead: Vec<(String, String)>,
    /// A month or a year that was not recorded is answered with the one that was.
    repeats: bool,
    /// How many more requests for an address with this text come from an edition of their own.
    replaced: Option<(String, usize)>,
}

/// A path with its months and years taken out: `data_20261101_20261130.tif` and the same file of
/// another month are then written alike. The number of a tile does not begin with a year.
fn undated(path: &str) -> String {
    let mut rest = path;
    let mut out = String::new();
    while let Some(first) = rest.chars().next() {
        let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
        let run = digits(rest);
        if run >= 4 && (rest.starts_with("19") || rest.starts_with("20")) {
            let mut end = run;
            while rest[end..].starts_with(['-', '/']) && digits(&rest[end + 1..]) == 2 {
                end += 3;
            }
            out.push('@');
            rest = &rest[end..];
        } else {
            let end = run.max(first.len_utf8());
            out.push_str(&rest[..end]);
            rest = &rest[end..];
        }
    }
    out
}

/// The recorded answers, and every request that came.
#[derive(Clone)]
pub struct GridPublishers {
    answers: Arc<Answers>,
    changes: Arc<Mutex<Changes>>,
    asked: Arc<Mutex<Vec<String>>>,
    addr: std::net::SocketAddr,
}

impl GridPublishers {
    /// Every publisher answers as it did on the day of the recording.
    pub fn start() -> Self {
        Self::with(recorded())
    }

    /// The publishers of grids and of places, with what the use cases ask of them.
    pub fn of_the_use_cases() -> Self {
        let places = map_services::answers(OF_THE_USE_CASES)
            .into_iter()
            .map(|(request, body)| {
                let answer = Answer {
                    status: 200,
                    content_range: None,
                    edition: None,
                    last_modified: None,
                    body: Arc::new(body),
                };
                ((request, None), answer)
            });
        Self::with(
            recorded_in(OF_THE_USE_CASES)
                .into_iter()
                .chain(places)
                .collect(),
        )
    }

    fn with(answers: Answers) -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let publishers = Self {
            answers: Arc::new(answers),
            changes: Arc::default(),
            asked: Arc::default(),
            addr: listener.local_addr().expect("addr"),
        };
        let serving = publishers.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let one = serving.clone();
                std::thread::spawn(move || one.serve(&mut stream));
            }
        });
        publishers
    }

    fn serve(&self, stream: &mut std::net::TcpStream) {
        let mut buf = [0_u8; 8192];
        let n = stream.read(&mut buf).unwrap_or(0);
        let request = String::from_utf8_lossy(&buf[..n]).into_owned();
        let path = request.split(' ').nth(1).unwrap_or_default().to_owned();
        let range = request.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("range")
                .then(|| value.trim().trim_start_matches("bytes=").to_owned())
        });
        let answer = self.answer(&path, range.as_deref());
        self.asked
            .lock()
            .unwrap()
            .push(range.map_or_else(|| path.clone(), |range| format!("{path} {range}")));
        let Some(answer) = answer else {
            let _ = stream.write_all(
                b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return;
        };
        let mut head = format!(
            "HTTP/1.1 {} Recorded\r\nContent-Type: application/octet-stream\r\n\
             Content-Length: {}\r\nConnection: close\r\n",
            answer.status,
            answer.body.len()
        );
        for (name, value) in [
            ("Content-Range", &answer.content_range),
            ("ETag", &answer.edition),
            ("Last-Modified", &answer.last_modified),
        ] {
            if let Some(value) = value {
                head.push_str(&format!("{name}: {value}\r\n"));
            }
        }
        let _ = stream.write_all(format!("{head}\r\n").as_bytes());
        let _ = stream.write_all(&answer.body);
    }

    fn answer(&self, path: &str, range: Option<&str>) -> Option<Answer> {
        let mut changes = self.changes.lock().unwrap();
        if changes.silent.iter().any(|part| path.contains(part)) {
            return None;
        }
        let path = changes
            .instead
            .iter()
            .fold(path.to_owned(), |path, (from, to)| path.replace(from, to));
        let range = range.map(str::to_owned);
        let recorded = self.answers.get(&(path.clone(), range.clone()));
        let mut answer = match recorded {
            Some(answer) if answer.status != 404 || !changes.repeats => answer.clone(),
            _ if changes.repeats => self
                .answers
                .iter()
                .find(|((other, part), answer)| {
                    answer.status != 404 && *part == range && undated(other) == undated(&path)
                })
                .map(|(_, answer)| answer.clone())?,
            _ => return None,
        };
        if let Some((part, left)) = &mut changes.replaced
            && path.contains(part.as_str())
            && *left > 0
        {
            answer.edition = Some(format!("\"edition {left}\""));
            *left -= 1;
        }
        Some(answer)
    }

    /// The server with this stand-in and a clock that stands at noon of the day of the recording.
    pub fn server(&self) -> (GeoMcpServer, Arc<Hands>) {
        let hands = Arc::new(Hands::at(NOON));
        let at = url::Url::parse(&format!("http://{}/", self.addr)).expect("url");
        (GeoMcpServer::over(at, Arc::clone(&hands) as _), hands)
    }

    /// What was asked for since the last time this was called.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }

    /// Addresses that hold `part` stop answering.
    pub fn silence(&self, part: &str) {
        self.changes.lock().unwrap().silent.push(part.to_owned());
    }

    /// Every address answers again.
    pub fn end_the_silence(&self) {
        self.changes.lock().unwrap().silent.clear();
    }

    /// Addresses that hold `part` are answered as if they held `recorded`.
    pub fn answer_instead(&self, part: &str, recorded: &str) {
        let change = (part.to_owned(), recorded.to_owned());
        self.changes.lock().unwrap().instead.push(change);
    }

    /// Every month and year of a layer is answered with the one that was recorded.
    pub fn repeat_the_recorded_step(&self) {
        self.changes.lock().unwrap().repeats = true;
    }

    /// Each of the next `times` requests for an address that holds `part` finds another edition.
    pub fn replace(&self, part: &str, times: usize) {
        self.changes.lock().unwrap().replaced = Some((part.to_owned(), times));
    }
}
