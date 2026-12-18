//! Properties the column resolvers must hold over every schema ever recorded.
//!
//! # Why this suite, when `columns.rs` already has unit tests
//!
//! Those tests check the resolvers against **one** corpus, openculture's 87
//! resources, and they check specific answers: this spelling resolves to that
//! column. That is the right shape for the cases somebody thought of. It says
//! nothing about the 720 resources in the other three surveys, and nothing at
//! all about the answers nobody thought to assert.
//!
//! These are the invariants instead — properties that must hold for *every*
//! resource in *every* recorded survey, checked exhaustively rather than
//! sampled:
//!
//! 1. A resolver never names a column the resource does not have.
//! 2. Fields whose answers would contradict each other never share a column,
//!    and the overlaps that *are* legitimate are enumerated rather than
//!    tolerated.
//! 3. Resolution is deterministic, and independent of the order the portal
//!    happens to list columns in.
//! 4. Nothing panics, on any input, including inputs no portal would send.
//!
//! # What these found on their first run
//!
//! **Property 3 failed on 61 resources.** The name resolver took the first
//! column matching its prefix, so the answer depended on the order CKAN
//! returned `fields` in. On 34 of them that meant resolving to `nom_ar` rather
//! than `nom_fr` — the same pair of columns, opposite answers — while
//! `columns.rs` documented, and a unit test "proved", that a Latin name is
//! preferred. The test proved it only for names written in Arabic *script*; a
//! Latin-transliterated `_ar` suffix went straight past. Fixed by choosing
//! among the matches rather than scanning, with a total order.
//!
//! **Property 2 failed as first written**, and the property was the thing that
//! was wrong. `Nom de la nappe` is both the name of an aquifer and the key its
//! rows are grouped by; forbidding all overlap would have meant picking one of
//! two true answers. It now forbids the pairs that would make an answer
//! *wrong*, and pins the seven resources where a legitimate overlap occurs.
//!
//! **The corpus check failed too**, and caught a bug in this file: the loader
//! read only one of the two `fields` shapes the surveys use, so 360 of the 807
//! resources were silently absent from every property above.
//!
//! # No `proptest`, and why
//!
//! Generated strings are the wrong inputs for this problem. What these
//! resolvers actually face is `lmsHt lmbdhwr@ mn lqmH lSlb` — CP850 mojibake of
//! transliterated Arabic — `Non_ de _ festivals`, `Lattitude`, and 807 more
//! spellings that a generator would never produce and that nobody would think
//! to write down. The corpus **is** the input distribution, recorded from the
//! live portals. Property 4 is the only one where arbitrary input is the point,
//! and it is covered by a hostile list held here, which costs no dependency and
//! stays readable.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;

use tn_ckan_server::{Field, has_coordinates, resolve, resolve_all};

/// One recorded survey.
struct Corpus {
    name: &'static str,
    json: &'static str,
}

/// Every schema survey in the repository.
///
/// Four portals, 807 resources. Adding a survey means adding a line, and every
/// property below then covers it.
const CORPORA: &[Corpus] = &[
    Corpus {
        name: "openculture",
        json: include_str!("../../../fixtures/ckan/openculture_datastore_schemas.json"),
    },
    Corpus {
        name: "agridata (climate and general)",
        json: include_str!("../../../fixtures/ckan/agridata_datastore_schemas.json"),
    },
    Corpus {
        name: "agridata (crop and water subjects)",
        json: include_str!("../../../fixtures/ckan/agridata_domain_schemas.json"),
    },
    Corpus {
        name: "transport",
        json: include_str!("../../../fixtures/ckan/transport_datastore_schemas.json"),
    },
];

/// One resource: how to name it in a failure, and its columns.
struct Resource {
    corpus: &'static str,
    id: String,
    columns: Vec<String>,
}

/// Every resource in every survey, flattened.
fn every_resource() -> Vec<Resource> {
    let mut all = Vec::new();
    for corpus in CORPORA {
        let parsed: serde_json::Value =
            serde_json::from_str(corpus.json).expect("a recorded survey parses");
        let resources = parsed
            .get("resources")
            .and_then(serde_json::Value::as_array)
            .expect("every survey has a `resources` array");

        for resource in resources {
            let id = resource
                .get("resource_id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("<no resource_id>")
                .to_owned();
            // Two shapes, because two scripts recorded these: the DataStore
            // surveys keep CKAN's `{"id", "type"}` objects, and the domain
            // survey keeps bare column names. Reading only the first shape
            // silently dropped 360 of the 807 resources from every property
            // below — which the corpus-size check caught on the first run.
            let columns = resource
                .get("fields")
                .and_then(serde_json::Value::as_array)
                .map(|fields| {
                    fields
                        .iter()
                        .filter_map(|f| match f {
                            serde_json::Value::String(name) => Some(name.as_str()),
                            other => other.get("id").and_then(serde_json::Value::as_str),
                        })
                        // `_id` is CKAN's own row key, present on every
                        // DataStore resource and never a data column.
                        .filter(|id| *id != "_id")
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();

            all.push(Resource {
                corpus: corpus.name,
                id,
                columns,
            });
        }
    }
    all
}

#[test]
fn the_corpus_is_as_large_as_it_claims() {
    // Every property below is only as strong as the corpus it runs over, and a
    // fixture that quietly lost its resources would make all of them pass
    // vacuously. Pinned so shrinkage is a failure rather than a relief.
    let all = every_resource();
    assert_eq!(
        all.len(),
        807,
        "the recorded surveys hold a different number of resources than when \
         these properties were written"
    );
    // Every resource but two — both records of `gouvernorat-en-chiffres-2021`,
    // which holds nothing upstream but CKAN's own `_id`. A drop here means the
    // loader stopped understanding a fixture's shape, which is how this check
    // earned its place: the first version of it read only one of the two
    // `fields` shapes and quietly tested 446.
    let with_columns = all.iter().filter(|r| !r.columns.is_empty()).count();
    assert_eq!(
        with_columns, 805,
        "the loader is seeing columns for a different number of resources than \
         the surveys record; check whether a fixture changed shape"
    );
}

#[test]
fn a_resolver_never_names_a_column_the_resource_does_not_have() {
    // The most basic contract, and the one a caller depends on hardest:
    // `year_column` and `place_column` are handed straight to
    // `query_tabular_dataset` as filter keys. A name that is not in the
    // resource is a query that fails upstream with nothing to explain it.
    for resource in every_resource() {
        for (field, column) in resolve_all(&resource.columns) {
            assert!(
                resource.columns.contains(&column),
                "{}: resource {} resolved {field:?} to `{column}`, which is not \
                 one of its columns: {:?}",
                resource.corpus,
                resource.id,
                resource.columns
            );
        }
    }
}

/// Field pairs that must never resolve to the same column.
///
/// Not every overlap is a defect, which is the correction this list encodes.
/// `Nom de la nappe` — the name of an aquifer — is genuinely both the name of
/// the thing and the key the rows are grouped by, and refusing to admit that
/// would mean picking one of two true answers.
///
/// These pairs are different: sharing a column would make an answer *wrong*.
const INCOMPATIBLE: &[(Field, Field)] = &[
    // Both axes of a coordinate on one column puts every place on a diagonal.
    (Field::Latitude, Field::Longitude),
    // Agridata's tables are year-by-place grids. One column for both axes is
    // not a grid, and `find_crop_production_data` would advertise it as one.
    (Field::Year, Field::Place),
    // The fallback exists precisely to be a *different* column: 239 of 302
    // national museums have an empty French name and a populated Arabic one.
    (Field::Name, Field::NameFallback),
    // A name that is also the period would give every row of a time series the
    // same label.
    (Field::Name, Field::Year),
];

#[test]
fn fields_that_would_contradict_each_other_never_share_a_column() {
    for resource in every_resource() {
        let resolved = resolve_all(&resource.columns);

        for (left, right) in INCOMPATIBLE {
            let (Some(a), Some(b)) = (resolved.get(left), resolved.get(right)) else {
                continue;
            };
            assert_ne!(
                a, b,
                "{}: resource {} resolved both {left:?} and {right:?} to `{a}`, \
                 which cannot be true of both. Columns: {:?}",
                resource.corpus, resource.id, resource.columns
            );
        }
    }
}

#[test]
fn the_overlaps_that_are_allowed_are_the_ones_that_were_measured() {
    // The other half of the correction. Permitting *some* overlap is only
    // honest if the permitted set is written down: a new one is a resolver
    // becoming more ambiguous, and this is where that shows up.
    let mut overlapping = 0_usize;
    for resource in every_resource() {
        let resolved = resolve_all(&resource.columns);
        let mut claimed: BTreeMap<&str, Vec<Field>> = BTreeMap::new();
        for (field, column) in &resolved {
            claimed.entry(column.as_str()).or_default().push(*field);
        }
        for (column, fields) in claimed {
            if fields.len() > 1 {
                overlapping += 1;
                assert_eq!(
                    fields,
                    vec![Field::Name, Field::Place],
                    "{}: resource {} shares `{column}` between {fields:?}, which \
                     is not the one overlap this corpus is known to contain",
                    resource.corpus,
                    resource.id
                );
            }
        }
    }
    // Seven, and all seven are `Nom de la nappe` on a groundwater table —
    // four resources, three of which appear in two surveys. The name of an
    // aquifer is both what the row is called and what it is keyed by, so
    // resolving it as both is the true answer rather than an ambiguity.
    assert_eq!(
        overlapping, 7,
        "a different number of resources have a column claimed by two fields \
         than when this was measured (2026-08-04)"
    );
}

#[test]
fn resolution_does_not_depend_on_the_order_the_portal_lists_columns() {
    // CKAN returns `fields` in table order, which is a property of how the
    // resource was uploaded rather than of what it means. A resolver that
    // picks the first plausible column instead of the best one would give two
    // answers for the same resource depending on the day it was surveyed.
    //
    // Reversal rather than a shuffle: deterministic, and it is the permutation
    // that most reliably exposes a first-match-wins bug.
    for resource in every_resource() {
        let mut reversed = resource.columns.clone();
        reversed.reverse();

        let forwards = resolve_all(&resource.columns);
        let backwards = resolve_all(&reversed);

        assert_eq!(
            forwards, backwards,
            "{}: resource {} resolves differently when its columns are listed \
             in the other order.\n  forwards:  {forwards:?}\n  backwards: {backwards:?}\n  \
             columns: {:?}",
            resource.corpus, resource.id, resource.columns
        );
    }
}

#[test]
fn resolution_is_idempotent_and_agrees_with_itself() {
    // `resolve_all` and `resolve` are two entry points onto the same decision.
    // A caller reaching for one must not get a different answer from the other,
    // and `has_coordinates` is a third path that must agree with both.
    for resource in every_resource() {
        let all = resolve_all(&resource.columns);

        for field in Field::ALL {
            assert_eq!(
                resolve(field, &resource.columns).as_ref(),
                all.get(&field),
                "{}: resource {} disagrees between `resolve({field:?})` and \
                 `resolve_all`",
                resource.corpus,
                resource.id
            );
        }

        assert_eq!(
            has_coordinates(&resource.columns),
            all.contains_key(&Field::Latitude) && all.contains_key(&Field::Longitude),
            "{}: resource {} disagrees between `has_coordinates` and `resolve_all`",
            resource.corpus,
            resource.id
        );
    }
}

#[test]
fn a_resolved_name_is_never_a_count_column() {
    // The specific confusion this corpus produces: a table listing libraries
    // per governorate has a column counting them, and calling that column the
    // *name* would give every row the same "name". Checked over the whole
    // corpus rather than the two examples the unit tests name.
    for resource in every_resource() {
        let Some(name) = resolve(Field::Name, &resource.columns) else {
            continue;
        };
        let folded: String = name
            .to_lowercase()
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        assert!(
            // Every count spelling the corpus has: `Nombre_…`, the portal's own
            // `Nonbre_lacs`, `Nbr_…`, `Nbre_…` and `Nb_…`.
            !["nombre", "nonbre", "nbr", "nb"]
                .iter()
                .any(|prefix| folded.starts_with(prefix)),
            "{}: resource {} resolved its name column to `{name}`, which counts \
             things rather than naming one",
            resource.corpus,
            resource.id
        );
    }
}

/// Inputs no portal would send, which a resolver must survive anyway.
///
/// Held here rather than generated: these are the shapes that have historically
/// broken string handling in this project — an uppercase accent that
/// `to_ascii_lowercase` leaves alone, CP850 mojibake, bidi overrides, and text
/// whose byte length and character length disagree.
fn hostile_columns() -> Vec<String> {
    let mut columns = vec![
        String::new(),
        " ".to_owned(),
        "\t\n".to_owned(),
        "_id".to_owned(),
        "NOM".to_owned(),
        "Évapotranspiration Horaire".to_owned(),
        "ÉVAPOTRANSPIRATION".to_owned(),
        "lmsHt lmbdhwr@ mn lqmH lSlb".to_owned(),
        "Non_ de _ festivals".to_owned(),
        "المهرجان".to_owned(),
        "\u{202e}nom".to_owned(),
        "nom\u{200b}".to_owned(),
        "\u{feff}Annee".to_owned(),
        "n\u{0301}om".to_owned(), // combining acute — not the precomposed form
        "🏛".to_owned(),
        "0".to_owned(),
        "-".to_owned(),
        "___".to_owned(),
    ];
    // Long, and long in characters rather than bytes, so a byte-wise slice
    // anywhere in the fold would land mid-character.
    columns.push("é".repeat(10_000));
    columns.push("nom".repeat(5_000));
    columns
}

#[test]
fn no_input_makes_a_resolver_panic() {
    // `unsafe_code` is forbidden here, so the failure mode is a panic rather
    // than corruption — and a panic inside a tool call is a protocol error the
    // model cannot read. Every field, against every hostile column, alone and
    // in company.
    let hostile = hostile_columns();

    for field in Field::ALL {
        // One at a time, so a failure names the input.
        for column in &hostile {
            let one = vec![column.clone()];
            let _ = resolve(field, &one);
        }
        // And all at once, which is the case where a resolver's preference
        // order runs over every branch.
        let _ = resolve(field, &hostile);
    }

    let _ = resolve_all(&hostile);
    let _ = has_coordinates(&hostile);
    let _ = resolve_all(&[]);
    assert!(
        !has_coordinates(&[]),
        "a resource with no columns has no coordinates"
    );
}

#[test]
fn the_properties_hold_for_hostile_input_too() {
    // Not just "does not panic": the same contracts. A resolver that answered
    // `Some("nom")` for a resource whose only column is `\u{202e}nom` would be
    // naming a column the resource does not have.
    let hostile = hostile_columns();
    let resolved = resolve_all(&hostile);

    for (field, column) in &resolved {
        assert!(
            hostile.contains(column),
            "{field:?} resolved to `{column}`, which is not in the input"
        );
    }

    let mut seen: BTreeMap<&str, Vec<Field>> = BTreeMap::new();
    for (field, column) in &resolved {
        seen.entry(column.as_str()).or_default().push(*field);
    }
    for (column, fields) in seen {
        assert!(
            fields.len() == 1,
            "`{column}` was claimed by {fields:?} at once"
        );
    }
}

/// #285: `Nonbre_lacs` is a count the portal misspelled, and `Nom_fichier` names a file. The
/// first used to resolve as the name because it starts `non`; the second because it starts
/// `nom`. Neither is what a row is called.
#[test]
fn a_misspelled_count_and_a_file_name_column_are_not_the_name() {
    let columns = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    assert_eq!(resolve(Field::Name, &columns(&["Nonbre_lacs"])), None);
    assert_eq!(
        resolve(Field::Name, &columns(&["Nom_fichier", "Annee"])),
        None
    );
    assert_eq!(
        resolve(
            Field::Name,
            &columns(&["Nonbre_lacs", "Nom_fichier", "Nom_du_site"])
        ),
        Some("Nom_du_site".to_owned())
    );
    // The recorded agridata schemas that carry the misspelling.
    let mut seen = 0;
    for resource in every_resource() {
        if resource.columns.iter().any(|c| c.starts_with("Nonbre")) {
            seen += 1;
            let name = resolve(Field::Name, &resource.columns);
            assert!(
                name.as_deref().is_none_or(|n| !n.starts_with("Nonbre")),
                "{}: {name:?}",
                resource.id
            );
        }
    }
    assert!(seen > 0, "the recorded corpus no longer has `Nonbre_lacs`");
}
