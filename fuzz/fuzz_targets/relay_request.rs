//! What the relay makes of a caller's request (#699): the JSON, the address in it, and whether
//! that address is one it reads.
//!
//! Whatever the bytes are, an address that is admitted is on a site of the recorded lists, over
//! `http` or `https`, on that scheme's own port or one the client then refuses, and holds no
//! user name. The address checked is the address the client would ask for.
#![no_main]

use std::sync::OnceLock;

use tn_relay::Sites;
use tn_relay::sites::read_request;

static SITES: OnceLock<Sites> = OnceLock::new();

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    // Built outside the limit on memory, which is for one request.
    let sites = SITES.get_or_init(|| Sites::recorded("https://example.org/").expect("clients"));
    tn_fuzz::contained(|| {
        // Half of the inputs are a whole request, the other half an address put into one.
        let Some((kind, rest)) = data.split_first() else {
            return;
        };
        let wrapped;
        let body = if kind % 2 == 0 {
            rest
        } else {
            let address = String::from_utf8_lossy(rest);
            wrapped = serde_json::json!({ "url": address }).to_string();
            wrapped.as_bytes()
        };
        let Ok((request, url)) = read_request(body) else {
            return;
        };
        assert_eq!(request.url, url.as_str(), "checked and asked for alike");
        if let Ok((host, _)) = sites.admit(&url) {
            assert!(tn_http::relay::relayed_hosts().contains(&host), "{url}");
            assert_eq!(url.host_str(), Some(host));
            assert!(matches!(url.scheme(), "http" | "https"), "{url}");
            assert!(url.username().is_empty() && url.password().is_none());
        }
    });
});
