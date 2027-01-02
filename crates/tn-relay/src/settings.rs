//! What the relay reads from its environment.

use std::net::SocketAddr;

use tn_mcp_remote::ConfigError;
use tn_mcp_remote::tokens::{self, TokenEntry};

/// Where it listens unless told otherwise: this machine only. The tunnel that brings the
/// callers ends here.
pub const DEFAULT_LISTEN: &str = "127.0.0.1:8090";

/// How many requests a second one token may make, unless told otherwise.
pub const DEFAULT_REQUESTS_PER_SECOND: u32 = 2;

/// The settings of a relay.
#[derive(Debug, Clone)]
pub struct Settings {
    /// The address it listens on (`TN_RELAY_LISTEN`).
    pub listen: SocketAddr,
    /// The file of the tokens it accepts (`TN_RELAY_TOKENS_FILE`), read again when it changes.
    pub tokens_file: String,
    /// The tokens, as read at start.
    pub tokens: Vec<TokenEntry>,
    /// Where a publisher can write, told to every site (`TN_RELAY_CONTACT`).
    pub contact: String,
    /// Requests a second for each token (`TN_RELAY_REQUESTS_PER_SECOND`).
    pub requests_per_second: u32,
}

/// Why the relay will not start. No message holds a token.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// `TN_RELAY_LISTEN` is not an address.
    #[error("TN_RELAY_LISTEN is not an address and a port: {value}")]
    Listen {
        /// What was given.
        value: String,
    },
    /// It would listen to the network, and nothing says that TLS is in front.
    #[error(
        "TN_RELAY_LISTEN is {listen}, which other machines can reach, and this service speaks \
         plain HTTP: a token would cross the network unencrypted. Listen on 127.0.0.1 and let \
         the tunnel or the proxy on this machine bring the callers. If a proxy that ends TLS \
         stands in front and the way between the two is private, set TN_RELAY_TLS_AT_PROXY=1"
    )]
    NotEncrypted {
        /// The address.
        listen: SocketAddr,
    },
    /// No file of tokens was named.
    #[error(
        "TN_RELAY_TOKENS_FILE names no file. Write one line for each program that may ask, \
         name=token, with a token from `openssl rand -hex 32`"
    )]
    NoTokensFile,
    /// The file of tokens could not be read.
    #[error("TN_RELAY_TOKENS_FILE could not be read: {reason}")]
    TokensFile {
        /// Why.
        reason: String,
    },
    /// The file holds no token, a weak one, or one name twice.
    ///
    /// Said in this program's words and not in those of the cause, which name the variables
    /// of the other programs.
    #[error(
        "the file of TN_RELAY_TOKENS_FILE cannot be used: {}", tokens_problem(.0)
    )]
    Tokens(ConfigError),
    /// No contact was given.
    #[error(
        "TN_RELAY_CONTACT is not set. Every site is told where to write to the operator of \
         this relay: give an https address of a page, or an e-mail address"
    )]
    NoContact,
    /// The contact cannot be sent in a header.
    #[error("TN_RELAY_CONTACT has to be one word of printable characters, 200 at most")]
    Contact,
    /// The rate is not a number in its range.
    #[error("TN_RELAY_REQUESTS_PER_SECOND has to be a whole number from 1 to 20, not `{value}`")]
    Rate {
        /// What was given.
        value: String,
    },
}

fn tokens_problem(error: &ConfigError) -> String {
    match error {
        ConfigError::NoToken => "it holds no token".to_owned(),
        ConfigError::WeakToken { length, minimum } => {
            format!("a token has {length} characters, and {minimum} is the least")
        }
        ConfigError::RepetitiveToken { distinct, minimum } => {
            format!("a token uses {distinct} different characters, and {minimum} is the least")
        }
        ConfigError::PlaceholderToken { marker } => {
            format!("a token contains `{marker}`, which marks an example")
        }
        ConfigError::DuplicateTokenLabel { label } => format!("two tokens are named `{label}`"),
        other => other.to_string(),
    }
}

impl Settings {
    /// Read the environment.
    ///
    /// # Errors
    ///
    /// [`SettingsError`], and the relay does not start: one that came up without a token or a
    /// contact would be the open door it exists not to be.
    pub fn from_env() -> Result<Self, SettingsError> {
        Self::resolve(|name| std::env::var(name).ok())
    }

    /// As [`Self::from_env`], with the variables read by `get`.
    ///
    /// # Errors
    ///
    /// As [`Self::from_env`].
    pub fn resolve(get: impl Fn(&str) -> Option<String>) -> Result<Self, SettingsError> {
        let given = |name| {
            get(name)
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        let listen = given("TN_RELAY_LISTEN").unwrap_or_else(|| DEFAULT_LISTEN.to_owned());
        let listen: SocketAddr = listen
            .parse()
            .map_err(|_| SettingsError::Listen { value: listen })?;
        if !listen.ip().is_loopback() && given("TN_RELAY_TLS_AT_PROXY").as_deref() != Some("1") {
            return Err(SettingsError::NotEncrypted { listen });
        }
        let contact = given("TN_RELAY_CONTACT").ok_or(SettingsError::NoContact)?;
        if contact.len() > 200 || !contact.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(SettingsError::Contact);
        }
        let requests_per_second = match given("TN_RELAY_REQUESTS_PER_SECOND") {
            None => DEFAULT_REQUESTS_PER_SECOND,
            Some(value) => value
                .parse()
                .ok()
                .filter(|rate| (1..=20).contains(rate))
                .ok_or(SettingsError::Rate { value })?,
        };
        let tokens_file = given("TN_RELAY_TOKENS_FILE").ok_or(SettingsError::NoTokensFile)?;
        let text = tokens::read_checked(&tokens_file)
            .map_err(|reason| SettingsError::TokensFile { reason })?;
        let tokens = tokens::parse(&text).map_err(SettingsError::Tokens)?;
        Ok(Self {
            listen,
            tokens_file,
            tokens,
            contact,
            requests_per_second,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]

    use super::*;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    /// A file of tokens that only this user can change, removed with the value.
    struct TokensFile(std::path::PathBuf);

    impl TokensFile {
        fn holding(text: &str) -> Self {
            use std::sync::atomic::{AtomicU32, Ordering};
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let path = std::env::temp_dir().join(format!(
                "tn-relay-tokens-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::write(&path, text).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
            }
            Self(path)
        }

        fn path(&self) -> &str {
            self.0.to_str().unwrap()
        }
    }

    impl Drop for TokensFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn resolve(pairs: &[(&str, &str)]) -> Result<Settings, SettingsError> {
        Settings::resolve(|name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn a_contact_and_a_file_of_tokens_are_enough() {
        let file = TokensFile::holding(&format!("office={TOKEN}\n"));
        let settings = resolve(&[
            ("TN_RELAY_CONTACT", "https://example.org/contact"),
            ("TN_RELAY_TOKENS_FILE", file.path()),
        ])
        .unwrap();
        assert_eq!(settings.listen, DEFAULT_LISTEN.parse().unwrap());
        assert_eq!(settings.requests_per_second, DEFAULT_REQUESTS_PER_SECOND);
        assert_eq!(settings.tokens.first().unwrap().label, "office");
        assert!(!format!("{settings:?}").contains(TOKEN));
    }

    #[test]
    fn a_relay_without_what_it_needs_does_not_start() {
        let file = TokensFile::holding(&format!("office={TOKEN}\n"));
        let contact = ("TN_RELAY_CONTACT", "https://example.org/contact");
        let tokens = ("TN_RELAY_TOKENS_FILE", file.path());
        assert!(matches!(resolve(&[tokens]), Err(SettingsError::NoContact)));
        assert!(matches!(
            resolve(&[contact]),
            Err(SettingsError::NoTokensFile)
        ));
        assert!(matches!(
            resolve(&[("TN_RELAY_CONTACT", "two words"), tokens]),
            Err(SettingsError::Contact)
        ));
        assert!(matches!(
            resolve(&[contact, tokens, ("TN_RELAY_LISTEN", "8090")]),
            Err(SettingsError::Listen { .. })
        ));
        for rate in ["0", "21", "fast"] {
            assert!(matches!(
                resolve(&[contact, tokens, ("TN_RELAY_REQUESTS_PER_SECOND", rate)]),
                Err(SettingsError::Rate { .. })
            ));
        }
        let open = ("TN_RELAY_LISTEN", "0.0.0.0:8090");
        assert!(matches!(
            resolve(&[contact, tokens, open]),
            Err(SettingsError::NotEncrypted { .. })
        ));
        assert!(resolve(&[contact, tokens, open, ("TN_RELAY_TLS_AT_PROXY", "1")]).is_ok());
    }

    /// The reason is given in this program's words, without the token.
    #[test]
    fn a_file_of_tokens_that_cannot_be_used_says_why() {
        let contact = ("TN_RELAY_CONTACT", "https://example.org/contact");
        for (text, why) in [
            (String::new(), "it holds no token"),
            (
                "office=secret".to_owned(),
                "characters, and 32 is the least",
            ),
            (format!("a={TOKEN}\na={TOKEN}"), "two tokens are named `a`"),
        ] {
            let file = TokensFile::holding(&text);
            let error = resolve(&[contact, ("TN_RELAY_TOKENS_FILE", file.path())]).unwrap_err();
            let shown = error.to_string();
            assert!(shown.contains(why), "{shown}");
            assert!(
                !shown.contains(TOKEN) && !shown.contains("secret") && !shown.contains("_MCP_"),
                "{shown}"
            );
        }
        let missing = resolve(&[contact, ("TN_RELAY_TOKENS_FILE", "/does/not/exist")]);
        assert!(matches!(missing, Err(SettingsError::TokensFile { .. })));
    }
}
