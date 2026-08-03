//! Crawl failures.

/// Why a crawl or harvest failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CrawlError {
    /// The request never completed.
    #[error(transparent)]
    Http(#[from] tn_http::HttpError),

    /// A page yielded fewer results than a healthy page does.
    ///
    /// **The most important variant here.** These portals publish known, small,
    /// stable sets — seven workbooks, 210 datasets, six register entries — so
    /// "found none" is never plausible. Returning an empty list instead would
    /// claim the ministry deleted its data, when the site merely changed its
    /// markup.
    #[error(
        "{describing}: found {found} where at least {expected} were expected \
         (selector `{selector}`) — the page shape has probably changed"
    )]
    ShapeChanged {
        /// What was being looked for.
        describing: &'static str,
        /// The selector or filter used.
        selector: String,
        /// How many were found.
        found: usize,
        /// How many a healthy page yields.
        expected: usize,
    },

    /// A CSS selector did not parse. A bug here, not upstream.
    #[error("selector `{selector}` is invalid: {detail}")]
    BadSelector {
        /// The offending selector.
        selector: String,
        /// The parse failure.
        detail: String,
    },

    /// A URL could not be built.
    #[error("could not build a URL: {0}")]
    Url(#[from] url::ParseError),

    /// The response was not valid UTF-8.
    #[error("page from {host} was not valid UTF-8")]
    NotText {
        /// Which host.
        host: String,
    },
}

impl CrawlError {
    /// Whether a later attempt might succeed.
    ///
    /// A shape change is **not** transient: retrying a redesigned page yields
    /// the same redesign, and treating it as flakiness would hide the drift
    /// signal this error exists to raise.
    #[must_use]
    pub fn is_transient(&self) -> bool {
        matches!(self, Self::Http(e) if e.is_transient())
    }
}
