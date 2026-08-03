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
}

/// Shortest token accepted.
///
/// 32 characters is 128 bits of hex. Below that a token is guessable at leisure
/// by anyone who finds the port, and the deployment *looks* authenticated —
/// which is worse than an obvious hole, because nobody goes looking.
pub const MINIMUM_TOKEN_LENGTH: usize = 32;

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
    pub tokens: Vec<String>,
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
    /// Browser origins accepted. Empty disables the check, which is correct for
    /// a server no browser talks to directly.
    pub allowed_origins: Vec<String>,
    /// How long to let in-flight requests finish after a shutdown signal.
    pub drain_timeout: Duration,
}

impl std::fmt::Debug for RemoteConfig {
    /// Never prints the tokens.
    ///
    /// The whole struct ends up in a startup log line in a lot of deployments,
    /// and `#[derive(Debug)]` here would put the credentials in it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteConfig")
            .field("bind", &self.bind)
            .field("tokens", &format_args!("{} configured", self.tokens.len()))
            .field("requests_per_second", &self.requests_per_second)
            .field("burst", &self.burst)
            .field("max_body_bytes", &self.max_body_bytes)
            .field("allowed_hosts", &self.allowed_hosts)
            .field("allowed_origins", &self.allowed_origins)
            .field("drain_timeout", &self.drain_timeout)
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
    /// | `TN_MCP_TOKEN` | *required*, comma-separated |
    /// | `TN_MCP_BIND` | `127.0.0.1:8080` |
    /// | `TN_MCP_RPS` | `10` |
    /// | `TN_MCP_BURST` | `20` |
    /// | `TN_MCP_MAX_BODY_BYTES` | `4194304` |
    /// | `TN_MCP_ALLOWED_HOSTS` | loopback only |
    /// | `TN_MCP_ALLOWED_ORIGINS` | none, check disabled |
    /// | `TN_MCP_DRAIN_SECONDS` | `20` |
    ///
    /// # Errors
    ///
    /// [`ConfigError`] if a token is missing or too short, or a value does not
    /// parse. Starting anyway with a default token is not an option this
    /// function offers.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::resolve(|key| std::env::var(key).ok())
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
        let tokens = split_list(get("TN_MCP_TOKEN").as_deref());
        if tokens.is_empty() {
            return Err(ConfigError::NoToken);
        }
        if let Some(weak) = tokens.iter().find(|t| t.len() < MINIMUM_TOKEN_LENGTH) {
            return Err(ConfigError::WeakToken {
                length: weak.len(),
                minimum: MINIMUM_TOKEN_LENGTH,
            });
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
            requests_per_second: number(&get, "TN_MCP_RPS", DEFAULT_RPS)?,
            burst: number(&get, "TN_MCP_BURST", DEFAULT_BURST)?,
            max_body_bytes: number(&get, "TN_MCP_MAX_BODY_BYTES", DEFAULT_MAX_BODY_BYTES)?,
            allowed_hosts,
            allowed_origins: split_list(get("TN_MCP_ALLOWED_ORIGINS").as_deref()),
            drain_timeout: Duration::from_secs(u64::from(number(
                &get,
                "TN_MCP_DRAIN_SECONDS",
                20_u32,
            )?)),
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

/// Split a comma-separated list, dropping blanks.
fn split_list(raw: Option<&str>) -> Vec<String> {
    raw.unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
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

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let owned: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |key| owned.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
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
