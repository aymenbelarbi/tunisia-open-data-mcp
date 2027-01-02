//! The list of a catalogue's datasets, held in memory and brought up to date a page at a time.
//!
//! The program is published with a recorded copy of the list, so the first question is answered
//! from a complete one. The portal's own list is sorted with the latest change first, so one
//! page is enough to learn what changed, for as long as the page also shows something that did
//! not. When the count of datasets disagrees after that, something was removed or the whole
//! catalogue was touched, and every page is read again, one each time the list is next needed
//! and never two within [`BETWEEN_PAGES`].

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::query::{Query, values};
use super::record::{self, Page};
use crate::capabilities::StatusShow;
use crate::error::CkanError;
use crate::models::{Group, Organization, Package, PackageSearchResult, Resource};

/// The mark, in [`Package::extra`], of a dataset whose themes are not known: it was published
/// after the recorded copy, and the open pages do not say them.
pub const THEMES_NOT_STATED: &str = "themes_not_stated";

/// How long an up-to-date list is used before its first page is read again, in seconds.
pub(crate) const FRESH_FOR: u64 = 60 * 60;

/// The pause between two pages of the list, in seconds: what the portal's robots file asks of
/// a program that reads page after page.
pub(crate) const BETWEEN_PAGES: u64 = 10;

/// How long a portal that did not answer is left alone before the list is asked for again.
const AFTER_A_FAILURE: u64 = 5 * 60;

/// Where a reading of every page gives up. The largest catalogue of this family fills thirty.
const MOST_PAGES: u32 = 100;

/// A catalogue's list as it was on one day, published with the program.
#[derive(Debug, Deserialize)]
pub struct RecordedCatalogue {
    /// When, in seconds since 1970.
    pub(crate) recorded_at: u64,
    /// The extensions the portal named when it was last asked.
    extensions: Vec<String>,
    /// Every theme, including one that no dataset is filed under.
    themes: Vec<Group>,
    /// Every publisher.
    publishers: Vec<Organization>,
    /// Every dataset.
    datasets: Vec<Package>,
}

impl RecordedCatalogue {
    /// The Ministry of Culture's catalogue.
    ///
    /// # Errors
    ///
    /// [`CkanError::Recorded`] when the file in this repository is damaged. A test reads it.
    pub fn openculture() -> Result<Self, CkanError> {
        Self::read(include_str!("../../recorded/openculture.json"))
    }

    /// Read a recorded list.
    ///
    /// # Errors
    ///
    /// [`CkanError::Recorded`] when `text` is not one.
    pub fn read(text: &str) -> Result<Self, CkanError> {
        serde_json::from_str(text).map_err(|e| CkanError::Recorded {
            detail: e.to_string(),
        })
    }

    /// How many datasets the list has, how many files, and how many of those are tables.
    #[must_use]
    pub fn size(&self) -> (usize, usize, usize) {
        let files = || self.datasets.iter().flat_map(|dataset| &dataset.resources);
        let tables = files().filter(|file| file.datastore_active).count();
        (self.datasets.len(), files().count(), tables)
    }

    /// The datasets that answer `query` once `page`, a page of the portal's list, was taken in:
    /// what the client does every hour and with every search, without a network.
    ///
    /// `None` when `page` is not a page of a list, or when `query` cannot be read. The fuzz
    /// target `catalogue_page` asks it about pages no portal would send.
    #[must_use]
    pub fn found_after(&self, page: &[u8], query: &str) -> Option<PackageSearchResult> {
        let page = record::read(&serde_json::from_slice(page).ok()?)?;
        let query = Query::parse(query).ok()?;
        let mut held = Held::from_recorded(self);
        held.take(1, page, self.recorded_at.saturating_add(FRESH_FOR));
        let facets = ["groups", "organization", "res_format"].map(str::to_owned);
        Some(held.search(&[query], (u32::MAX, 0), (&facets, u32::MAX)))
    }
}

/// What a caller must know about a list that an answer was taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListState {
    /// When the whole list was last known to be right, in seconds since 1970.
    pub read_at: u64,
    /// The portal was asked again and did not answer, or has not yet given every page.
    pub stale: bool,
    /// The portal has not been read in full since the program started: this is the copy that
    /// was published with it.
    pub published_copy: bool,
    /// Datasets published after the recorded copy, whose themes the open pages do not say.
    pub unfiled: usize,
}

#[derive(Debug)]
pub(crate) struct Held {
    datasets: BTreeMap<String, Package>,
    themes: Vec<Group>,
    publishers: Vec<Organization>,
    extensions: Vec<String>,
    /// Files known to be loaded as tables, and files known not to be.
    tables: BTreeMap<String, bool>,
    read_at: u64,
    published_copy: bool,
    asked_at: u64,
    failed: bool,
    /// A reading of every page that is under way: the next page, and what was seen so far.
    sweep: Option<(u32, BTreeSet<String>)>,
    unfiled: BTreeSet<String>,
}

impl Held {
    pub(crate) fn from_recorded(recorded: &RecordedCatalogue) -> Self {
        let tables = recorded
            .datasets
            .iter()
            .flat_map(|dataset| &dataset.resources)
            .map(|file| (file.id.clone(), file.datastore_active))
            .collect();
        Self {
            datasets: recorded
                .datasets
                .iter()
                .map(|dataset| (dataset.id.clone(), dataset.clone()))
                .collect(),
            themes: recorded.themes.clone(),
            publishers: recorded.publishers.clone(),
            extensions: recorded.extensions.clone(),
            tables,
            read_at: recorded.recorded_at,
            published_copy: true,
            asked_at: 0,
            failed: false,
            sweep: None,
            unfiled: BTreeSet::new(),
        }
    }

    pub(crate) fn state(&self) -> ListState {
        ListState {
            read_at: self.read_at,
            stale: self.failed || self.sweep.is_some(),
            published_copy: self.published_copy,
            unfiled: self.unfiled.len(),
        }
    }

    /// The page of the list to read now, if one is due at `now`.
    pub(crate) fn due(&self, now: u64) -> Option<u32> {
        let since = now.saturating_sub(self.asked_at);
        let due = if self.failed {
            since >= AFTER_A_FAILURE
        } else if self.sweep.is_some() {
            since >= BETWEEN_PAGES
        } else {
            now.saturating_sub(self.read_at) >= FRESH_FOR
        };
        due.then(|| self.sweep.as_ref().map_or(1, |(page, _)| *page))
    }

    /// Say that a page is being asked for, so that no other call asks for it too.
    pub(crate) fn asking(&mut self, now: u64) {
        self.asked_at = now;
    }

    pub(crate) fn failed(&mut self) {
        self.failed = true;
    }

    /// Take in page `number` of the list, read at `now`.
    pub(crate) fn take(&mut self, number: u32, page: Page, now: u64) {
        self.failed = false;
        let mut known = false;
        let ids: BTreeSet<String> = page.datasets.iter().map(|d| d.id.clone()).collect();
        let empty = ids.is_empty();
        if empty && number == 1 {
            // A portal whose own index is being rebuilt says that it has no dataset at all.
            self.failed = true;
            return;
        }
        for dataset in page.datasets {
            let held = self.datasets.get(&dataset.id);
            if held.is_some_and(|held| held.metadata_modified == dataset.metadata_modified) {
                known = true;
            } else {
                let filed = self.filed(dataset);
                self.datasets.insert(filed.id.clone(), filed);
            }
        }
        let total = page.total;
        let seen = match self.sweep.take() {
            Some((_, mut seen)) if number > 1 => {
                seen.extend(ids);
                seen
            }
            _ if known && total == Some(self.datasets.len()) => {
                self.right_at(now);
                return;
            }
            _ => ids,
        };
        if total.map_or(empty, |total| seen.len() >= total) {
            // Every page was read: what none of them showed is no longer published.
            self.datasets.retain(|id, _| seen.contains(id));
            self.unfiled.retain(|id| seen.contains(id));
            self.right_at(now);
        } else if empty || number >= MOST_PAGES {
            // The pages ran out before the count was reached, or never ran out.
            self.failed = true;
        } else {
            self.sweep = Some((number.saturating_add(1), seen));
        }
    }

    fn right_at(&mut self, now: u64) {
        self.read_at = now;
        self.published_copy = false;
    }

    /// Add what the portal's open pages leave out: the slug, the themes, the publisher's slug
    /// and which files are loaded as tables.
    pub(crate) fn filed(&mut self, mut dataset: Package) -> Package {
        if let Some(held) = self.datasets.get(&dataset.id) {
            dataset.name.clone_from(&held.name);
            dataset.groups.clone_from(&held.groups);
        } else {
            self.unfiled.insert(dataset.id.clone());
        }
        if self.unfiled.contains(&dataset.id) {
            let unstated = (THEMES_NOT_STATED.to_owned(), Value::Bool(true));
            dataset.extra.extend([unstated]);
        }
        if let Some(publisher) = &mut dataset.organization {
            if let Some(known) = self.publishers.iter().find(|p| p.id == publisher.id) {
                *publisher = known.clone();
            } else {
                publisher.name.clone_from(&publisher.id);
                self.publishers.push(publisher.clone());
            }
        }
        for file in &mut dataset.resources {
            file.datastore_active = self.is_table(&file.id).unwrap_or(false);
        }
        dataset
    }

    /// Whether a file is loaded as a table, when that is known.
    pub(crate) fn is_table(&self, file: &str) -> Option<bool> {
        self.tables.get(file).copied()
    }

    pub(crate) fn learn_table(&mut self, file: &str, loaded: bool) {
        self.tables.insert(file.to_owned(), loaded);
        for dataset in self.datasets.values_mut() {
            for held in dataset.resources.iter_mut().filter(|held| held.id == file) {
                held.datastore_active = loaded;
            }
        }
    }

    /// The number of the dataset `id` names, by slug or by number.
    pub(crate) fn number_of(&self, id: &str) -> Option<&str> {
        if let Some((number, _)) = self.datasets.get_key_value(id) {
            return Some(number);
        }
        self.datasets
            .values()
            .find(|dataset| dataset.name == id)
            .map(|dataset| dataset.id.as_str())
    }

    /// The file `id`, and the dataset it belongs to.
    pub(crate) fn file(&self, id: &str) -> Option<&Resource> {
        self.datasets
            .values()
            .flat_map(|dataset| &dataset.resources)
            .find(|file| file.id == id)
    }

    /// The status this catalogue would give of itself. Its version is not on any open page.
    pub(crate) fn status(&self) -> StatusShow {
        StatusShow {
            ckan_version: None,
            extensions: self.extensions.clone(),
            site_title: None,
            site_description: None,
            site_url: None,
            locale_default: None,
            error_emails_to: None,
        }
    }

    pub(crate) fn themes(&self) -> &[Group] {
        &self.themes
    }

    pub(crate) fn publishers(&self) -> &[Organization] {
        &self.publishers
    }

    /// One page of the datasets that answer every one of `queries`, best first and then latest
    /// change first, which is the portal's own order.
    pub(crate) fn search(
        &self,
        queries: &[Query],
        (rows, start): (u32, u32),
        (facets, most): (&[String], u32),
    ) -> PackageSearchResult {
        let mut found: Vec<(u32, &Package)> = self
            .datasets
            .values()
            .filter_map(|dataset| {
                let score = queries.iter().try_fold(0_u32, |sum, query| {
                    Some(sum.saturating_add(query.score(dataset)?))
                })?;
                Some((score, dataset))
            })
            .collect();
        found.sort_by(|(a, x), (b, y)| {
            b.cmp(a)
                .then_with(|| y.metadata_modified.cmp(&x.metadata_modified))
                .then_with(|| x.id.cmp(&y.id))
        });
        PackageSearchResult {
            count: found.len() as u64,
            search_facets: facets
                .iter()
                .map(|field| (field.clone(), counted(&found, field, most)))
                .collect(),
            results: found
                .into_iter()
                .skip(start as usize)
                .take(rows as usize)
                .map(|(_, dataset)| dataset.clone())
                .collect(),
        }
    }
}

/// How many datasets hold each value of a field, most common first, as the portal counts them.
fn counted(found: &[(u32, &Package)], field: &str, most: u32) -> Value {
    let mut counts: BTreeMap<&str, u64> = BTreeMap::new();
    for (_, dataset) in found {
        for value in values(dataset, field).into_iter().collect::<BTreeSet<_>>() {
            *counts.entry(value).or_default() += 1;
        }
    }
    let mut counts: Vec<(&str, u64)> = counts.into_iter().collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let items: Vec<Value> = counts
        .into_iter()
        .take(most as usize)
        .map(|(name, count)| json!({"name": name, "display_name": name, "count": count}))
        .collect();
    Value::Object(Map::from_iter([
        ("title".to_owned(), Value::String(field.to_owned())),
        ("items".to_owned(), Value::Array(items)),
    ]))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

    use super::{AFTER_A_FAILURE, BETWEEN_PAGES, FRESH_FOR, Held, MOST_PAGES, RecordedCatalogue};
    use crate::models::Package;
    use crate::open_routes::query::Query;
    use crate::open_routes::record::Page;

    const START: u64 = 1_000_000;

    fn dataset(id: &str, modified: &str) -> Package {
        Package {
            id: id.to_owned(),
            name: format!("slug-of-{id}"),
            metadata_modified: Some(modified.to_owned()),
            ..Package::default()
        }
    }

    /// Five datasets, `a` changed last.
    fn held() -> Held {
        let datasets: Vec<Package> = [("a", "5"), ("b", "4"), ("c", "3"), ("d", "2"), ("e", "1")]
            .map(|(id, modified)| dataset(id, modified))
            .to_vec();
        let text = serde_json::json!({"recorded_at": START, "extensions": [], "themes": [],
            "publishers": [], "datasets": datasets});
        Held::from_recorded(&RecordedCatalogue::read(&text.to_string()).unwrap())
    }

    fn page(datasets: &[(&str, &str)], total: usize) -> Page {
        Page {
            datasets: datasets.iter().map(|(id, at)| dataset(id, at)).collect(),
            total: Some(total),
        }
    }

    fn ids(held: &Held) -> Vec<String> {
        let found = held.search(&[Query::Everything], (100, 0), (&[], 0));
        found
            .results
            .into_iter()
            .map(|dataset| dataset.id)
            .collect()
    }

    #[test]
    fn one_page_is_enough_while_it_also_shows_something_unchanged() {
        let mut held = held();
        let now = START + FRESH_FOR;
        assert_eq!(held.due(now - 1), None);
        assert_eq!(held.due(now), Some(1));
        held.take(1, page(&[("f", "6"), ("a", "5")], 6), now);
        assert_eq!(ids(&held), ["f", "a", "b", "c", "d", "e"]);
        let state = held.state();
        assert!(!state.stale && !state.published_copy);
        assert_eq!((state.read_at, state.unfiled), (now, 1));
        assert_eq!(held.due(now + FRESH_FOR - 1), None);
    }

    #[test]
    fn a_missing_dataset_is_dropped_once_every_page_was_read() {
        let mut held = held();
        let now = START + FRESH_FOR;
        // `c` was taken down, so the count is one short of what is held.
        held.asking(now);
        held.take(1, page(&[("a", "5"), ("b", "4")], 4), now);
        assert!(held.state().stale);
        assert_eq!(ids(&held).len(), 5, "nothing is dropped on a guess");
        assert_eq!(held.due(now + BETWEEN_PAGES - 1), None);
        assert_eq!(held.due(now + BETWEEN_PAGES), Some(2));
        held.take(2, page(&[("d", "2"), ("e", "1")], 4), now + BETWEEN_PAGES);
        assert_eq!(ids(&held), ["a", "b", "d", "e"]);
        assert!(!held.state().stale);
        assert_eq!(held.state().read_at, now + BETWEEN_PAGES);
    }

    #[test]
    fn a_catalogue_touched_as_a_whole_is_read_page_after_page_and_keeps_its_slugs() {
        let mut held = held();
        held.take(1, page(&[("a", "9"), ("b", "9")], 5), START);
        assert_eq!(held.state().read_at, START, "not yet known to be right");
        held.take(2, page(&[("c", "9"), ("d", "9")], 5), START + 10);
        held.take(3, page(&[("e", "9")], 5), START + 20);
        assert!(!held.state().stale);
        let found = held.search(&[Query::Everything], (100, 0), (&[], 0));
        assert!(found.results.iter().all(|d| d.name.starts_with("slug-of-")));
        assert!(
            found
                .results
                .iter()
                .all(|d| d.metadata_modified.as_deref() == Some("9"))
        );
    }

    #[test]
    fn a_portal_that_does_not_answer_is_left_alone_and_the_reading_goes_on_later() {
        let mut held = held();
        let now = START + FRESH_FOR;
        held.take(1, page(&[("a", "9"), ("b", "9")], 5), now);
        held.asking(now + 10);
        held.failed();
        assert_eq!(held.due(now + 10 + AFTER_A_FAILURE - 1), None);
        assert_eq!(held.due(now + 10 + AFTER_A_FAILURE), Some(2));
        assert!(held.state().stale);
    }

    #[test]
    fn pages_that_run_out_early_or_never_drop_nothing() {
        let mut early = held();
        early.take(1, page(&[("a", "9")], 50), START);
        early.take(2, page(&[], 50), START);
        assert_eq!(ids(&early).len(), 5);
        assert!(early.state().stale);

        let mut endless = held();
        for number in 1..=MOST_PAGES {
            let id = format!("n{number}");
            endless.asking(START);
            endless.take(number, page(&[(&id, "9")], usize::MAX), START);
        }
        assert!(endless.state().stale);
        assert_eq!(endless.due(START + BETWEEN_PAGES), None);
    }

    #[test]
    fn a_list_that_comes_back_empty_is_a_failure_and_drops_nothing() {
        for total in [Some(0), None] {
            let mut list = held();
            let nothing = Page {
                datasets: Vec::new(),
                total,
            };
            list.take(1, nothing, START + FRESH_FOR);
            assert_eq!(ids(&list).len(), 5, "total {total:?}");
            assert!(list.state().stale && list.state().published_copy);
            assert_eq!(list.due(START + FRESH_FOR + AFTER_A_FAILURE), Some(1));
        }
    }

    #[test]
    fn values_are_counted_once_per_dataset_and_the_most_common_come_first() {
        let mut held = held();
        for (id, formats) in [("a", "CSV CSV XLS"), ("b", "XLS"), ("c", "PDF")] {
            let package = held.datasets.get_mut(id).unwrap();
            package.resources = formats
                .split(' ')
                .map(|format| crate::models::Resource {
                    format: Some(format.to_owned()),
                    ..crate::models::Resource::default()
                })
                .collect();
        }
        let found = held.search(
            &[Query::Everything],
            (0, 0),
            (&["res_format".to_owned()], 2),
        );
        assert_eq!(found.facet_values("res_format"), ["XLS", "CSV"]);
        assert_eq!(found.count, 5);
        assert!(found.results.is_empty());
    }
}
