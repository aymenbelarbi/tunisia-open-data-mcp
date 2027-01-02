//! CKAN-level errors, layered on top of transport failures.

use tn_http::HttpError;

/// Anything that can go wrong talking to a CKAN portal.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CkanError {
    /// The request never completed, or the portal returned an HTTP-level failure.
    #[error(transparent)]
    Http(#[from] HttpError),

    /// The portal answered with `success: false`.
    #[error("{portal} rejected {action}: {message}")]
    Api {
        /// Which portal.
        portal: String,
        /// The Action API method called.
        action: String,
        /// CKAN's message.
        message: String,
        /// CKAN's error class, when supplied.
        error_type: Option<String>,
    },

    /// `success: true` but no `result`.
    #[error("{portal} returned success with no result for {action}")]
    MissingResult {
        /// Which portal.
        portal: String,
        /// The Action API method called.
        action: String,
    },

    /// A URL could not be assembled from the configured base.
    #[error("could not build a request URL for {action}: {source}")]
    UrlBuild {
        /// The Action API method being called.
        action: String,
        /// The parse failure.
        #[source]
        source: url::ParseError,
    },

    /// An argument was refused before any request was made: a filter clause with unbalanced
    /// quotes or brackets, an identifier that is not one (#214).
    #[error("{what}")]
    InvalidArgument {
        /// What was wrong, in words a caller can act on.
        what: String,
    },

    /// The portal holds it, outside the one group this client is limited to.
    #[error("`{what}` on {portal} is not in the group `{group}`, the only part of it read here")]
    OutOfScope {
        /// Which portal.
        portal: String,
        /// The dataset or the file asked for.
        what: String,
        /// The group this client reads.
        group: String,
    },

    /// The caller asked for something the portal does not support.
    ///
    /// Notably bulk export: `dcat_json_interface` is installed on three of the four
    /// portals but **not** on transport.
    #[error("{portal} does not support {capability}")]
    Unsupported {
        /// Which portal.
        portal: String,
        /// What was asked for.
        capability: &'static str,
    },

    /// The recorded list published with the program cannot be read: a fault of the program.
    #[error("the recorded list of datasets is damaged: {detail}")]
    Recorded {
        /// Where the reading of it stopped.
        detail: String,
    },
}

impl CkanError {
    /// Whether a later attempt might succeed.
    #[must_use]
    pub fn is_transient(&self) -> bool {
        match self {
            Self::Http(e) => e.is_transient(),
            _ => false,
        }
    }
}
