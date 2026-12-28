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

    /// A page links more than one file where one was expected, and nothing says which is meant.
    #[error("{describing} links more than one file that fits: {}", names.join(", "))]
    Ambiguous {
        /// The page.
        describing: &'static str,
        /// The files.
        names: Vec<String>,
    },

    /// The portal answered 200 with a page that is not the one requested.
    ///
    /// `opendata.interieur.gov.tn` returns its home page — complete, valid, in
    /// Arabic, carrying ten real dataset links — for every route it does not
    /// recognise, under **HTTP 200**. Nothing about the response says "wrong":
    /// it is large, well-formed, and in one of the site's two real languages,
    /// so every heuristic that would normally catch a bad URL passes on it.
    ///
    /// A crawler that misses this records the home page as whatever it asked
    /// for. That is worse than an error, because it is an error that looks like
    /// data, so this is a hard failure and the response is never cached: the check runs
    /// inside the cache refresh, so nothing is stored under the requested slug
    /// (`an_unknown_slug_leaves_nothing_in_the_page_cache`).
    #[error(
        "{describing}: the portal answered 200 with its home page, which is what it returns \
         for a route it does not recognise — the dataset or page asked for does not exist"
    )]
    SoftNotFound {
        /// What was being read when the home page came back instead.
        describing: &'static str,
    },

    /// A CSS selector did not parse. A bug here, not upstream.
    #[error("selector `{selector}` is invalid: {detail}")]
    BadSelector {
        /// The offending selector.
        selector: String,
        /// The parse failure.
        detail: String,
    },

    /// An identifier was refused before any request was made: it is not the shape the
    /// portal's addresses are built from, so it could reshape the path (#341).
    #[error("{what}")]
    InvalidArgument {
        /// What was wrong, in words a caller can act on.
        what: String,
    },

    /// A URL could not be built.
    #[error("could not build a URL: {0}")]
    Url(#[from] url::ParseError),

    /// The page could not be parsed in time, or at all: no parsing slot came free, the
    /// parse outran its deadline, or the parser panicked. Carries the answer the model
    /// reads, from `tn_mcp_common::off_the_workers`.
    #[error("{0}")]
    NotParsed(tn_mcp_common::ToolFailure),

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
        match self {
            Self::Http(e) => e.is_transient(),
            // No parsing slot came free in time: over once one does.
            Self::NotParsed(failure) => failure.is_retryable(),
            _ => false,
        }
    }
}
