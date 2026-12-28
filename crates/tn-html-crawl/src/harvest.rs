//! Finding links in a page, and noticing when a page stops having them.

use scraper::{Html, Selector};
use url::Url;

use crate::error::CrawlError;

/// What a harvest expects to find.
///
/// The expectation is the point. Every portal in this milestone publishes a
/// *known, small, stable* set of things — seven workbooks, 210 datasets, six
/// register entries — so "found none" is never a plausible answer, and treating
/// it as one turns a markup change into a silent claim that the ministry
/// deleted its data.
#[derive(Debug, Clone)]
pub struct Expectation {
    /// Fewest results a healthy page yields.
    ///
    /// Below this, [`harvest_links`] fails with [`CrawlError::ShapeChanged`]
    /// rather than returning a short list.
    pub minimum: usize,
    /// What the page is, for the error message.
    pub describing: &'static str,
}

impl Expectation {
    /// Expect at least `minimum` results.
    #[must_use]
    pub const fn at_least(minimum: usize, describing: &'static str) -> Self {
        Self {
            minimum,
            describing,
        }
    }
}

/// A discovered link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// Absolute URL, resolved against the page.
    pub url: Url,
    /// The `href` exactly as written.
    pub href: String,
    /// Trimmed link text, when there is any.
    pub text: Option<String>,
}

impl Link {
    /// The final path segment, which is the filename for a file link.
    #[must_use]
    pub fn file_name(&self) -> Option<&str> {
        self.url
            .path_segments()
            .and_then(Iterator::last)
            .filter(|s| !s.is_empty())
    }
}

/// The address a document's links are resolved against: its `<base href>` when it has one, as a
/// browser does it, and the page's own address otherwise.
///
/// The energy ministry's page has `<base href="/">`. Without this rule every report it links
/// would answer 404 (#565).
#[must_use]
pub(crate) fn base_of(document: &Html, page: &Url) -> Url {
    Selector::parse("base[href]")
        .ok()
        .and_then(|selector| document.select(&selector).next()?.value().attr("href"))
        .and_then(|href| page.join(href).ok())
        .unwrap_or_else(|| page.clone())
}

/// Collect links matching a CSS selector, resolved against `page` or against the address its
/// `<base>` gives.
///
/// # Errors
///
/// - [`CrawlError::BadSelector`] if the selector does not parse.
/// - [`CrawlError::ShapeChanged`] if fewer than `expect.minimum` links match.
///   That is the whole reason this function takes an expectation.
///
/// Links whose `href` cannot be resolved are skipped with a warning rather than
/// failing the harvest: one malformed href should not lose the other six.
pub fn harvest_links(
    html: &str,
    page: &Url,
    selector: &str,
    expect: &Expectation,
) -> Result<Vec<Link>, CrawlError> {
    let document = Html::parse_document(html);
    let base = base_of(&document, page);
    let parsed = Selector::parse(selector).map_err(|e| CrawlError::BadSelector {
        selector: selector.to_owned(),
        detail: e.to_string(),
    })?;

    let mut links = Vec::new();
    for element in document.select(&parsed) {
        let Some(href) = element.value().attr("href") else {
            continue;
        };
        match base.join(href) {
            Ok(url) => {
                let text = element.text().collect::<String>();
                let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                links.push(Link {
                    url,
                    href: href.to_owned(),
                    text: (!text.is_empty()).then_some(text),
                });
            }
            Err(e) => {
                tracing::warn!(href, error = %e, "skipping unresolvable link");
            }
        }
    }

    if links.len() < expect.minimum {
        return Err(CrawlError::ShapeChanged {
            describing: expect.describing,
            selector: selector.to_owned(),
            found: links.len(),
            expected: expect.minimum,
        });
    }

    Ok(links)
}

/// Collect links whose path ends in one of `extensions`, case-insensitively.
///
/// A narrower, more honest selector than a CSS one for file discovery: TYPO3
/// wraps its download links in markup that has changed before, but the
/// extension has not.
///
/// # Errors
///
/// As [`harvest_links`].
pub fn harvest_files(
    html: &str,
    base: &Url,
    extensions: &[&str],
    expect: &Expectation,
) -> Result<Vec<Link>, CrawlError> {
    let all = harvest_links(html, base, "a[href]", &Expectation::at_least(0, "links"))?;

    let mut files: Vec<Link> = all
        .into_iter()
        .filter(|link| {
            let path = link.url.path().to_ascii_lowercase();
            extensions
                .iter()
                .any(|ext| path.ends_with(&format!(".{}", ext.to_ascii_lowercase())))
        })
        .collect();

    // Portals repeat the same download link in a sidebar and a body list.
    files.sort_by(|a, b| a.url.as_str().cmp(b.url.as_str()));
    files.dedup_by(|a, b| a.url == b.url);

    if files.len() < expect.minimum {
        return Err(CrawlError::ShapeChanged {
            describing: expect.describing,
            selector: format!("file links ending in {extensions:?}"),
            found: files.len(),
            expected: expect.minimum,
        });
    }

    Ok(files)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    const ENV_PAGE: &str = include_str!("../../../fixtures/html/environnement_open_data.html");

    fn env_base() -> Url {
        Url::parse("https://www.environnement.gov.tn/open-data").unwrap()
    }

    /// The seven workbooks the environment ministry publishes.
    const EXPECTED_FILES: [&str; 7] = [
        "inventaire_ANGED.xlsx",
        "inventaire_ANPE.xlsx",
        "inventaire_APAL.xlsx",
        "inventaire_BNG.xlsx",
        "inventaire_CITET.xlsx",
        "inventaire_ME.xlsx",
        "inventaire_ONAS.xlsx",
    ];

    #[test]
    fn the_seven_workbooks_are_discovered_from_the_real_page() {
        let files = harvest_files(
            ENV_PAGE,
            &env_base(),
            &["xlsx", "xls"],
            &Expectation::at_least(7, "environment ministry workbooks"),
        )
        .expect("the recorded page lists seven workbooks");

        let names: Vec<&str> = files.iter().filter_map(Link::file_name).collect();
        assert_eq!(names, EXPECTED_FILES);
    }

    #[test]
    fn discovery_uses_the_corrected_path_not_the_specs() {
        // The spec said `/fileadmin/Contenu/Open-Data/`, which 403s and is used
        // by zero links. Every real link is under `inventaire_donnees`.
        let files = harvest_files(
            ENV_PAGE,
            &env_base(),
            &["xlsx"],
            &Expectation::at_least(7, "workbooks"),
        )
        .unwrap();
        assert!(
            files.iter().all(|f| f
                .url
                .path()
                .contains("/fileadmin/Contenu/inventaire_donnees/")),
            "a link escaped the known directory"
        );
        assert!(
            !ENV_PAGE.contains("Open-Data/"),
            "the spec's path should appear nowhere on the page"
        );
    }

    #[test]
    fn every_discovered_link_is_absolute_and_https() {
        let files = harvest_files(
            ENV_PAGE,
            &env_base(),
            &["xlsx"],
            &Expectation::at_least(7, "workbooks"),
        )
        .unwrap();
        for file in &files {
            assert_eq!(file.url.scheme(), "https");
            assert_eq!(file.url.host_str(), Some("www.environnement.gov.tn"));
            // The page writes them relative; resolution is what makes them
            // fetchable.
            assert!(file.href.starts_with('/'), "{}", file.href);
        }
    }

    #[test]
    fn a_markup_change_is_an_error_not_an_empty_list() {
        // The rule this module exists for. A page that stops matching is a
        // site redesign, not a ministry deleting its data — and returning an
        // empty list would report the second.
        let err = harvest_files(
            "<html><body><p>Site en maintenance</p></body></html>",
            &env_base(),
            &["xlsx"],
            &Expectation::at_least(7, "environment ministry workbooks"),
        )
        .unwrap_err();

        let CrawlError::ShapeChanged {
            found,
            expected,
            describing,
            ..
        } = &err
        else {
            panic!("expected ShapeChanged, got {err}");
        };
        assert_eq!(*found, 0);
        assert_eq!(*expected, 7);
        assert!(describing.contains("workbook"));
    }

    #[test]
    fn a_short_harvest_also_fails_rather_than_quietly_shrinking() {
        // Six of seven is the more dangerous case: it looks like data.
        let six = ENV_PAGE.replace("inventaire_ONAS.xlsx", "inventaire_ONAS.pdf");
        let err = harvest_files(
            &six,
            &env_base(),
            &["xlsx"],
            &Expectation::at_least(7, "environment ministry workbooks"),
        )
        .unwrap_err();
        assert!(
            matches!(err, CrawlError::ShapeChanged { found: 6, .. }),
            "{err}"
        );
    }

    #[test]
    fn duplicate_links_are_collapsed() {
        let doubled = format!(
            "<html><body>{}{}</body></html>",
            r#"<a href="/f/a.xlsx">A</a><a href="/f/b.xlsx">B</a>"#,
            r#"<a href="/f/a.xlsx">A again</a>"#
        );
        let files = harvest_files(
            &doubled,
            &env_base(),
            &["xlsx"],
            &Expectation::at_least(2, "files"),
        )
        .unwrap();
        assert_eq!(files.len(), 2);
    }

    #[test]
    fn an_unresolvable_href_does_not_lose_the_others() {
        let mixed = r#"<html><body>
            <a href="http://[bad">broken</a>
            <a href="/f/a.xlsx">A</a>
            <a href="/f/b.xlsx">B</a>
        </body></html>"#;
        let files = harvest_files(
            mixed,
            &env_base(),
            &["xlsx"],
            &Expectation::at_least(2, "files"),
        )
        .unwrap();
        assert_eq!(files.len(), 2);
    }

    #[test]
    fn a_bad_selector_is_reported_as_such() {
        // Note `a[href` is *not* one of these: cssparser recovers from the
        // unclosed bracket and yields a working selector. Only genuinely
        // unparseable input reaches this error.
        for bad in ["a::", "::foo", "a b )"] {
            let err = harvest_links(
                "<html></html>",
                &env_base(),
                bad,
                &Expectation::at_least(0, "links"),
            )
            .unwrap_err();
            assert!(
                matches!(err, CrawlError::BadSelector { .. }),
                "{bad}: {err}"
            );
        }
    }
}
