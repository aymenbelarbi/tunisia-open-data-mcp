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
    /// A numeric setting was outside the range it may have.
    #[error("{variable} is {value}; it must be a whole number from {least} to {most}")]
    OutOfRange {
        /// Which variable.
        variable: &'static str,
        /// What was supplied.
        value: String,
        /// The smallest value accepted.
        least: u32,
        /// The largest value accepted.
        most: u32,
    },
    /// A setting of stdio mode was not a whole number of seconds in its range.
    #[error("{variable} must be a whole number of seconds from 0 to {most}, not `{value}`")]
    BadSeconds {
        /// Which variable.
        variable: &'static str,
        /// The most it may be.
        most: u32,
        /// What was supplied.
        value: String,
    },
    /// `TN_MCP_AUTH` was not `bearer`.
    #[error(
        "TN_MCP_AUTH is `{value}`; the only value is `bearer` (the default: static tokens and \
         OAuth access tokens are both bearer tokens). Refused rather than ignored: a typo that \
         quietly kept the previous mode is \
         how a deployment ends up in one nobody chose."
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
    /// A setting of the removed public (no-credential) mode was present.
    #[error(
        "{variable} is set, but public mode (serving every request with no credential) was \
         removed before the first release and no longer exists. Remove {variable} and give \
         the server a bearer token in TN_MCP_TOKEN or TN_MCP_TOKEN_FILE. A client that cannot \
         send a bearer token cannot reach this server."
    )]
    PublicModeRemoved {
        /// Which of the removed settings was present.
        variable: &'static str,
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
    /// A token that is a known placeholder, such as the one in an example file.
    #[error(
        "a token in TN_MCP_TOKEN or TN_MCP_TOKEN_FILE contains `{marker}`, which marks a \
         placeholder from an example file or a template, not a secret. A value anyone can read \
         in a repository grants access to this server. Generate a real one with \
         `openssl rand -hex 32`."
    )]
    PlaceholderToken {
        /// Which known placeholder text it contains.
        marker: &'static str,
    },
    /// Two tokens carry the same label.
    #[error(
        "the label `{label}` is used by two tokens. A label names one holder in the logs, so \
         two tokens sharing it would hide which of them was used."
    )]
    DuplicateTokenLabel {
        /// The label that appears twice.
        label: String,
    },
    /// The OAuth settings are incomplete, mixed with static tokens, or not usable.
    #[error(transparent)]
    Oauth(#[from] crate::oauth::OauthSettingsError),
    /// OAuth mode would listen beyond loopback, and nothing says that TLS is in front.
    #[error(
        "OAuth mode does not listen on {bind} as it stands. That address is not loopback and this \
         server speaks plain HTTP, so an access token could cross a network unencrypted. Either \
         set TN_MCP_BIND to a loopback address, such as 127.0.0.1:8080, with the TLS proxy on \
         this host, or put a proxy that ends TLS in front of this listener, keep the hop between \
         the two private, and set TN_MCP_TLS_AT_PROXY=1 to say so."
    )]
    OauthWithoutTls {
        /// The address it was to listen on.
        bind: SocketAddr,
    },
    /// `TN_MCP_TLS_AT_PROXY` was not `1`.
    #[error(
        "TN_MCP_TLS_AT_PROXY is `{value}`; the only value is `1`, which states that a proxy ends \
         TLS in front of this server. Leave it unset otherwise."
    )]
    BadTlsAtProxy {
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

/// Fewest different characters a token may use.
///
/// Length alone let `aaaa…a`, thirty-two times, through (SEC-24). Eight is far below what
/// a random token has — 32 hex characters drawn at random use about 14 of the 16 — and
/// far above what a typed or patterned one does.
pub const MINIMUM_DISTINCT_TOKEN_CHARACTERS: usize = 8;

/// Text no real token contains, found in the placeholders of example files and templates
/// (#248). Compared in lower case. A safety net only: the example ships no token at all, and
/// a random hex token cannot contain any of these.
pub const PLACEHOLDER_TOKEN_MARKERS: [&str; 7] = [
    "replace-me",
    "replace_me",
    "change-me",
    "change_me",
    "changeme",
    "your-token",
    "your_token",
];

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
    /// Empty only in OAuth mode: [`Self::resolve`] refuses any other start without one.
    /// There is no mode that serves without a credential.
    pub tokens: Vec<String>,
    /// The label of each token, in the same order: what logs name instead of the token.
    /// See [`crate::tokens`] for how one is given.
    pub token_labels: Vec<String>,
    /// The file the tokens came from, if they came from `TN_MCP_TOKEN_FILE`. The edge
    /// re-reads it when it changes; tokens from the environment need a restart.
    pub token_file: Option<String>,
    /// How often the token file is looked at for a change.
    pub token_reload_interval: Duration,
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
    /// is refused with `403`; empty refuses every page on another site, which is right for
    /// a server no browser page talks to directly. Two requests are not affected: one
    /// without an `Origin` — any client that is not a browser page — and one whose `Origin`
    /// is the loopback address it was sent to, which is this server itself (ADR-0019).
    /// Each entry has been checked to be one the edge can match (see `origins`).
    pub allowed_origins: Vec<String>,
    /// How long to let in-flight requests finish after a shutdown signal.
    pub drain_timeout: Duration,
    /// Whether `/readyz` shows its full report — version, auth mode, portals, counters —
    /// to a caller without a token. Off by default: such a probe gets the status alone,
    /// and a caller with a valid token gets the report (SEC-25).
    pub readyz_detail: bool,
    /// How many connections may be open at once; one more is closed as soon as it is
    /// accepted. [`MAX_CONNECTIONS`] unless a test changes it.
    pub max_connections: usize,
    /// How long a new connection may stay silent before it is closed, and how long the
    /// headers of a request may take to arrive. [`SLOW_CLIENT_TIMEOUT`] unless a test
    /// changes it.
    pub slow_client_timeout: Duration,
    /// How long a request body may take to arrive whole, counted from the end of its
    /// headers (#297). Server work after the body is in is not counted.
    /// [`DEFAULT_BODY_SECONDS`] seconds unless `TN_MCP_BODY_SECONDS` or a test changes it.
    pub body_timeout: Duration,
    /// Whether `initialize` opens a session. On unless `TN_MCP_LEGACY_SESSIONS` is `0`. A
    /// request of `2026-07-28` never has one, whatever this says.
    pub legacy_sessions: bool,
    /// How long a session may serve nothing before it is ended. [`DEFAULT_SESSION_IDLE_SECS`]
    /// seconds unless `TN_MCP_SESSION_IDLE_SECS` or a test changes it.
    pub session_idle: Duration,
    /// How many sessions may be open at once. [`DEFAULT_SESSION_MAX`] unless
    /// `TN_MCP_SESSION_MAX` changes it.
    pub session_max: usize,
    /// How long after a client opened its session's stream it is sent a `ping`, and how long
    /// after each answer the next. Zero sends none. [`DEFAULT_PING_INTERVAL_SECS`] seconds
    /// unless `TN_MCP_PING_INTERVAL_SECS` or a test changes it.
    pub ping_interval: Duration,
    /// How many pings in a row may go unanswered in a session before it is ended. Zero never
    /// ends one for that. [`DEFAULT_PING_MISSES`] unless `TN_MCP_PING_MISSES` changes it.
    pub ping_misses: u32,
    /// OAuth mode, when it is on: access tokens of this issuer are accepted, and no static
    /// token is ([`crate::oauth`]).
    pub oauth: Option<crate::oauth::OauthConfig>,
    /// The operator's statement that a proxy ends TLS in front of this listener and that the
    /// hop between the two is private. OAuth mode needs it to listen beyond loopback
    /// (ADR-0021); static tokens make no use of it.
    pub tls_at_proxy: bool,
}

/// Default idle time of a session, in seconds: five minutes.
pub const DEFAULT_SESSION_IDLE_SECS: u32 = 300;

/// Default number of sessions open at once: half of [`MAX_CONNECTIONS`], since a client of an
/// earlier revision may hold one connection for its stream and use another for its calls.
pub const DEFAULT_SESSION_MAX: u32 = 256;

/// Default time between the pings of a session, in seconds.
pub const DEFAULT_PING_INTERVAL_SECS: u32 = 60;

/// Default number of unanswered pings in a row that end a session.
pub const DEFAULT_PING_MISSES: u32 = 3;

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

/// How often the token file is checked for a change, so a removed token is refused within
/// 30 seconds with room to spare (ADR-0007, #219). A stat call per interval is all it costs.
pub const TOKEN_RELOAD_INTERVAL: Duration = Duration::from_secs(5);

/// How long a connection may send nothing, and how long a request's headers may take.
///
/// Ten seconds: a client that has opened a connection sends its request at once, and
/// one dribbling headers a byte at a time is the slow-loris pattern, not a slow network.
pub const SLOW_CLIENT_TIMEOUT: Duration = Duration::from_secs(10);

/// Default total time for a request body to arrive, in seconds.
///
/// The idle limit ([`SLOW_CLIENT_TIMEOUT`]) cuts off a body that stops; this cuts off one
/// that trickles. Thirty seconds lets the 4 MiB default body arrive at about 140 KiB/s, far
/// below any link a client of this server uses, and a normal request is a few kilobytes. A
/// first value, not a measured one: the owner sets it after seeing real request sizes and
/// durations, with `TN_MCP_BODY_SECONDS`.
pub const DEFAULT_BODY_SECONDS: u32 = 30;

impl std::fmt::Debug for RemoteConfig {
    /// Never prints the tokens.
    ///
    /// The whole struct ends up in a startup log line in a lot of deployments,
    /// and `#[derive(Debug)]` here would put the credentials in it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteConfig")
            .field("bind", &self.bind)
            .field(
                "auth",
                &if self.oauth.is_some() {
                    "oauth"
                } else {
                    "bearer"
                },
            )
            .field("tokens", &format_args!("{} configured", self.tokens.len()))
            .field("requests_per_second", &self.requests_per_second)
            .field("burst", &self.burst)
            .field("max_body_bytes", &self.max_body_bytes)
            .field("allowed_hosts", &self.allowed_hosts)
            .field("allowed_origins", &self.allowed_origins)
            .field("drain_timeout", &self.drain_timeout)
            .field("max_connections", &self.max_connections)
            .field("slow_client_timeout", &self.slow_client_timeout)
            .field("body_timeout", &self.body_timeout)
            .field("legacy_sessions", &self.legacy_sessions)
            .field("session_idle", &self.session_idle)
            .field("session_max", &self.session_max)
            .field("ping_interval", &self.ping_interval)
            .field("ping_misses", &self.ping_misses)
            .field("tls_at_proxy", &self.tls_at_proxy)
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
    /// | `TN_MCP_READYZ_DETAIL` | unset; `1`, `true` or `yes` shows the full `/readyz` report to anyone |
    /// | `TN_MCP_AUTH` | `bearer`, the only value; `public` is refused, it was removed |
    /// | `TN_MCP_BIND` | `127.0.0.1:8080` |
    /// | `TN_MCP_RPS` | `10` |
    /// | `TN_MCP_BURST` | `20` |
    /// | `TN_MCP_MAX_BODY_BYTES` | `4194304` |
    /// | `TN_MCP_ALLOWED_HOSTS` | loopback only |
    /// | `TN_MCP_ALLOWED_ORIGINS` | none: a request carrying an `Origin` is refused, except one whose `Origin` is the loopback address it was sent to (ADR-0019) |
    /// | `TN_MCP_DRAIN_SECONDS` | `20` |
    /// | `TN_MCP_BODY_SECONDS` | `30`; how long a request body may take to arrive, zero refused |
    /// | `TN_MCP_LEGACY_SESSIONS` | on; `0` serves clients of earlier revisions without sessions |
    /// | `TN_MCP_SESSION_IDLE_SECS` | `300`, from 10 to 86400 |
    /// | `TN_MCP_SESSION_MAX` | `256`, from 1 to 65536 |
    /// | `TN_MCP_PING_INTERVAL_SECS` | `60`, from 0 to 86400; `0` sends no ping |
    /// | `TN_MCP_PING_MISSES` | `3`, from 0 to 100; `0` never ends a session for its unanswered pings |
    /// | `TN_MCP_OAUTH_ISSUER` | unset; the authorization server whose access tokens are accepted, instead of static tokens |
    /// | `TN_MCP_OAUTH_RESOURCE` | required with the issuer; this server's own URI |
    /// | `TN_MCP_OAUTH_JWKS_URL` | found from the issuer's metadata |
    /// | `TN_MCP_OAUTH_SCOPES` | none; the scopes every request must hold |
    /// | `TN_MCP_OAUTH_SCOPE_IMPLIES` | none; pairs `broader>narrower`: a token with the first is taken to hold the second |
    /// | `TN_MCP_TLS_AT_PROXY` | unset; `1` states that a proxy ends TLS in front, which OAuth mode needs beyond loopback |
    /// | `TN_REFUSE_PLAINTEXT` | read by `tn-http`: remote mode refuses plaintext portals unless it is `0` (#371); only noted here |
    ///
    /// # Errors
    ///
    /// [`ConfigError`] if a token is missing or too short, or a value does not
    /// parse, or a setting of the removed public mode is present, or OAuth mode would listen
    /// beyond loopback without the statement that TLS is in front. Starting anyway with a
    /// default token is not an option this function offers, and neither is serving
    /// without one.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::resolve_with(|key| std::env::var(key).ok(), crate::tokens::read_checked)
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
        let oauth = crate::oauth::OauthConfig::resolve(&get)?;
        let mut text = get("TN_MCP_TOKEN").unwrap_or_default();
        let mut token_file = None;
        if let Some(path) = get("TN_MCP_TOKEN_FILE").filter(|p| !p.trim().is_empty()) {
            if !split_list(Some(&text)).is_empty() {
                return Err(ConfigError::TokensInTwoPlaces);
            }
            text = read_file(path.trim()).map_err(|reason| ConfigError::TokenFile {
                path: path.trim().to_owned(),
                reason,
            })?;
            token_file = Some(path.trim().to_owned());
        }
        refuse_removed_public_mode(&get)?;
        if let Some(notice) = plaintext_notice(get("TN_REFUSE_PLAINTEXT").as_deref()) {
            tracing::warn!("{notice}");
        }
        let legacy_sessions = get("TN_MCP_LEGACY_SESSIONS").unwrap_or_default();
        let legacy_sessions = legacy_sessions.trim();
        if !matches!(legacy_sessions, "" | "0" | "1") {
            tracing::warn!(
                "TN_MCP_LEGACY_SESSIONS is `{legacy_sessions}`, which is not `0`: sessions for \
                 clients of earlier revisions are on for every value but `0`"
            );
        }

        let entries = if oauth.is_some() {
            Vec::new()
        } else {
            crate::tokens::parse(&text)?
        };
        let tokens = entries.iter().map(|e| e.token.clone()).collect();
        let token_labels = entries.into_iter().map(|e| e.label).collect();

        let raw_bind = get("TN_MCP_BIND").unwrap_or_else(|| DEFAULT_BIND.to_owned());
        let bind = raw_bind
            .parse()
            .map_err(|_| ConfigError::BadBind { value: raw_bind })?;
        let tls_at_proxy = tls_at_proxy(&get)?;
        if oauth.is_some() {
            refuse_oauth_without_tls(bind, tls_at_proxy)?;
        }

        let mut allowed_hosts = split_list(get("TN_MCP_ALLOWED_HOSTS").as_deref());
        if allowed_hosts.is_empty() {
            allowed_hosts = ["localhost", "127.0.0.1", "::1"]
                .iter()
                .map(|h| (*h).to_owned())
                .collect();
        }

        Ok(Self {
            oauth,
            tls_at_proxy,
            bind,
            tokens,
            token_labels,
            token_file,
            token_reload_interval: TOKEN_RELOAD_INTERVAL,
            requests_per_second: positive(&get, "TN_MCP_RPS", DEFAULT_RPS)?,
            burst: positive(&get, "TN_MCP_BURST", DEFAULT_BURST)?,
            max_body_bytes: positive(&get, "TN_MCP_MAX_BODY_BYTES", DEFAULT_MAX_BODY_BYTES)?,
            allowed_hosts,
            allowed_origins: origins(get("TN_MCP_ALLOWED_ORIGINS").as_deref())?,
            drain_timeout: Duration::from_secs(u64::from(number(
                &get,
                "TN_MCP_DRAIN_SECONDS",
                20_u32,
            )?)),
            max_connections: MAX_CONNECTIONS,
            slow_client_timeout: SLOW_CLIENT_TIMEOUT,
            body_timeout: Duration::from_secs(u64::from(positive(
                &get,
                "TN_MCP_BODY_SECONDS",
                DEFAULT_BODY_SECONDS,
            )?)),
            legacy_sessions: legacy_sessions != "0",
            session_idle: Duration::from_secs(u64::from(within(
                &get,
                "TN_MCP_SESSION_IDLE_SECS",
                DEFAULT_SESSION_IDLE_SECS,
                (10, 86_400),
            )?)),
            session_max: usize::try_from(within(
                &get,
                "TN_MCP_SESSION_MAX",
                DEFAULT_SESSION_MAX,
                (1, 65_536),
            )?)
            .unwrap_or(usize::MAX),
            ping_interval: Duration::from_secs(u64::from(within_or_range(
                &get,
                "TN_MCP_PING_INTERVAL_SECS",
                DEFAULT_PING_INTERVAL_SECS,
                (0, 86_400),
            )?)),
            ping_misses: within_or_range(
                &get,
                "TN_MCP_PING_MISSES",
                DEFAULT_PING_MISSES,
                (0, 100),
            )?,
            readyz_detail: get("TN_MCP_READYZ_DETAIL")
                .is_some_and(|v| matches!(v.trim(), "1" | "true" | "yes")),
        })
    }

    /// The tokens with their labels, as the edge accepts them. A token without a label in
    /// `token_labels` (a configuration built by hand) is called `token-N`.
    #[must_use]
    pub fn token_entries(&self) -> Vec<crate::tokens::TokenEntry> {
        self.tokens
            .iter()
            .enumerate()
            .map(|(i, token)| crate::tokens::TokenEntry {
                label: self
                    .token_labels
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| format!("token-{}", i + 1)),
                token: token.clone(),
            })
            .collect()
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

/// What to say at start-up about `TN_REFUSE_PLAINTEXT` in remote mode (#371): remote mode
/// refuses plaintext portals unless the value is exactly `0`, so `0` is said out loud, and
/// a value that is neither `0` nor `1` is named, because it refuses, which may not be what
/// its writer meant (`false`, `no`).
fn plaintext_notice(value: Option<&str>) -> Option<String> {
    match value {
        Some("0") => Some(
            "TN_REFUSE_PLAINTEXT=0: this remote server will reach the portals that serve no \
             HTTPS (openculture, INS) in plaintext, queries included"
                .to_owned(),
        ),
        Some(other) if !other.is_empty() && other != "1" => Some(format!(
            "TN_REFUSE_PLAINTEXT is `{other}`, which is not `0`: remote mode refuses plaintext \
             portals for every value but `0`"
        )),
        _ => None,
    }
}

/// Refuse a start that still carries a setting of the removed public mode.
///
/// Public mode served every request with no credential, behind two agreeing variables.
/// It was removed before the first release (ADR-0001, ADR-0007, ADR-0008). An operator
/// whose environment still holds either variable must be told, at start, rather than have
/// the setting ignored: an ignored `TN_MCP_AUTH=public` would leave a deployment that
/// believes it is open and in fact rejects every client. Only `bearer`, or nothing, passes.
fn refuse_removed_public_mode(get: &impl Fn(&str) -> Option<String>) -> Result<(), ConfigError> {
    if get("TN_MCP_PUBLIC_ACK").is_some_and(|value| !value.trim().is_empty()) {
        return Err(ConfigError::PublicModeRemoved {
            variable: "TN_MCP_PUBLIC_ACK",
        });
    }
    let mode = get("TN_MCP_AUTH").unwrap_or_default();
    let mode = mode.trim();
    match mode {
        "" => Ok(()),
        m if m.eq_ignore_ascii_case("bearer") => Ok(()),
        m if m.eq_ignore_ascii_case("public") => Err(ConfigError::PublicModeRemoved {
            variable: "TN_MCP_AUTH=public",
        }),
        other => Err(ConfigError::BadAuthMode {
            value: other.to_owned(),
        }),
    }
}

/// Read `TN_MCP_TLS_AT_PROXY`. Any value but `1` is refused, in both modes as a bad number
/// is: `true` or `0` leaves open what the operator meant to state.
fn tls_at_proxy(get: &impl Fn(&str) -> Option<String>) -> Result<bool, ConfigError> {
    let value = get("TN_MCP_TLS_AT_PROXY").unwrap_or_default();
    match value.trim() {
        "" => Ok(false),
        "1" => Ok(true),
        other => Err(ConfigError::BadTlsAtProxy {
            value: other.to_owned(),
        }),
    }
}

/// OAuth 2.1 section 1.5: an access token must not cross a network unencrypted. The listener
/// is plain HTTP, so beyond loopback the operator has to state that TLS is in front of it.
const fn refuse_oauth_without_tls(bind: SocketAddr, tls_at_proxy: bool) -> Result<(), ConfigError> {
    if bind.ip().is_loopback() || tls_at_proxy {
        return Ok(());
    }
    Err(ConfigError::OauthWithoutTls { bind })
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

/// A variable in whole seconds, from zero to `most`, or `default` when it is absent.
pub(crate) fn seconds_up_to(
    get: &impl Fn(&str) -> Option<String>,
    variable: &'static str,
    default: u32,
    most: u32,
) -> Result<Duration, ConfigError> {
    let refused = |value| ConfigError::BadSeconds {
        variable,
        most,
        value,
    };
    let seconds =
        number(get, variable, default).map_err(|_| refused(get(variable).unwrap_or_default()))?;
    if seconds > most {
        return Err(refused(get(variable).unwrap_or_default()));
    }
    Ok(Duration::from_secs(u64::from(seconds)))
}

/// A variable that counts something, from zero to `most`, or `default` when it is absent.
pub(crate) fn count_up_to(
    get: &impl Fn(&str) -> Option<String>,
    variable: &'static str,
    default: u32,
    most: u32,
) -> Result<u32, ConfigError> {
    match number(get, variable, default) {
        Ok(count) if count <= most => Ok(count),
        _ => Err(ConfigError::OutOfRange {
            variable,
            value: get(variable).unwrap_or_default(),
            least: 0,
            most,
        }),
    }
}

/// [`number`], but zero is refused with the same error: a limit of zero is never what
/// the operator meant, and the edge would either coerce it or fail every request.
fn positive<T>(
    get: &impl Fn(&str) -> Option<String>,
    variable: &'static str,
    default: T,
) -> Result<T, ConfigError>
where
    T: std::str::FromStr + Default + PartialEq,
{
    let value = number(get, variable, default)?;
    if value == T::default() {
        return Err(ConfigError::BadNumber {
            variable,
            value: get(variable).unwrap_or_default(),
        });
    }
    Ok(value)
}

/// [`number`], but a value outside `least..=most` is refused, naming the range.
fn within(
    get: &impl Fn(&str) -> Option<String>,
    variable: &'static str,
    default: u32,
    (least, most): (u32, u32),
) -> Result<u32, ConfigError> {
    let value = number(get, variable, default)?;
    if (least..=most).contains(&value) {
        return Ok(value);
    }
    Err(ConfigError::OutOfRange {
        variable,
        value: value.to_string(),
        least,
        most,
    })
}

/// [`within`], and what is not a whole number is refused with the range in the message too.
fn within_or_range(
    get: &impl Fn(&str) -> Option<String>,
    variable: &'static str,
    default: u32,
    range: (u32, u32),
) -> Result<u32, ConfigError> {
    within(get, variable, default, range).map_err(|error| match error {
        ConfigError::BadNumber { variable, value } => ConfigError::OutOfRange {
            variable,
            value: format!("`{}`", value.trim()),
            least: range.0,
            most: range.1,
        },
        other => other,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// #298: zero for the rate, burst and body size is refused, naming the variable; a
    /// positive value and an unset one still resolve.
    #[test]
    fn zero_for_a_limit_is_refused_naming_the_variable() {
        let token = ("TN_MCP_TOKEN", "0123456789abcdef0123456789abcdef");
        for variable in ["TN_MCP_RPS", "TN_MCP_BURST", "TN_MCP_MAX_BODY_BYTES"] {
            for zero in ["0", " 0 "] {
                let err = RemoteConfig::resolve(env(&[token, (variable, zero)])).unwrap_err();
                assert!(
                    matches!(&err, ConfigError::BadNumber { variable: v, .. } if *v == variable),
                    "{variable}={zero:?}: {err}"
                );
                assert!(err.to_string().contains(variable), "{err}");
            }
            assert!(RemoteConfig::resolve(env(&[token, (variable, "5")])).is_ok());
        }
    }

    /// #371: `0` and an unrecognised value are said at start; unset, empty and `1` are not.
    #[test]
    fn the_plaintext_switch_is_reported_when_it_is_off_or_unclear() {
        assert!(plaintext_notice(Some("0")).is_some_and(|n| n.contains("plaintext")));
        assert!(plaintext_notice(Some("false")).is_some_and(|n| n.contains("`false`")));
        for quiet in [None, Some(""), Some("1")] {
            assert_eq!(plaintext_notice(quiet), None, "{quiet:?}");
        }
    }

    /// #297: the body deadline has a default and refuses zero, naming the variable.
    #[test]
    fn the_body_deadline_has_a_default_and_refuses_zero() {
        let token = ("TN_MCP_TOKEN", "0123456789abcdef0123456789abcdef");
        let config = RemoteConfig::resolve(env(&[token])).expect("defaults");
        assert_eq!(config.body_timeout, Duration::from_secs(30));
        let set =
            RemoteConfig::resolve(env(&[token, ("TN_MCP_BODY_SECONDS", " 90 ")])).expect("set");
        assert_eq!(set.body_timeout, Duration::from_secs(90));
        let zero = RemoteConfig::resolve(env(&[token, ("TN_MCP_BODY_SECONDS", "0")])).unwrap_err();
        assert!(
            matches!(
                &zero,
                ConfigError::BadNumber {
                    variable: "TN_MCP_BODY_SECONDS",
                    ..
                }
            ),
            "{zero}"
        );
    }

    /// #542: the three session settings: their defaults, their ranges, and `0` as the only
    /// value that turns sessions off.
    #[test]
    fn the_session_settings_have_defaults_and_ranges() {
        let token = ("TN_MCP_TOKEN", GOOD);
        let config = RemoteConfig::resolve(env(&[token])).expect("defaults");
        assert!(config.legacy_sessions);
        assert_eq!(config.session_idle, Duration::from_secs(300));
        assert_eq!(config.session_max, 256);
        for (value, on) in [
            ("0", false),
            (" 0 ", false),
            ("1", true),
            ("", true),
            ("no", true),
        ] {
            let config = RemoteConfig::resolve(env(&[token, ("TN_MCP_LEGACY_SESSIONS", value)]));
            assert_eq!(config.expect("read").legacy_sessions, on, "{value:?}");
        }
        for (variable, good, bad) in [
            ("TN_MCP_SESSION_IDLE_SECS", ["10", "86400"], ["9", "86401"]),
            ("TN_MCP_SESSION_MAX", ["1", "65536"], ["0", "65537"]),
        ] {
            for value in good {
                assert!(RemoteConfig::resolve(env(&[token, (variable, value)])).is_ok());
            }
            for value in bad {
                let err = RemoteConfig::resolve(env(&[token, (variable, value)])).unwrap_err();
                assert!(
                    matches!(&err, ConfigError::OutOfRange { variable: v, .. } if *v == variable),
                    "{variable}={value}: {err}"
                );
            }
            let err = RemoteConfig::resolve(env(&[token, (variable, "many")])).unwrap_err();
            assert!(matches!(err, ConfigError::BadNumber { .. }), "{err}");
        }
    }

    /// #546: the interval of the pings has a default and a range, `0` is in it, and every
    /// other value is refused with a message that names the setting and the range.
    #[test]
    fn the_ping_interval_has_a_default_and_a_range() {
        let token = ("TN_MCP_TOKEN", GOOD);
        let read = |value: &str| {
            RemoteConfig::resolve(env(&[token, ("TN_MCP_PING_INTERVAL_SECS", value)]))
                .map(|config| config.ping_interval.as_secs())
        };
        let unset = RemoteConfig::resolve(env(&[token])).expect("defaults");
        assert_eq!(unset.ping_interval, Duration::from_secs(60));
        for (value, seconds) in [("", 60), ("0", 0), (" 1 ", 1), ("86400", 86_400)] {
            assert_eq!(read(value).expect(value), seconds, "{value:?}");
        }
        for value in ["-1", "86401", "1.5", "often", "99999999999"] {
            let message = read(value).unwrap_err().to_string();
            for part in ["TN_MCP_PING_INTERVAL_SECS", value, "from 0 to 86400"] {
                assert!(message.contains(part), "{value:?}: {message}");
            }
        }
    }

    /// #547: the same for the number of unanswered pings that end a session.
    #[test]
    fn the_number_of_missed_pings_has_a_default_and_a_range() {
        let token = ("TN_MCP_TOKEN", GOOD);
        let read = |value: &str| {
            RemoteConfig::resolve(env(&[token, ("TN_MCP_PING_MISSES", value)]))
                .map(|config| config.ping_misses)
        };
        let unset = RemoteConfig::resolve(env(&[token])).expect("defaults");
        assert_eq!(unset.ping_misses, 3);
        for (value, misses) in [("", 3), ("0", 0), (" 1 ", 1), ("100", 100)] {
            assert_eq!(read(value).expect(value), misses, "{value:?}");
        }
        for value in ["-1", "101", "1.5", "three"] {
            let message = read(value).unwrap_err().to_string();
            for part in ["TN_MCP_PING_MISSES", value, "from 0 to 100"] {
                assert!(message.contains(part), "{value:?}: {message}");
            }
        }
    }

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

    // ------------------------------------------------ public mode was removed

    /// #544: OAuth mode starts with no static token, and refuses one beside it.
    #[test]
    fn oauth_mode_replaces_the_static_tokens() {
        let oauth = [
            ("TN_MCP_OAUTH_ISSUER", "https://login.example.org"),
            ("TN_MCP_OAUTH_RESOURCE", "https://mcp.example.org/mcp"),
        ];
        let config = RemoteConfig::resolve(env(&oauth)).expect("no token is needed");
        assert!(config.tokens.is_empty() && config.oauth.is_some());
        assert!(format!("{config:?}").contains("oauth"));
        for variable in ["TN_MCP_TOKEN", "TN_MCP_TOKEN_FILE"] {
            let mut pairs = oauth.to_vec();
            pairs.push((variable, GOOD));
            let error = RemoteConfig::resolve(env(&pairs)).unwrap_err();
            assert!(matches!(error, ConfigError::Oauth(_)), "{error}");
            assert!(error.to_string().contains(variable), "{error}");
        }
    }

    /// OAuth mode listening on `bind`, with `TN_MCP_TLS_AT_PROXY` set to `stated`, if given.
    fn oauth_on(bind: &str, stated: Option<&str>) -> Result<RemoteConfig, ConfigError> {
        let mut pairs = vec![
            ("TN_MCP_OAUTH_ISSUER", "https://login.example.org"),
            ("TN_MCP_OAUTH_RESOURCE", "https://mcp.example.org/mcp"),
            ("TN_MCP_BIND", bind),
        ];
        pairs.extend(stated.map(|value| ("TN_MCP_TLS_AT_PROXY", value)));
        RemoteConfig::resolve(env(&pairs))
    }

    /// #547: an access token must not cross a network unencrypted, and the listener is plain
    /// HTTP. Beyond loopback the operator has to say that a proxy ends TLS in front of it.
    #[test]
    fn oauth_beyond_loopback_needs_the_statement_that_a_proxy_ends_tls() {
        for bind in ["0.0.0.0:8080", "[::]:8080", "192.0.2.7:8080"] {
            // A blank value, easily written in a compose file, states nothing.
            for stated in [None, Some(""), Some(" ")] {
                let error = oauth_on(bind, stated).expect_err(bind).to_string();
                for needed in [
                    "TN_MCP_TLS_AT_PROXY=1",
                    "loopback",
                    "TN_MCP_BIND",
                    bind,
                    "unencrypted",
                ] {
                    assert!(error.contains(needed), "{needed} is not in: {error}");
                }
            }
            for stated in ["1", " 1 "] {
                let config = oauth_on(bind, Some(stated)).expect(bind);
                assert_eq!(config.bind.to_string(), bind);
            }
        }
    }

    #[test]
    fn oauth_on_loopback_needs_no_statement_about_tls() {
        for bind in ["127.0.0.1:8080", "127.0.0.2:8080", "[::1]:8080"] {
            for stated in [None, Some("1")] {
                assert!(oauth_on(bind, stated).is_ok(), "{bind} {stated:?}");
            }
        }
    }

    /// As a bad number does, a bad statement refuses the start in both modes and on every
    /// address.
    #[test]
    fn a_tls_statement_other_than_1_is_refused() {
        for bad in ["0", "true", "yes", "11", "nginx"] {
            let outcomes = [
                oauth_on("0.0.0.0:8080", Some(bad)),
                oauth_on("127.0.0.1:8080", Some(bad)),
                RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", GOOD), ("TN_MCP_TLS_AT_PROXY", bad)])),
            ];
            for outcome in outcomes {
                let error = outcome.expect_err(bad).to_string();
                let named = format!("TN_MCP_TLS_AT_PROXY is `{bad}`");
                assert!(error.contains(&named), "{error}");
            }
        }
    }

    #[test]
    fn static_tokens_beyond_loopback_need_no_statement_about_tls() {
        for bind in ["0.0.0.0:8080", "[::]:8080"] {
            let mut pairs = vec![("TN_MCP_TOKEN", GOOD), ("TN_MCP_BIND", bind)];
            assert!(RemoteConfig::resolve(env(&pairs)).is_ok(), "{bind}");
            pairs.push(("TN_MCP_TLS_AT_PROXY", "1"));
            assert!(RemoteConfig::resolve(env(&pairs)).is_ok(), "{bind}");
        }
    }

    #[test]
    fn the_default_is_authenticated_and_nothing_serves_without_a_token() {
        let config = RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", GOOD)])).unwrap();
        assert_eq!(config.tokens, [GOOD]);

        let err = RemoteConfig::resolve(env(&[])).unwrap_err();
        assert!(matches!(err, ConfigError::NoToken), "{err}");
    }

    #[test]
    fn the_removed_public_mode_fails_the_start_with_a_message_that_says_so() {
        // Every spelling an operator with an old environment could still carry:
        // the mode alone, with its old acknowledgement, beside a token, and the
        // acknowledgement alone. None may start, and none may be ignored.
        let old_ack = "yes-serve-unauthenticated";
        let cases: [&[(&str, &str)]; 5] = [
            &[("TN_MCP_AUTH", "public")],
            &[("TN_MCP_AUTH", "PUBLIC"), ("TN_MCP_PUBLIC_ACK", old_ack)],
            &[
                ("TN_MCP_AUTH", "public"),
                ("TN_MCP_PUBLIC_ACK", old_ack),
                ("TN_MCP_TOKEN", GOOD),
            ],
            &[("TN_MCP_TOKEN", GOOD), ("TN_MCP_PUBLIC_ACK", old_ack)],
            &[("TN_MCP_TOKEN", GOOD), ("TN_MCP_PUBLIC_ACK", "1")],
        ];
        for pairs in cases {
            let err = RemoteConfig::resolve(env(pairs)).unwrap_err();
            assert!(
                matches!(err, ConfigError::PublicModeRemoved { .. }),
                "{pairs:?} was not refused as removed: {err}"
            );
            let message = err.to_string();
            assert!(message.contains("removed"), "{message}");
            assert!(message.contains("TN_MCP_TOKEN"), "{message}");
        }
    }

    #[test]
    fn the_removed_mode_is_named_whatever_its_spelling_and_a_blank_ack_is_no_setting() {
        // `TN_MCP_AUTH` is trimmed and compared without case, so every spelling of
        // `public` must get the "removed" message rather than the typo one.
        for spelling in ["Public", " public ", "\tPUBLIC\n"] {
            let err =
                RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", GOOD), ("TN_MCP_AUTH", spelling)]))
                    .unwrap_err();
            assert!(
                matches!(
                    err,
                    ConfigError::PublicModeRemoved {
                        variable: "TN_MCP_AUTH=public"
                    }
                ),
                "{spelling:?}: {err}"
            );
        }
        // An empty or blank acknowledgement is what a templated environment leaves
        // behind; it sets nothing, so it starts a bearer server as before.
        for blank in ["", "  "] {
            let config =
                RemoteConfig::resolve(env(&[("TN_MCP_TOKEN", GOOD), ("TN_MCP_PUBLIC_ACK", blank)]))
                    .unwrap();
            assert_eq!(config.tokens, [GOOD], "{blank:?}");
        }
        // The removed mode never stands in for a missing token: without one the
        // operator is told about the mode first, not left to guess.
        let err = RemoteConfig::resolve(env(&[("TN_MCP_AUTH", "public")])).unwrap_err();
        assert!(
            matches!(err, ConfigError::PublicModeRemoved { .. }),
            "{err}"
        );
    }

    #[test]
    fn an_unrecognised_auth_mode_is_fatal_rather_than_a_silent_fallback() {
        // This variable has no safe direction to fall back *to*: silently keeping
        // bearer would strand a client nobody could debug. So it refuses.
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
            assert_eq!(config.tokens, [GOOD], "{spelling}");
        }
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
        let requested = std::env::var("TN_MCP_TRANSPORT").ok();
        if let Some(warning) = Self::unrecognised(requested.as_deref()) {
            tracing::warn!("{warning}");
        }
        Self::decide(requested.as_deref())
    }

    /// A warning, naming the variable, when `requested` is set to something that is
    /// neither `http` nor `stdio` and so falls back to stdio (#298). A server that starts
    /// in stdio, sees end of input and exits looks like a healthy restart; this says why.
    #[must_use]
    pub fn unrecognised(requested: Option<&str>) -> Option<String> {
        let value = requested?.trim();
        if value.is_empty()
            || value.eq_ignore_ascii_case("http")
            || value.eq_ignore_ascii_case("stdio")
        {
            return None;
        }
        Some(format!(
            "TN_MCP_TRANSPORT is `{value}`, which is neither `http` nor `stdio`; \
             serving over stdio. Write `http` to serve over HTTP."
        ))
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
        match requested.map(str::trim) {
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

    /// #298: a stray space no longer turns `http` into stdio.
    #[test]
    fn a_stray_space_does_not_change_the_transport() {
        for spelling in ["http ", " http", "\thttp\n", " HTTP "] {
            assert_eq!(
                Transport::decide(Some(spelling)),
                Transport::Http,
                "{spelling:?}"
            );
            assert!(Transport::unrecognised(Some(spelling)).is_none());
        }
    }

    /// #298: a value that is neither choice says so, naming the variable, and stays stdio.
    #[test]
    fn an_unrecognised_value_warns_and_stays_stdio() {
        for value in ["htp", "streamable", "sse", "1"] {
            assert_eq!(Transport::decide(Some(value)), Transport::Stdio);
            let warning = Transport::unrecognised(Some(value)).expect("a warning");
            assert!(
                warning.contains("TN_MCP_TRANSPORT") && warning.contains(value),
                "{warning}"
            );
        }
        for quiet in [None, Some(""), Some("stdio"), Some(" STDIO ")] {
            assert!(Transport::unrecognised(quiet).is_none(), "{quiet:?}");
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
