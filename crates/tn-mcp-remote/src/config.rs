//! What remote mode needs before it will start.
//!
//! Every default here is chosen so that the *unconfigured* outcome is the safe
//! one. A remote MCP server is a proxy onto four fragile ministry websites; the
//! failure that matters is not a crash, it is a server that quietly came up
//! open to the internet.

use std::net::SocketAddr;
use std::time::Duration;

/// Remote mode could not start.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// No token was configured.
    #[error(
        "remote mode requires at least one bearer token in TN_MCP_TOKEN. \
         Generate one with `openssl rand -hex 32`. There is no way to disable \
         authentication: the upstream portals are public, but this server is not."
    )]
    NoToken,
    /// A token was configured but is too weak to be worth having.
    #[error(
        "a token in TN_MCP_TOKEN is {length} characters; {minimum} is the minimum. \
         A guessable token is worse than an obvious hole because it looks solved."
    )]
    WeakToken {
        /// What was supplied.
        length: usize,
        /// What is required.
        minimum: usize,
    },
    /// `TN_MCP_BIND` was not an address.
    #[error("TN_MCP_BIND is not a socket address: {value}")]
    BadBind {
        /// What was supplied.
        value: String,
    },
    /// A numeric setting was not a number.
    #[error("{variable} is not a positive integer: {value}")]
    BadNumber {
        /// Which variable.
        variable: &'static str,
        /// What was supplied.
        value: String,
    },
    /// `TN_MCP_AUTH` was neither of the two modes.
    #[error(
        "TN_MCP_AUTH is `{value}`; the only values are `bearer` (the default) and `public`. \
         Refused rather than ignored: a typo that quietly kept the previous mode is how a \
         deployment ends up in one nobody chose."
    )]
    BadAuthMode {
        /// What was supplied.
        value: String,
    },
    /// An entry in `TN_MCP_ALLOWED_ORIGINS` is not an origin the edge can match.
    #[error(
        "TN_MCP_ALLOWED_ORIGINS has `{value}`, which is not an origin: write `null`, or a \
         scheme, host and port such as `https://app.example.org:443`, or `:*` for any port. \
         Refused rather than ignored: an entry the edge cannot read would be dropped, every \
         page it named refused, and the startup line would still say it was served."
    )]
    BadOrigin {
        /// What was supplied.
        value: String,
    },
    /// Public mode was asked for without the acknowledgement.
    #[error(
        "TN_MCP_AUTH=public also requires TN_MCP_PUBLIC_ACK={PUBLIC_ACKNOWLEDGEMENT}. \
         Public mode serves every request with no credential, to anyone who can route to \
         the port: the rate limiter becomes the only thing between the internet and four \
         fragile ministry websites. It exists because some hosted clients cannot carry a \
         bearer token at all. Two variables rather than one, so it cannot be reached by a \
         single stray line in a compose file."
    )]
    PublicWithoutAcknowledgement,
    /// The acknowledgement was set but the mode was not.
    #[error(
        "TN_MCP_PUBLIC_ACK is set but TN_MCP_AUTH is not `public`, so nothing is open and \
         nothing is disabled — the acknowledgement is not the switch. Set TN_MCP_AUTH=public \
         if that is what was meant, or remove TN_MCP_PUBLIC_ACK."
    )]
    AcknowledgementWithoutPublicMode,
    /// Both a public mode and tokens were configured.
    #[error(
        "TN_MCP_AUTH=public was set alongside {count} token(s) in TN_MCP_TOKEN. One of them \
         is not what was meant, and guessing which would either serve the world a deployment \
         that thinks it is authenticated, or reject the clients the tokens were issued for. \
         Remove one."
    )]
    PublicWithTokens {
        /// How many tokens were also configured.
        count: usize,
    },
    /// Tokens were configured in both `TN_MCP_TOKEN` and `TN_MCP_TOKEN_FILE`.
    #[error(
        "tokens were given in both TN_MCP_TOKEN and TN_MCP_TOKEN_FILE. Use one: the file \
         keeps the token out of the process environment, where `docker inspect` and \
         /proc/<pid>/environ show it."
    )]
    TokensInTwoPlaces,
    /// `TN_MCP_TOKEN_FILE` named a file that could not be read.
    #[error("TN_MCP_TOKEN_FILE names `{path}`, which could not be read: {reason}")]
    TokenFile {
        /// The path given.
        path: String,
        /// Why it could not be read.
        reason: String,
    },
    /// A token long enough, but made of too few different characters to be random.
    #[error(
        "a token in TN_MCP_TOKEN uses only {distinct} different characters; {minimum} is the \
         minimum. A random token does not repeat itself: generate one with \
         `openssl rand -hex 32`."
    )]
    RepetitiveToken {
        /// How many different characters it uses.
        distinct: usize,
        /// What is required.
        minimum: usize,
    },
}

/// Shortest token accepted.
///
/// 32 characters is 128 bits of hex. Below that a token is guessable at leisure
/// by anyone who finds the port, and the deployment *looks* authenticated —
/// which is worse than an obvious hole, because nobody goes looking.
pub const MINIMUM_TOKEN_LENGTH: usize = 32;

/// Fewest different characters a token may use.
///
/// Length alone let `aaaa…a`, thirty-two times, through (SEC-24). Eight is far below what
/// a random token has — 32 hex characters drawn at random use about 14 of the 16 — and
/// far above what a typed or patterned one does.
pub const MINIMUM_DISTINCT_TOKEN_CHARACTERS: usize = 8;

/// The exact value `TN_MCP_PUBLIC_ACK` must carry to open the server.
///
/// A fixed phrase rather than a boolean, deliberately. `=1`, `=true` and `=yes`
/// are all things that end up in an environment by copy-paste, by a templating
/// default, or by a variable meant for something else; this is not. Whoever
/// typed it read what it says.
pub const PUBLIC_ACKNOWLEDGEMENT: &str = "yes-serve-unauthenticated";

/// Everything remote mode reads from the environment.
#[derive(Clone)]
pub struct RemoteConfig {
    /// Where to listen.
    pub bind: SocketAddr,
    /// Accepted bearer tokens.
    ///
    /// A list rather than one value so a token can be rotated without a window
    /// in which no token works: add the new one, redeploy clients, drop the
    /// old one.
    ///
    /// Empty if and only if [`Self::public`] is set — [`Self::resolve`] refuses
    /// every other combination, so no reader has to work out which one wins.
    pub tokens: Vec<String>,
    /// Serve every request with no credential.
    ///
    /// Reachable only through two agreeing environment variables. See
    /// [`ConfigError::PublicWithoutAcknowledgement`] for what it costs and why
    /// it exists anyway.
    pub public: bool,
    /// Requests per second across the whole server, before `429`.
    pub requests_per_second: u32,
    /// How many requests may arrive at once without waiting.
    pub burst: u32,
    /// Largest accepted POST body. Enforced by rmcp while streaming, so a
    /// lying `Content-Length` does not get past it.
    pub max_body_bytes: usize,
    /// `Host` values accepted, as DNS-rebinding protection.
    ///
    /// rmcp defaults to loopback only. A deployment behind a real hostname must
    /// say so, which is the right way round: forgetting produces a refusal to
    /// serve, not an open relay.
    pub allowed_hosts: Vec<String>,
    /// Browser origins accepted. A request to `/mcp` carrying an `Origin` not listed here
    /// is refused with `403`; empty refuses every one, which is right for a server no
    /// browser page talks to directly. A request without an `Origin` — any client that
    /// is not a browser page — is not affected. Each entry has been checked to be one the
    /// edge can match (see `origins`).
    pub allowed_origins: Vec<String>,
    /// How long to let in-flight requests finish after a shutdown signal.
    pub drain_timeout: Duration,
    /// Whether `/readyz` shows its full report — version, auth mode, portals, counters —
    /// to a caller without a token in bearer mode. Off by default: such a probe gets the
    /// status alone, and a caller with a valid token, or anyone in public mode, gets the
    /// report (SEC-25).
    pub readyz_detail: bool,
    /// How many connections may be open at once; one more is closed as soon as it is
    /// accepted. [`MAX_CONNECTIONS`] unless a test changes it.
    pub max_connections: usize,
    /// How long a new connection may stay silent before it is closed, and how long the
    /// headers of a request may take to arrive. [`SLOW_CLIENT_TIMEOUT`] unless a test
    /// changes it.
    pub slow_client_timeout: Duration,
}

/// How many connections remote mode keeps open at once.
///
/// Until 2026-12-08 there was no limit, and no timeout on a connection that sent nothing:
/// the audit opened fifty that never spoke, and forty seconds later all fifty were still
/// held (SEC-17). One client could spend the file descriptors and memory of the process
/// without a token. 512 is far above what a deployment behind a proxy holds — the proxy
/// pools its connections — and far below what exhausts a process. Not an environment
/// variable: a limit that has to be found and set is a limit most deployments do not
/// have.
pub const MAX_CONNECTIONS: usize = 512;

/// How long a connection may send nothing, and how long a request's headers may take.
///
/// Ten seconds: a client that has opened a connection sends its request at once, and
/// one dribbling headers a byte at a time is the slow-loris pattern, not a slow network.
pub const SLOW_CLIENT_TIMEOUT: Duration = Duration::from_secs(10);

impl std::fmt::Debug for RemoteConfig {
    /// Never prints the tokens.
    ///
    /// The whole struct ends up in a startup log line in a lot of deployments,
    /// and `#[derive(Debug)]` here would put the credentials in it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteConfig")
            .field("bind", &self.bind)
            .field("auth", &if self.public { "public" } else { "bearer" })
            .field("tokens", &format_args!("{} configured", self.tokens.len()))
            .field("requests_per_second", &self.requests_per_second)
            .field("burst", &self.burst)
            .field("max_body_bytes", &self.max_body_bytes)
            .field("allowed_hosts", &self.allowed_hosts)
            .field("allowed_origins", &self.allowed_origins)
            .field("drain_timeout", &self.drain_timeout)
            .field("max_connections", &self.max_connections)
            .field("slow_client_timeout", &self.slow_client_timeout)
            .finish()
    }
}

/// Default listen address.
///
/// Loopback, not `0.0.0.0`. Exposing the port to a network is a deliberate act
/// that someone should have to type.
const DEFAULT_BIND: &str = "127.0.0.1:8080";

/// Default global rate limit.
///
/// Deliberately close to the *portals'* tolerance rather than to what this
/// process could serve. `tn-http` governs each portal at 2–4 rps, and a burst
/// of unthrottled probing has already taken the INS portal down once during
/// this project. The edge limit exists so a client cannot queue up work faster
/// than the slowest ministry can absorb it.
const DEFAULT_RPS: u32 = 10;
const DEFAULT_BURST: u32 = 20;

/// Default maximum request body, matching rmcp's own default.
const DEFAULT_MAX_BODY_BYTES: usize = 4 * 1024 * 1024;

impl RemoteConfig {
    /// Read the configuration from the environment.
    ///
    /// | Variable | Default |
    /// |---|---|
    /// | `TN_MCP_TOKEN` | *required* unless `TN_MCP_TOKEN_FILE` is set, comma-separated |
    /// | `TN_MCP_TOKEN_FILE` | unset; a file holding the tokens, comma- or line-separated |
    /// | `TN_MCP_READYZ_DETAIL` | unset; `1` shows the full `/readyz` report to anyone |
    /// | `TN_MCP_AUTH` | `bearer` |
    /// | `TN_MCP_PUBLIC_ACK` | unset; required by `TN_MCP_AUTH=public` |
    /// | `TN_MCP_BIND` | `127.0.0.1:8080` |
    /// | `TN_MCP_RPS` | `10` |
    /// | `TN_MCP_BURST` | `20` |
    /// | `TN_MCP_MAX_BODY_BYTES` | `4194304` |
    /// | `TN_MCP_ALLOWED_HOSTS` | loopback only |
    /// | `TN_MCP_ALLOWED_ORIGINS` | none: every request carrying an `Origin` is refused |
    /// | `TN_MCP_DRAIN_SECONDS` | `20` |
    ///
    /// # Errors
    ///
    /// [`ConfigError`] if a token is missing or too short, or a value does not
    /// parse. Starting anyway with a default token is not an option this
    /// function offers, and neither is inferring public mode from the absence
    /// of one.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::resolve_with(
            |key| std::env::var(key).ok(),
            |path| std::fs::read_to_string(path).map_err(|e| e.to_string()),
        )
    }

    /// [`Self::from_env`] with the environment injected.
    ///
    /// Separated so the rules above can be tested. Reading the real environment
    /// back would mean `set_var`, which is `unsafe` under edition 2024 and
    /// forbidden workspace-wide — and would race any other test doing the same.
    ///
    /// # Errors
    ///
    /// As [`Self::from_env`].
    pub fn resolve(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        Self::resolve_with(get, |path| {
            Err(format!("no file reader in this test ({path})"))
        })
    }

    /// [`Self::resolve`] with the reading of `TN_MCP_TOKEN_FILE` injected too.
    ///
    /// # Errors
    ///
    /// As [`Self::from_env`].
    pub fn resolve_with(
        get: impl Fn(&str) -> Option<String>,
        read_file: impl Fn(&str) -> Result<String, String>,
    ) -> Result<Self, ConfigError> {
        let mut tokens = split_list(get("TN_MCP_TOKEN").as_deref());
        if let Some(path) = get("TN_MCP_TOKEN_FILE").filter(|p| !p.trim().is_empty()) {
            if !tokens.is_empty() {
                return Err(ConfigError::TokensInTwoPlaces);
            }
            let text = read_file(path.trim()).map_err(|reason| ConfigError::TokenFile {
                path: path.trim().to_owned(),
                reason,
            })?;
            tokens = split_list(Some(&text.replace(['\n', '\r'], ",")));
        }
        let public = public_mode(&get)?;

        if public {
            // Not "ignore the tokens" and not "prefer the tokens". Either
            // choice serves a deployment that believes the other one, which is
            // the only outcome here that could go unnoticed.
            if !tokens.is_empty() {
                return Err(ConfigError::PublicWithTokens {
                    count: tokens.len(),
                });
            }
        } else {
            if tokens.is_empty() {
                return Err(ConfigError::NoToken);
            }
            if let Some(weak) = tokens.iter().find(|t| t.len() < MINIMUM_TOKEN_LENGTH) {
                return Err(ConfigError::WeakToken {
                    length: weak.len(),
                    minimum: MINIMUM_TOKEN_LENGTH,
                });
            }
            for token in &tokens {
                let distinct = token
                    .chars()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len();
                if distinct < MINIMUM_DISTINCT_TOKEN_CHARACTERS {
                    return Err(ConfigError::RepetitiveToken {
                        distinct,
                        minimum: MINIMUM_DISTINCT_TOKEN_CHARACTERS,
                    });
                }
            }
        }

        let raw_bind = get("TN_MCP_BIND").unwrap_or_else(|| DEFAULT_BIND.to_owned());
        let bind = raw_bind
            .parse()
            .map_err(|_| ConfigError::BadBind { value: raw_bind })?;

        let mut allowed_hosts = split_list(get("TN_MCP_ALLOWED_HOSTS").as_deref());
        if allowed_hosts.is_empty() {
            allowed_hosts = ["localhost", "127.0.0.1", "::1"]
                .iter()
                .map(|h| (*h).to_owned())
                .collect();
        }

        Ok(Self {
            bind,
            tokens,
            public,
            requests_per_second: number(&get, "TN_MCP_RPS", DEFAULT_RPS)?,
            burst: number(&get, "TN_MCP_BURST", DEFAULT_BURST)?,
            max_body_bytes: number(&get, "TN_MCP_MAX_BODY_BYTES", DEFAULT_MAX_BODY_BYTES)?,
            allowed_hosts,
            allowed_origins: origins(get("TN_MCP_ALLOWED_ORIGINS").as_deref())?,
            drain_timeout: Duration::from_secs(u64::from(number(
                &get,
                "TN_MCP_DRAIN_SECONDS",
                20_u32,
            )?)),
            max_connections: MAX_CONNECTIONS,
            slow_client_timeout: SLOW_CLIENT_TIMEOUT,
            readyz_detail: get("TN_MCP_READYZ_DETAIL")
                .is_some_and(|v| matches!(v.trim(), "1" | "true" | "yes")),
        })
    }

    /// Whether this configuration exposes the server beyond loopback.
    ///
    /// Not an error — plenty of deployments should — but it is logged at
    /// startup, because "I did not realise it was public" is the way this goes
    /// wrong.
    #[must_use]
    pub const fn is_publicly_bound(&self) -> bool {
        !self.bind.ip().is_loopback()
    }
}

/// Whether the two variables agree that this server should serve everyone.
///
/// Both must be present and both must be right. Either one alone is an error
/// rather than a default, in *both* directions:
///
/// - `TN_MCP_AUTH=public` without the acknowledgement is the deployment that
///   thinks it opened the server and did not, which fails safe but confusingly;
/// - the acknowledgement without the mode is the deployment that thinks the
///   acknowledgement *is* the switch, and would eventually reach for something
///   blunter when nothing happened.
///
/// Neither is a state anyone meant to be in, so neither is a state this starts
/// in.
fn public_mode(get: &impl Fn(&str) -> Option<String>) -> Result<bool, ConfigError> {
    let mode = get("TN_MCP_AUTH").unwrap_or_default();
    let mode = mode.trim();
    let acknowledged =
        get("TN_MCP_PUBLIC_ACK").is_some_and(|value| value.trim() == PUBLIC_ACKNOWLEDGEMENT);
    let acknowledgement_present =
        get("TN_MCP_PUBLIC_ACK").is_some_and(|value| !value.trim().is_empty());

    let asked_for_public = match mode {
        "" => false,
        m if m.eq_ignore_ascii_case("public") => true,
        m if m.eq_ignore_ascii_case("bearer") => false,
        other => {
            return Err(ConfigError::BadAuthMode {
                value: other.to_owned(),
            });
        }
    };

    match (asked_for_public, acknowledged) {
        (true, true) => Ok(true),
        (true, false) => Err(ConfigError::PublicWithoutAcknowledgement),
        // A wrong acknowledgement beside a non-public mode is caught here too:
        // it is set, so it was meant to do something, and it is doing nothing.
        (false, _) if acknowledgement_present => Err(ConfigError::AcknowledgementWithoutPublicMode),
        (false, _) => Ok(false),
    }
}

/// Split a comma-separated list, dropping blanks.
fn split_list(raw: Option<&str>) -> Vec<String> {
    raw.unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `TN_MCP_ALLOWED_ORIGINS`, each entry checked.
///
/// The edge's matcher (rmcp's) silently drops an entry it cannot parse — `app.example.org`
/// with no scheme, `*` — so a typo refused every page it meant to allow while the startup
/// line printed it as served (M10 review). An entry must be `null`, or
/// `http(s)://host:port`, or `http(s)://host:*`. The port is required: without one rmcp
/// matches any port, which is not what an entry that looks exact should mean, and the
/// documentation has always asked for it.
fn origins(raw: Option<&str>) -> Result<Vec<String>, ConfigError> {
    let entries = split_list(raw);
    for entry in &entries {
        if !is_origin(entry) {
            return Err(ConfigError::BadOrigin {
                value: entry.clone(),
            });
        }
    }
    Ok(entries)
}

/// Whether `entry` is `null`, or a scheme, a host and a port (or `*`).
fn is_origin(entry: &str) -> bool {
    if entry == "null" {
        return true;
    }
    let Some((scheme, rest)) = entry.split_once("://") else {
        return false;
    };
    if scheme != "http" && scheme != "https" {
        return false;
    }
    let Some((host, port)) = rest.rsplit_once(':') else {
        return false;
    };
    let host_ok = if let Some(inner) = host.strip_prefix('[') {
        inner.strip_suffix(']').is_some_and(|v6| {
            !v6.is_empty() && v6.chars().all(|c| c.is_ascii_hexdigit() || c == ':')
        })
    } else {
        !host.is_empty()
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
    };
    let port_ok = port == "*" || port.parse::<u16>().is_ok_and(|p| p > 0);
    host_ok && port_ok
}

/// Parse a numeric variable, or keep the default when it is absent.
fn number<T>(
    get: &impl Fn(&str) -> Option<String>,
    variable: &'static str,
    default: T,
) -> Result<T, ConfigError>
where
    T: std::str::FromStr,
{
    match get(variable) {
        None => Ok(default),
        Some(raw) if raw.trim().is_empty() => Ok(default),
        Some(raw) => raw.trim().parse().map_err(|_| ConfigError::BadNumber {
            variable,
            value: raw,
        }),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    const GOOD: &str = "0123456789abcdef0123456789abcdef";

    /// Tokens can come from a file, out of the process environment (SEC-24).
    #[test]
    fn a_token_file_is_read() {
        let config = RemoteConfig::resolve_with(
            |key| (key == "TN_MCP_TOKEN_FILE").then(|| "/run/secrets/tn".to_owned()),
            |path| {
                assert_eq!(path, "/run/secrets/tn");
                Ok(format!("{GOOD}\nfedcba9876543210fedcba9876543210\n"))
            },
        )
        .expect("a file of two tokens");
        assert_eq!(config.tokens.len(), 2);
        assert_eq!(config.tokens.first().map(String::as_str), Some(GOOD));

        let both = RemoteConfig::resolve_with(
            |key| match key {
                "TN_MCP_TOKEN" => Some(GOOD.to_owned()),
                "TN_MCP_TOKEN_FILE" => Some("/run/secrets/tn".to_owned()),
                _ => None,
            },
            |_| Ok(GOOD.to_owned()),
        )
        .unwrap_err();
        assert!(matches!(both, ConfigError::TokensInTwoPlaces), "{both}");

        let unreadable = RemoteConfig::resolve_with(
            |key| (key == "TN_MCP_TOKEN_FILE").then(|| "/nowhere".to_owned()),
            |_| Err("No such file or directory".to_owned()),
        )
        .unwrap_err();
        assert!(
            matches!(&unreadable, ConfigError::TokenFile { path, .. } if path == "/nowhere"),
            "{unreadable}"
        );
    }

    /// A long token made of a few characters repeated is refused (SEC-24).
    #[test]
    fn a_low_variety_token_is_refused() {
        for weak in ["a".repeat(32), "ab".repeat(16), "abcdefg".repeat(5)] {
            let err = RemoteConfig::resolve(|key| (key == "TN_MCP_TOKEN").then(|| weak.clone()))
                .unwrap_err();
            assert!(
                matches!(err, ConfigError::RepetitiveToken { .. }),
                "{weak}: {err}"
            );
        }
        assert!(
            RemoteConfig::resolve(|key| (key == "TN_MCP_TOKEN").then(|| GOOD.to_owned())).is_ok(),
            "a random-looking token is refused"
        );
    }

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let owned: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |key| owned.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
    }

    /// M10 review: an entry rmcp would silently drop is refused at start instead.
    #[test]
    fn an_origin_the_edge_cannot_read_is_refused() {
        for good in [
            "https://app.example.org:443",
            "http://localhost:3000",
            "https://app.example.org:*",
            "http://[::1]:8080",
            "null",
            "https://a.example:443, http://b.example:*",
        ] {
            let config = RemoteConfig::resolve(env(&[
                ("TN_MCP_TOKEN", GOOD),
                ("TN_MCP_ALLOWED_ORIGINS", good),
            ]));
            assert!(config.is_ok(), "{good} was refused");
        }
        for bad in [
            "app.example.org",
            "*",
            "https://app.example.org",
            "https://app.example.org/",
            "https://app.example.org:443/path",
            "ftp://app.example.org:21",
            "https://:443",
            "https://app.example.org:0",
            "https://app.example.org:99999",
            "https://ok.example:443, oops",
        ] {
            match RemoteConfig::resolve(env(&[
                ("TN_MCP_TOKEN", GOOD),
                ("TN_MCP_ALLOWED_ORIGINS", bad),
            ])) {
                Err(ConfigError::BadOrigin { .. }) => {}
                other => panic!("{bad} was not refused as an origin: {other:?}"),
            }
        }
    }

    #[test]
    fn no_token_means_no_server() {
        // The single most important property in this file. A remote server that
        // starts unauthenticated is the failure mode; everything else is a
        // detail.
        let err = RemoteConfig::resolve(env(&[])).unwrap_err();
        assert!(matches!(err, ConfigError::NoToken), "{err}");
        // And the message has to say how to fix it, or someone will go looking
        // for the flag that turns authentication off.
        assert!(err.to_string().contains("openssl rand"));
    }

    #[test]
    fn an_empty_token_variable_is_the_same_as_none() {
        // `TN_MCP_TOKEN=` in a compose file is a very easy thing to write.
        for blank in ["", "   ", ",,", " , "] {
            let err = RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", blank)])).unwrap_err();
            assert!(matches!(err, ConfigError::NoToken), "{blank:?}: {err}");
        }
    }

    #[test]
    fn a_short_token_is_refused_rather_than_accepted_quietly() {
        // A guessable token is worse than none, because the deployment looks
        // authenticated and nobody audits it again.
        let err = RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", "hunter2")])).unwrap_err();
        let ConfigError::WeakToken { length, minimum } = err else {
            panic!("expected WeakToken, got {err}");
        };
        assert_eq!(length, 7);
        assert_eq!(minimum, MINIMUM_TOKEN_LENGTH);
    }

    #[test]
    fn one_weak_token_in_a_list_fails_the_whole_list() {
        // Otherwise rotation becomes a way to smuggle a weak token in beside a
        // strong one.
        let err =
            RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", &format!("{GOOD},short"))])).unwrap_err();
        assert!(matches!(err, ConfigError::WeakToken { .. }), "{err}");
    }

    #[test]
    fn several_tokens_are_accepted_so_rotation_needs_no_downtime() {
        let second = "fedcba9876543210fedcba9876543210";
        let config =
            RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", &format!("{GOOD}, {second}"))])).unwrap();
        assert_eq!(config.tokens, [GOOD, second]);
    }

    #[test]
    fn the_default_bind_is_loopback() {
        // Exposing the port to a network should be something someone typed.
        let config = RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", GOOD)])).unwrap();
        assert!(config.bind.ip().is_loopback());
        assert!(!config.is_publicly_bound());
        assert_eq!(config.bind.port(), 8080);
    }

    #[test]
    fn a_public_bind_is_recognised_as_such() {
        let config = RemoteConfig::resolve(env(&[
            ("TN_MCP_TOKEN", GOOD),
            ("TN_MCP_BIND", "0.0.0.0:9000"),
        ]))
        .unwrap();
        assert!(config.is_publicly_bound());
    }

    #[test]
    fn the_default_host_allowlist_is_loopback_only() {
        // rmcp's DNS-rebinding protection. Forgetting to widen it produces a
        // refusal to serve, not an open relay — the right way round.
        let config = RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", GOOD)])).unwrap();
        assert_eq!(config.allowed_hosts, ["localhost", "127.0.0.1", "::1"]);
        assert!(config.allowed_origins.is_empty());
    }

    #[test]
    fn defaults_track_what_the_portals_can_absorb() {
        // Not what this process could serve. Unthrottled probing already took
        // the INS portal down once during this project.
        let config = RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", GOOD)])).unwrap();
        assert_eq!(config.requests_per_second, 10);
        assert_eq!(config.burst, 20);
        assert_eq!(config.max_body_bytes, 4 * 1024 * 1024);
        assert_eq!(config.drain_timeout, Duration::from_secs(20));
    }

    #[test]
    fn a_bad_address_is_reported_with_what_was_supplied() {
        let err = RemoteConfig::resolve(env(&[
            ("TN_MCP_TOKEN", GOOD),
            ("TN_MCP_BIND", "not-an-address"),
        ]))
        .unwrap_err();
        assert!(err.to_string().contains("not-an-address"), "{err}");
    }

    #[test]
    fn a_bad_number_names_the_variable() {
        // "is not a positive integer" without the name is a scavenger hunt
        // across eight variables.
        let err = RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", GOOD), ("TN_MCP_RPS", "lots")]))
            .unwrap_err();
        assert!(err.to_string().contains("TN_MCP_RPS"), "{err}");
        assert!(err.to_string().contains("lots"), "{err}");
    }

    #[test]
    fn debug_never_prints_a_token() {
        // This struct ends up in a startup log line often enough that a derived
        // Debug would be a credential leak.
        let config = RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", GOOD)])).unwrap();
        let rendered = format!("{config:?}");
        assert!(!rendered.contains(GOOD), "{rendered}");
        assert!(rendered.contains("1 configured"), "{rendered}");
        assert!(rendered.contains("bearer"), "{rendered}");
    }

    // ------------------------------------------------ public mode

    #[test]
    fn the_default_is_still_authenticated() {
        // The property every test below is here to avoid weakening. Adding a
        // public mode must not make the *absence* of configuration mean
        // anything new.
        let config = RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", GOOD)])).unwrap();
        assert!(!config.public);
        assert_eq!(config.tokens, [GOOD]);

        let err = RemoteConfig::resolve(env(&[])).unwrap_err();
        assert!(matches!(err, ConfigError::NoToken), "{err}");
    }

    #[test]
    fn public_mode_needs_both_variables_and_says_so_from_either_side() {
        // Half-configured in one direction: the operator believes the server is
        // open and it is not.
        let err = RemoteConfig::resolve(env(&[("TN_MCP_AUTH", "public")])).unwrap_err();
        assert!(
            matches!(err, ConfigError::PublicWithoutAcknowledgement),
            "{err}"
        );
        let message = err.to_string();
        assert!(message.contains("TN_MCP_PUBLIC_ACK"), "{message}");
        assert!(message.contains(PUBLIC_ACKNOWLEDGEMENT), "{message}");

        // And in the other: the operator believes the acknowledgement is the
        // switch. Silently doing nothing is how they reach for something worse.
        let err = RemoteConfig::resolve(env(&[
            ("TN_MCP_TOKEN", GOOD),
            ("TN_MCP_PUBLIC_ACK", PUBLIC_ACKNOWLEDGEMENT),
        ]))
        .unwrap_err();
        assert!(
            matches!(err, ConfigError::AcknowledgementWithoutPublicMode),
            "{err}"
        );
        assert!(err.to_string().contains("TN_MCP_AUTH"), "{err}");
    }

    #[test]
    fn the_acknowledgement_is_a_phrase_that_nothing_sets_by_accident() {
        // The reason it is not a boolean. Every one of these appears in real
        // environments for other reasons.
        for near_miss in [
            "1",
            "true",
            "yes",
            "y",
            "on",
            "YES-SERVE-UNAUTHENTICATED",
            " ",
        ] {
            let err = RemoteConfig::resolve(env(&[
                ("TN_MCP_AUTH", "public"),
                ("TN_MCP_PUBLIC_ACK", near_miss),
            ]))
            .unwrap_err();
            assert!(
                matches!(err, ConfigError::PublicWithoutAcknowledgement),
                "{near_miss:?} was accepted: {err}"
            );
        }
    }

    #[test]
    fn both_agreeing_opens_the_server_and_leaves_everything_else_alone() {
        let config = RemoteConfig::resolve(env(&[
            ("TN_MCP_AUTH", "public"),
            ("TN_MCP_PUBLIC_ACK", PUBLIC_ACKNOWLEDGEMENT),
        ]))
        .unwrap();

        assert!(config.public);
        assert!(config.tokens.is_empty());
        // The limiter is what stands in front of the portals once the token is
        // gone, so its defaults matter more here than anywhere else.
        assert_eq!(config.requests_per_second, 10);
        assert_eq!(config.burst, 20);
        assert!(
            config.bind.ip().is_loopback(),
            "still not exposed by itself"
        );
    }

    #[test]
    fn public_mode_beside_a_token_is_refused_rather_than_one_of_them_winning() {
        // Ignoring the token serves the world a deployment that believes it is
        // authenticated. Preferring the token rejects every client the public
        // mode was turned on for. Both are silent; this is not.
        let err = RemoteConfig::resolve(env(&[
            ("TN_MCP_AUTH", "public"),
            ("TN_MCP_PUBLIC_ACK", PUBLIC_ACKNOWLEDGEMENT),
            ("TN_MCP_TOKEN", GOOD),
        ]))
        .unwrap_err();
        let ConfigError::PublicWithTokens { count } = err else {
            panic!("expected PublicWithTokens, got {err}");
        };
        assert_eq!(count, 1);
    }

    #[test]
    fn an_unrecognised_auth_mode_is_fatal_rather_than_a_silent_fallback() {
        // `TN_MCP_TRANSPORT` falls back on a typo because its safe direction is
        // stdio. This variable has no safe direction to fall back *to*: silently
        // keeping bearer would strand a client nobody could debug, and silently
        // choosing public is unthinkable. So it refuses.
        for typo in ["publik", "none", "off", "open", "Bearer token"] {
            let err = RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", GOOD), ("TN_MCP_AUTH", typo)]))
                .unwrap_err();
            let ConfigError::BadAuthMode { value } = err else {
                panic!("{typo:?} did not produce BadAuthMode: {err}");
            };
            assert_eq!(value, typo);
        }
    }

    #[test]
    fn spelling_bearer_out_loud_is_the_same_as_leaving_it_alone() {
        for spelling in ["bearer", "BEARER", "Bearer", " bearer "] {
            let config =
                RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", GOOD), ("TN_MCP_AUTH", spelling)]))
                    .unwrap();
            assert!(!config.public, "{spelling}");
        }
    }

    #[test]
    fn debug_says_which_mode_without_needing_the_token_count_read_as_a_hint() {
        // `0 configured` is true of a public server and of one that rejects
        // everything. The mode is printed so the two are never inferred from
        // the same number.
        let config = RemoteConfig::resolve(env(&[
            ("TN_MCP_AUTH", "public"),
            ("TN_MCP_PUBLIC_ACK", PUBLIC_ACKNOWLEDGEMENT),
        ]))
        .unwrap();
        let rendered = format!("{config:?}");
        assert!(rendered.contains("public"), "{rendered}");
    }
}

/// Which transport a binary was asked for.
///
/// Lives here rather than in a server crate because every binary in the family
/// makes the same choice, and two of them do not depend on the CKAN crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// JSON-RPC over stdin and stdout. The default, and the primary install
    /// story per `TRANSPORTS.md`.
    Stdio,
    /// Streamable HTTP, for team and remote deployments.
    ///
    /// **Not** HTTP+SSE, which is deprecated in the current specification and
    /// excluded by the transport strategy.
    Http,
}

impl Transport {
    /// Read `TN_MCP_TRANSPORT`, defaulting to stdio.
    #[must_use]
    pub fn from_env() -> Self {
        Self::decide(std::env::var("TN_MCP_TRANSPORT").ok().as_deref())
    }

    /// The decision itself, separated from how it is obtained.
    ///
    /// An environment variable rather than a command-line flag: there is no
    /// argument parser in this workspace, remote mode is configured entirely by
    /// environment already, and a container passes environment more naturally
    /// than argv.
    ///
    /// An unrecognised value falls back to stdio. That direction matters — the
    /// fallback must be the mode that cannot be exposed to a network by
    /// accident, so a typo costs a confusing startup rather than an open port.
    #[must_use]
    pub fn decide(requested: Option<&str>) -> Self {
        match requested {
            Some(value) if value.eq_ignore_ascii_case("http") => Self::Http,
            _ => Self::Stdio,
        }
    }
}

#[cfg(test)]
mod transport_tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::Transport;

    #[test]
    fn the_default_is_stdio() {
        assert_eq!(Transport::decide(None), Transport::Stdio);
    }

    #[test]
    fn http_is_recognised_however_it_is_spelled() {
        for spelling in ["http", "HTTP", "Http"] {
            assert_eq!(
                Transport::decide(Some(spelling)),
                Transport::Http,
                "{spelling}"
            );
        }
    }

    #[test]
    fn anything_unrecognised_falls_back_to_stdio_not_to_http() {
        // The direction is the point. A typo must cost a confusing startup, not
        // an open port.
        for value in ["", "htp", "streamable", "sse", "stdio", "true", "1"] {
            assert_eq!(Transport::decide(Some(value)), Transport::Stdio, "{value}");
        }
    }
}
