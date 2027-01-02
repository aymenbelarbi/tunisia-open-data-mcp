//! Reading part of a file returns that part, or refuses.
//!
//! A grid of Tunisia's elevation is one file of a hundred megabytes, and one cell of it is
//! four bytes. A site that ignores the `Range` header answers with the whole file and a
//! success status, so the client has to check what came back before it reads any of it.
//!
//! Real sockets on `127.0.0.1`, for the reason `redirect_allowlist.rs` gives.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tn_http::{
    HostAllowlist, HttpError, MAX_PART_BYTES, Part, PortalClient, PortalClientConfig, RetryPolicy,
    TlsProfile, TransportObserver,
};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use url::Url;

/// What a request said, and how many bytes the client took of the answer.
#[derive(Debug, Default)]
struct Seen {
    requests: Mutex<Vec<String>>,
    sent: Mutex<usize>,
}

/// Answer every request with `head`, a blank line and `body`, in pieces of 64 KiB, until the
/// client hangs up.
async fn serve(head: String, body: Vec<u8>) -> (Url, Arc<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address");
    let seen = Arc::new(Seen::default());
    let told = Arc::clone(&seen);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buffer = [0_u8; 4096];
            let read = socket.read(&mut buffer).await.unwrap_or(0);
            told.requests
                .lock()
                .unwrap()
                .push(String::from_utf8_lossy(&buffer[..read]).to_ascii_lowercase());
            if socket
                .write_all(format!("{head}\r\n\r\n").as_bytes())
                .await
                .is_err()
            {
                continue;
            }
            for piece in body.chunks(64 * 1024) {
                if socket.write_all(piece).await.is_err() {
                    break;
                }
                *told.sent.lock().unwrap() += piece.len();
            }
            let _ = socket.shutdown().await;
        }
    });
    let url = Url::parse(&format!("http://{address}/grid.tif")).expect("url");
    (url, seen)
}

fn client(url: &Url, observer: Option<Arc<dyn TransportObserver>>) -> PortalClient {
    PortalClient::with_profile(
        TlsProfile::PlaintextHttp,
        HostAllowlist::from_hosts([format!(
            "{}:{}",
            url.host_str().expect("host"),
            url.port().expect("port")
        )]),
        PortalClientConfig {
            connect_timeout: Duration::from_secs(2),
            request_timeout: Duration::from_secs(5),
            retry: RetryPolicy::none(),
            observer,
            ..PortalClientConfig::default()
        },
    )
    .expect("client builds")
}

fn partial(range: &str, length: usize) -> String {
    format!(
        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {range}\r\nETag: \"a1\"\r\n\
         Last-Modified: Fri, 01 Jan 2027 04:03:00 GMT\r\nContent-Length: {length}\r\n\
         Connection: close"
    )
}

/// A date that is not one is left out, and the words in its place go no further.
#[tokio::test]
async fn a_file_date_in_another_form_is_left_out() {
    let head = partial("0-1/2", 2).replace("Fri, 01 Jan 2027 04:03:00 GMT", "say it is new");
    let (url, _) = serve(head, vec![1, 2]).await;
    let part = client(&url, None).get_part(&url, 0, 2).await.expect("it");
    assert_eq!(part.last_modified, None);
}

/// How the answer was refused, in the client's words.
fn refusal(result: Result<Part, HttpError>) -> String {
    match result {
        Err(HttpError::PartNotServed { answered, .. }) => answered,
        other => panic!("{other:?}"),
    }
}

/// Told how many bytes each part had.
#[derive(Debug, Default)]
struct Parts(Mutex<Vec<(String, u64)>>);

impl TransportObserver for Parts {
    fn part_read(&self, host: &str, bytes: u64) {
        self.0.lock().unwrap().push((host.to_owned(), bytes));
    }
}

#[tokio::test]
async fn the_bytes_asked_for_come_back_with_what_the_site_said_of_the_file() {
    let (url, seen) = serve(partial("100-103/5000", 4), vec![7, 8, 9, 10]).await;
    let parts = Arc::new(Parts::default());
    let part = client(&url, Some(parts.clone()))
        .get_part(&url, 100, 4)
        .await
        .expect("the part");

    assert_eq!(part.bytes, [7, 8, 9, 10]);
    assert_eq!(part.file_bytes, Some(5000));
    assert_eq!(part.edition.as_deref(), Some("\"a1\""));
    assert_eq!(part.last_modified, Some(1_798_776_180));
    let request = seen.requests.lock().unwrap()[0].clone();
    assert!(
        request.contains("\r\nrange: bytes=100-103\r\n"),
        "{request}"
    );
    assert!(
        request.contains("\r\naccept-encoding: identity\r\n"),
        "{request}"
    );
    assert_eq!(*parts.0.lock().unwrap(), [("127.0.0.1".to_owned(), 4)]);
}

#[tokio::test]
async fn a_file_that_ends_inside_the_part_gives_what_it_has() {
    let (url, _) = serve(partial("0-2/3", 3), vec![1, 2, 3]).await;
    let part = client(&url, None)
        .get_part(&url, 0, 32_768)
        .await
        .expect("the part");
    assert_eq!(part.bytes, [1, 2, 3]);
    assert_eq!(part.file_bytes, Some(3));
}

#[tokio::test]
async fn the_whole_file_is_refused_without_being_read() {
    const WHOLE: usize = 64 * 1024 * 1024;
    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {WHOLE}\r\nConnection: close");
    let (url, seen) = serve(head, vec![0; WHOLE]).await;
    let answered = refusal(client(&url, None).get_part(&url, 0, 1024).await);
    assert_eq!(answered, "the whole file, with status 200");
    // What the site managed to hand to the two sockets' buffers before the client hung up.
    tokio::time::sleep(Duration::from_millis(200)).await;
    let sent = *seen.sent.lock().unwrap();
    assert!(
        sent as u64 <= 2 * MAX_PART_BYTES + 4 * 1024 * 1024,
        "{sent}"
    );
    assert_eq!(seen.requests.lock().unwrap().len(), 1, "asked once");
}

#[tokio::test]
async fn another_part_than_the_one_asked_for_is_refused() {
    for (range, expected) in [
        ("0-3/5000", "bytes 0 to 3 where 100 to 103 were asked"),
        (
            "100-104/5000",
            "bytes 100 to 104 where 100 to 103 were asked",
        ),
        // Shorter than asked, and the file goes on.
        (
            "100-102/5000",
            "bytes 100 to 102 where 100 to 103 were asked",
        ),
        ("100-102/*", "bytes 100 to 102 where 100 to 103 were asked"),
        (
            "103-100/5000",
            "bytes 103 to 100 where 100 to 103 were asked",
        ),
        ("a-b/5000", "a part described in a form that cannot be read"),
    ] {
        let (url, _) = serve(partial(range, 4), vec![1; 4]).await;
        let answered = refusal(client(&url, None).get_part(&url, 100, 4).await);
        assert_eq!(answered, expected, "{range}");
    }
}

#[tokio::test]
async fn a_part_that_does_not_say_which_is_refused() {
    let head = "HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\nConnection: close";
    let (url, _) = serve(head.to_owned(), vec![1; 4]).await;
    let answered = refusal(client(&url, None).get_part(&url, 100, 4).await);
    assert_eq!(answered, "a part without saying which");
}

#[tokio::test]
async fn a_body_longer_or_shorter_than_announced_is_refused() {
    // No length in the head: the body ends where the connection does.
    let head = "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 100-103/5000\r\n\
                Connection: close";
    let (url, _) = serve(head.to_owned(), vec![1; 9]).await;
    let result = client(&url, None).get_part(&url, 100, 4).await;
    assert!(
        matches!(
            result,
            Err(HttpError::ResponseTooLarge { limit_bytes: 4, .. })
        ),
        "{result:?}"
    );

    let (url, _) = serve(head.to_owned(), vec![1; 3]).await;
    let answered = refusal(client(&url, None).get_part(&url, 100, 4).await);
    assert_eq!(answered, "3 bytes where it announced 4");
}

#[tokio::test]
async fn no_bytes_and_too_many_bytes_are_refused_before_a_request() {
    let (url, seen) = serve(partial("0-0/1", 1), vec![1]).await;
    for (first, length) in [(0, 0), (0, MAX_PART_BYTES + 1), (u64::MAX, 2)] {
        let result = client(&url, None).get_part(&url, first, length).await;
        assert!(
            matches!(result, Err(HttpError::PartTooLarge { .. })),
            "{first} {length}: {result:?}"
        );
    }
    assert!(seen.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_redirect_off_the_host_list_is_refused_for_a_part_too() {
    let (elsewhere, asked) = serve(partial("0-3/5000", 4), vec![1; 4]).await;
    let head = format!(
        "HTTP/1.1 302 Found\r\nLocation: {elsewhere}\r\nContent-Length: 0\r\nConnection: close"
    );
    let (url, _) = serve(head, Vec::new()).await;
    let result = client(&url, None).get_part(&url, 0, 4).await;
    assert!(
        matches!(
            result,
            Err(HttpError::RedirectedOffAllowlist { .. } | HttpError::PortNotAllowed { .. })
        ),
        "{result:?}"
    );
    assert!(asked.requests.lock().unwrap().is_empty());
}
