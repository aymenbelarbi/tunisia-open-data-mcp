//! #205: an explicit JSON `null` in a field that is a plain value in practice is that
//! field's default, not a failure of the whole response.
//!
//! One half-filled dataset used to fail the page it was on, so a search lost every good
//! dataset beside it. Each case below puts a null in one named field and keeps two good
//! datasets in the same response.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

use tn_ckan_client::PackageSearchResult;

fn good(name: &str) -> serde_json::Value {
    serde_json::json!({
        "id": format!("id-{name}"),
        "name": name,
        "title": format!("Title {name}"),
        "num_resources": 1,
        "tags": [{ "name": "road" }],
        "groups": [],
        "resources": [{
            "id": format!("res-{name}"),
            "url": "https://catalog.data.gov.tn/file.csv",
            "datastore_active": true
        }]
    })
}

fn page_with(bad: serde_json::Value) -> PackageSearchResult {
    let body = serde_json::json!({ "count": 3, "results": [good("a"), bad, good("c")] });
    serde_json::from_value(body).expect("a null in one dataset must not fail the page")
}

#[test]
fn an_explicit_null_in_each_plain_field_parses_and_the_neighbours_survive() {
    let nulled: [(&str, &str); 5] = [
        ("title", "/title"),
        ("num_resources", "/num_resources"),
        ("resource url", "/resources/0/url"),
        ("datastore_active", "/resources/0/datastore_active"),
        ("tag name", "/tags/0/name"),
    ];
    for (label, pointer) in nulled {
        let mut bad = good("b");
        *bad.pointer_mut(pointer).expect(label) = serde_json::Value::Null;
        let page = page_with(bad);
        assert_eq!(page.results.len(), 3, "{label}");
        assert_eq!(page.results[0].name, "a", "{label}");
        assert_eq!(page.results[2].title, "Title c", "{label}");
        assert_eq!(page.results[1].name, "b", "{label}");
    }
}

#[test]
fn a_null_takes_the_fields_default() {
    let mut bad = good("b");
    for key in ["title", "num_resources", "tags", "id", "name"] {
        *bad.pointer_mut(&format!("/{key}")).expect(key) = serde_json::Value::Null;
    }
    *bad.pointer_mut("/resources/0/datastore_active").unwrap() = serde_json::Value::Null;
    *bad.pointer_mut("/resources/0/url").unwrap() = serde_json::Value::Null;
    let page = page_with(bad);
    let package = &page.results[1];
    assert_eq!(package.title, "");
    assert_eq!(package.num_resources, 0);
    assert!(package.tags.is_empty());
    assert!(!package.resources[0].datastore_active);
    assert_eq!(package.resources[0].url, "");
}
