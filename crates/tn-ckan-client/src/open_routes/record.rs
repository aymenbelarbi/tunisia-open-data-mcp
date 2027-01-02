//! A catalogue's records as its linked-data pages give them, read into the types the rest of
//! this crate uses.
//!
//! Two pages carry the same graph in two spellings. The list (`/catalog.jsonld?page=N`) names
//! every property by its full address and wraps every value in a list; one record
//! (`/dataset/<id>.jsonld`) uses prefixes and bare values. Both spellings are read, by the same
//! code, because which page uses which is the software's choice and has changed before.
//!
//! What is left out on purpose: the contact of a dataset (`dcat:contactPoint`), which names
//! people and their mail addresses, and the landing page, which on this portal holds a name
//! where a link belongs. No tool shows either.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::models::{Organization, Package, Resource, Tag};

const DCT: (&str, &str) = ("http://purl.org/dc/terms/", "dct:");
const DCAT: (&str, &str) = ("http://www.w3.org/ns/dcat#", "dcat:");
const FOAF: (&str, &str) = ("http://xmlns.com/foaf/0.1/", "foaf:");
const HYDRA: (&str, &str) = ("http://www.w3.org/ns/hydra/core#", "hydra:");
const OWL: (&str, &str) = ("http://www.w3.org/2002/07/owl#", "owl:");

/// One page of the list, or the one record of a dataset's own page.
#[derive(Debug, Default)]
pub(crate) struct Page {
    /// The datasets, in the order of the page.
    pub datasets: Vec<Package>,
    /// How many datasets the whole catalogue holds. Absent from a dataset's own page.
    pub total: Option<usize>,
}

type Node = Map<String, Value>;

/// Read a page. `None` when the document holds no graph at all, which is a page of another
/// kind answered with a success.
pub(crate) fn read(document: &Value) -> Option<Page> {
    let graph = match document {
        Value::Array(nodes) => nodes,
        Value::Object(whole) => whole.get("@graph")?.as_array()?,
        _ => return None,
    };
    let mut nodes: BTreeMap<&str, &Node> = BTreeMap::new();
    for node in graph.iter().filter_map(Value::as_object) {
        if let Some(id) = node.get("@id").and_then(Value::as_str) {
            nodes.insert(id, node);
        }
    }
    let of_kind = |node: &Node, (long, short): (&str, &str), name: &str| {
        let wanted = [format!("{long}{name}"), format!("{short}{name}")];
        listed(node.get("@type"))
            .filter_map(Value::as_str)
            .any(|kind| wanted.iter().any(|w| w == kind))
    };
    let objects = || graph.iter().filter_map(Value::as_object);
    Some(Page {
        datasets: objects()
            .filter(|node| of_kind(node, DCAT, "Dataset"))
            .filter_map(|node| dataset(node, &nodes))
            .collect(),
        total: objects()
            .filter(|node| of_kind(node, HYDRA, "PagedCollection"))
            .find_map(|node| first(node, HYDRA, "totalItems"))
            .and_then(|total| total.parse().ok()),
    })
}

fn dataset(node: &Node, nodes: &BTreeMap<&str, &Node>) -> Option<Package> {
    let id = first(node, DCT, "identifier").or_else(|| last_segment(node.get("@id")?.as_str()?))?;
    let resources: Vec<Resource> = all(node, DCAT, "distribution")
        .filter_map(|file| nodes.get(file.as_str()).copied())
        .filter_map(|file| resource(file, &id))
        .collect();
    let mut extra = Map::new();
    if let Some(version) = first(node, OWL, "versionInfo") {
        extra.insert("version".to_owned(), Value::String(version));
    }
    Some(Package {
        // The list names a dataset by its number alone; the slug comes from the recorded list.
        name: id.clone(),
        title: first(node, DCT, "title").unwrap_or_default(),
        title_ar: first(node, DCT, "title_ar"),
        notes: first(node, DCT, "description"),
        notes_ar: first(node, DCT, "description_ar"),
        metadata_created: first(node, DCT, "issued"),
        metadata_modified: first(node, DCT, "modified"),
        license_url: first(node, DCT, "license"),
        num_resources: u32::try_from(resources.len()).unwrap_or(u32::MAX),
        organization: first(node, DCT, "publisher").map(|address| Organization {
            id: last_segment(&address).unwrap_or_default(),
            title: nodes
                .get(address.as_str())
                .and_then(|publisher| first(publisher, FOAF, "name")),
            ..Organization::default()
        }),
        temporal_frequency: first(node, DCT, "accrualPeriodicity"),
        tags: all(node, DCAT, "keyword")
            .map(|name| Tag {
                name,
                ..Tag::default()
            })
            .collect(),
        resources,
        id,
        extra,
        ..Package::default()
    })
}

fn resource(node: &Node, dataset: &str) -> Option<Resource> {
    Some(Resource {
        id: last_segment(node.get("@id")?.as_str()?)?,
        package_id: Some(dataset.to_owned()),
        name: first(node, DCT, "title"),
        name_ar: first(node, DCT, "title_ar"),
        description: first(node, DCT, "description"),
        format: first(node, DCT, "format"),
        url: first(node, DCAT, "downloadURL")
            .or_else(|| first(node, DCAT, "accessURL"))
            .unwrap_or_default(),
        mimetype: first(node, DCAT, "mediaType"),
        size: first(node, DCAT, "byteSize").map(Value::String),
        created: first(node, DCT, "issued"),
        last_modified: first(node, DCT, "modified"),
        ..Resource::default()
    })
}

/// Every value of a property, whichever spelling of its name and its value the page uses.
fn all(
    node: &Node,
    (long, short): (&str, &str),
    name: &str,
) -> impl Iterator<Item = String> + use<> {
    [format!("{long}{name}"), format!("{short}{name}")]
        .into_iter()
        .flat_map(|key| listed(node.get(&key)).filter_map(plain).collect::<Vec<_>>())
        .collect::<Vec<_>>()
        .into_iter()
}

fn first(node: &Node, vocabulary: (&str, &str), name: &str) -> Option<String> {
    all(node, vocabulary, name).find(|value| !value.trim().is_empty())
}

/// A value, or each value of a list of them.
fn listed(value: Option<&Value>) -> impl Iterator<Item = &Value> {
    let (many, one) = match value {
        Some(Value::Array(values)) => (values.as_slice(), None),
        other => (&[][..], other),
    };
    many.iter().chain(one)
}

/// The text of one value: bare, under `@value`, or an address under `@id`.
fn plain(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Object(node) => node
            .get("@value")
            .or_else(|| node.get("@id"))
            .and_then(plain),
        _ => None,
    }
}

fn last_segment(address: &str) -> Option<String> {
    address
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .filter(|segment| !segment.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

    use super::read;
    use serde_json::json;

    /// The same dataset in the spelling of the list and in the spelling of its own page.
    fn both() -> [serde_json::Value; 2] {
        let base = "http://portal.example/dataset/08c95ea0-c467-4921-8f6d-5b283855ba26";
        let file = format!("{base}/resource/be40822f-f1c8-46cc-9a6b-cea187e53071");
        let publisher = "http://portal.example/organization/d86aa48c-bfb0-451f-9be5-36b13aa595e0";
        [
            json!([
                {"@id": base, "@type": ["http://www.w3.org/ns/dcat#Dataset"],
                 "http://purl.org/dc/terms/identifier": [{"@value": "08c95ea0-c467-4921-8f6d-5b283855ba26"}],
                 "http://purl.org/dc/terms/title": [{"@value": "Abonnés"}],
                 "http://purl.org/dc/terms/modified": [{"@type": "http://www.w3.org/2001/XMLSchema#dateTime", "@value": "2026-12-28T07:55:58.931372"}],
                 "http://purl.org/dc/terms/publisher": [{"@id": publisher}],
                 "http://www.w3.org/ns/dcat#contactPoint": [{"@id": "_:n1"}],
                 "http://www.w3.org/ns/dcat#keyword": [{"@value": "Nabeul"}, {"@value": "2025"}],
                 "http://www.w3.org/ns/dcat#distribution": [{"@id": file}]},
                {"@id": file, "@type": ["http://www.w3.org/ns/dcat#Distribution"],
                 "http://purl.org/dc/terms/format": [{"@value": "CSV"}],
                 "http://www.w3.org/ns/dcat#accessURL": [{"@id": "http://portal.example/a.csv"}]},
                {"@id": publisher, "@type": ["http://xmlns.com/foaf/0.1/Organization"],
                 "http://xmlns.com/foaf/0.1/name": [{"@value": "Ministère"}]},
                {"@id": "_:n1", "@type": ["http://www.w3.org/2006/vcard/ns#Organization"],
                 "http://www.w3.org/2006/vcard/ns#fn": [{"@value": "A Person"}]},
                {"@id": "http://portal.example/catalog.jsonld?page=1",
                 "@type": ["http://www.w3.org/ns/hydra/core#PagedCollection"],
                 "http://www.w3.org/ns/hydra/core#totalItems": [{"@type": "http://www.w3.org/2001/XMLSchema#integer", "@value": 330}]}
            ]),
            json!({"@context": {}, "@graph": [
                {"@id": base, "@type": "dcat:Dataset",
                 "dct:identifier": "08c95ea0-c467-4921-8f6d-5b283855ba26",
                 "dct:title": "Abonnés",
                 "dct:modified": {"@type": "xsd:dateTime", "@value": "2026-12-28T07:55:58.931372"},
                 "dct:publisher": {"@id": publisher},
                 "dcat:contactPoint": {"@id": "_:n1"},
                 "dcat:keyword": ["Nabeul", "2025"],
                 "dcat:distribution": {"@id": file}},
                {"@id": file, "@type": "dcat:Distribution", "dct:format": "CSV",
                 "dcat:accessURL": {"@id": "http://portal.example/a.csv"}},
                {"@id": publisher, "@type": "foaf:Organization", "foaf:name": "Ministère"},
                {"@id": "_:n1", "@type": "vcard:Organization", "vcard:fn": "A Person"}
            ]}),
        ]
    }

    #[test]
    fn the_two_spellings_read_the_same() {
        let [list, own] = both().map(|document| read(&document).expect("a graph"));
        assert_eq!(list.total, Some(330));
        assert_eq!(own.total, None);
        let [list, own] = [list, own].map(|page| serde_json::to_value(page.datasets).unwrap());
        assert_eq!(list, own);
        assert_eq!(list[0]["title"], "Abonnés");
        assert_eq!(list[0]["organization"]["title"], "Ministère");
        assert_eq!(list[0]["tags"][1]["name"], "2025");
        assert_eq!(
            list[0]["resources"][0]["id"],
            "be40822f-f1c8-46cc-9a6b-cea187e53071"
        );
        assert_eq!(
            list[0]["resources"][0]["url"],
            "http://portal.example/a.csv"
        );
    }

    #[test]
    fn a_contact_never_reaches_a_record() {
        for document in both() {
            let page = read(&document).expect("a graph");
            let text = serde_json::to_string(&page.datasets).unwrap();
            assert!(!text.contains("A Person"), "{text}");
        }
    }

    #[test]
    fn a_page_of_another_kind_is_not_an_empty_catalogue() {
        assert!(read(&json!({"error": "no"})).is_none());
        assert!(read(&json!("<html>")).is_none());
    }
}
