//! The water observatory's monthly posts on what citizens reported to it: how many alerts, how
//! many cuts, and the governorates with the most (#606).
//!
//! `docs/02-server-specs/MCP-17-watchwater-tn-17.md` states the rules. Only these posts are read.
//! The reports themselves, with the words and the place of each person, are on another page of the
//! site, which this program never asks for.

use scraper::{ElementRef, Html, Node, Selector};
use tn_html_crawl::CrawlError;
use tn_tabular::PdfText;
use url::Url;

use super::issues::{Entry, ListPage};

/// How many posts the site puts on a page of its list.
const A_PAGE: usize = 6;

const LIST: &str = "the water observatory's list of posts";
const POST: &str = "the water observatory's post";

/// Elements that begin a new line.
const BLOCKS: [&str; 12] = [
    "p", "div", "li", "ul", "ol", "table", "tr", "br", "h1", "h2", "h3", "h4",
];

/// Read a page of the list, whose first page is number 0 here and 1 on the site.
///
/// The site does not say how many pages there are: a full one may be followed by another.
///
/// # Errors
///
/// [`CrawlError::ShapeChanged`] when a page holds no post.
pub(crate) fn read_list(html: &str, page: &Url, number: usize) -> Result<ListPage, CrawlError> {
    let title = selector("article.news-item h3.news-title a[href]", LIST)?;
    let mut entries = Vec::new();
    for link in Html::parse_document(html).select(&title) {
        let Some(url) = link.value().attr("href").and_then(|to| page.join(to).ok()) else {
            continue;
        };
        entries.push(Entry {
            title: words_of(link),
            url,
        });
    }
    if entries.is_empty() {
        return Err(changed(LIST, "article.news-item h3.news-title a", 0, 1));
    }
    let more = usize::from(entries.len() >= A_PAGE);
    Ok(ListPage {
        entries,
        last: number + more,
    })
}

/// What a page past the end of the list is: the site answers 404 there.
pub(crate) fn past_the_end(number: usize) -> ListPage {
    ListPage {
        entries: Vec::new(),
        last: number,
    }
}

/// Read a post as one page of text.
///
/// # Errors
///
/// [`CrawlError::ShapeChanged`] when the page has no post in it.
pub(crate) fn read_post(html: &str) -> Result<PdfText, CrawlError> {
    let (body, picture) = (selector(".news-body", POST)?, selector("img", POST)?);
    let document = Html::parse_document(html);
    let post = document
        .select(&body)
        .next()
        .ok_or_else(|| changed(POST, ".news-body", 0, 1))?;
    let mut text = String::new();
    lines_of(post, &mut text);
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect();
    // In 2022 the figures of five months stand in the picture alone.
    if post.select(&picture).next().is_some() {
        lines.push("[The post has a picture, which is not read here.]".to_owned());
    }
    Ok(super::workbook::text_of(vec![lines.join("\n")], false))
}

/// The words of an element, with a line for each block in it.
fn lines_of(element: ElementRef<'_>, out: &mut String) {
    for child in element.children() {
        match child.value() {
            Node::Text(text) => out.push_str(&text.replace('\n', " ")),
            Node::Element(tag) => {
                // The line with the name of the account that wrote the post.
                if tag.has_class("news-publishedby", scraper::CaseSensitivity::CaseSensitive) {
                    continue;
                }
                let block = BLOCKS.contains(&tag.name());
                if block {
                    out.push('\n');
                }
                if let Some(element) = ElementRef::wrap(child) {
                    lines_of(element, out);
                }
                if block {
                    out.push('\n');
                }
            }
            _ => {}
        }
    }
}

fn words_of(element: ElementRef<'_>) -> String {
    let text: String = element.text().collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn selector(rule: &str, describing: &'static str) -> Result<Selector, CrawlError> {
    Selector::parse(rule).map_err(|_| changed(describing, rule, 0, 1))
}

fn changed(describing: &'static str, rule: &str, found: usize, expected: usize) -> CrawlError {
    CrawlError::ShapeChanged {
        describing,
        selector: rule.to_owned(),
        found,
        expected,
    }
}
