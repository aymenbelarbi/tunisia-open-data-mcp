//! Does every tool that returns portal text actually clean it?
//!
//! # The defect this exists to prevent, in its own words
//!
//! `SECURITY-MODEL.md` states, as *the* control against prompt injection:
//!
//! > Portal free text is capped and stripped of control characters
//! > (`tn_mcp_security::Budget::sanitize_text`) **and** labelled
//! > `portal_sourced_text`.
//!
//! On 2026-08-04, of the twenty-two tools that return portal text:
//!
//! - **fifteen** did neither half — no cleaning, no label;
//! - **three** attached the label and skipped the treatment. `read_pdf_resource`
//!   returned `lopdf`'s raw output under a caveat saying it had been cleaned;
//! - **two** did clean, but attached the label only *when* something had been
//!   stripped, which says the opposite of what the label means: untrusted is the
//!   resting state of a government portal's title, not an event. One of those
//!   two cleaned three of its sixteen fields, leaving `title_ar` and `notes_ar`
//!   raw — the fields where a right-to-left override does its best work.
//!
//! Every one of those was written by someone who knew the rule. The rule was
//! simply re-decided per tool, and a decision made twenty-two times is a
//! decision that will eventually be made wrongly.
//!
//! # Why this is a source-level check and not a live one
//!
//! The honest version of "drive hostile text through every tool" needs a portal
//! that will return hostile text, which no portal in this family will. Mocking
//! twenty-three responses would test the mocks.
//!
//! So the shape is the one that has worked twice already in this repository —
//! the tool-count guard and the prescribed-name ledger: **an explicit list, and
//! a rule about it that fails by naming the thing that broke.** The unit tests
//! in each module do the behavioural half, driving real bidi overrides and
//! over-long strings through the row mappers; this half makes sure a new tool
//! cannot quietly skip having one.
//!
//! Adding a tool that returns portal text means adding a line to [`ASSEMBLERS`].
//! That is the point: it is one line, and it is refused if the module it names
//! does not clean.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;

/// The tool surface, as published to clients.
const GOLDEN: &str = include_str!("../golden/tool-surface.txt");

/// The security model, which states the control being checked.
const SECURITY_MODEL: &str = include_str!("../../../docs/01-program/SECURITY-MODEL.md");

/// Where each tool's result is assembled, and whether it carries portal text.
///
/// `portal_text: false` is a claim about the tool, not an excuse: it means the
/// result is built entirely from values this repository holds, written here or
/// recorded here and reviewed. The tools that make it are pinned in
/// [`only_a_tool_over_recorded_tables_is_exempt_from_cleaning`], and the recorded
/// text is put through the sanitiser in
/// [`the_recorded_names_are_what_the_sanitiser_leaves`].
struct Assembler {
    tool: &'static str,
    /// Every module involved in building this tool's result.
    ///
    /// A slice rather than one file because a tool legitimately spans two:
    /// `get_ins_observations` cleans in `observations.rs`, at the boundary
    /// where an observation gains its attribution, and labels in `server.rs`,
    /// where the envelope is built. The first draft of this ledger assumed one
    /// module per tool and reported that tool as unlabelled — the rule was
    /// right and the bookkeeping was not.
    modules: &'static [Module],
    portal_text: bool,
}

/// One file, and its source read at compile time.
struct Module {
    /// Path shown in a failure, so the message points somewhere.
    path: &'static str,
    source: &'static str,
}

impl Assembler {
    /// Whether any module involved in this tool contains `needle`.
    fn any_module_contains(&self, needle: &str) -> bool {
        self.modules.iter().any(|m| m.source.contains(needle))
    }

    /// Whether any module involved in this tool builds or takes a `Sanitiser` in code.
    fn any_module_uses_the_sanitiser(&self) -> bool {
        self.modules.iter().any(|m| uses_the_sanitiser(m.source))
    }

    /// The files a failure should point at.
    fn where_to_look(&self) -> String {
        self.modules
            .iter()
            .map(|m| m.path)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// One line per published tool.
///
/// Ordered by module so a reader can see the grouping; the tests sort what they
/// need. Keep in step with `golden/tool-surface.txt` —
/// [`every_published_tool_has_an_entry`] enforces that in both directions.
const ASSEMBLERS: &[Assembler] = &[
    // ---- tn-opendata-mcp ------------------------------------------------
    Assembler {
        tool: "search_tunisian_open_data",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/catalog.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/catalog.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "get_dataset_metadata",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/server.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/server.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "get_resource_schema",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/server.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/server.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "list_themes",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/server.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/server.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "list_organizations",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/server.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/server.rs"),
        }],
        portal_text: true,
    },
    // Exempt until 2026-12-09, on the reasoning that a portal report is availability,
    // capabilities and a host, all measured or configured here. Two fields are not: the
    // CKAN version the portal reported, and the reason its check failed, which quotes what
    // it answered. Both reached the model raw; `sanitisation_behaviour.rs` found the first.
    Assembler {
        tool: "list_portals",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/server.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/server.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "query_tabular_dataset",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/rows.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/rows.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "read_tabular_resource",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/rows.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/rows.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "read_pdf_resource",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/rows.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/rows.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "find_cultural_sites",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/places.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/places.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "find_cultural_events",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/places.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/places.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "find_transport_stops",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/places.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/places.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "list_climate_stations",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/climate.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/climate.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "get_climate_observations",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/climate.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/climate.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "find_agricultural_cooperatives",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/agri.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/agri.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "find_crop_production_data",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/agri.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/agri.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "find_water_resource_data",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/agri.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/agri.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "find_taxi_lines",
        modules: &[Module {
            path: "crates/tn-ckan-server/src/taxi.rs",
            source: include_str!("../../../crates/tn-ckan-server/src/taxi.rs"),
        }],
        portal_text: true,
    },
    // ---- tn-environnement-mcp -------------------------------------------
    Assembler {
        tool: "list_environment_inventories",
        modules: &[Module {
            path: "crates/tn-html-crawl/src/environnement_server.rs",
            source: include_str!("../../../crates/tn-html-crawl/src/environnement_server.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "read_environment_inventory",
        modules: &[Module {
            path: "crates/tn-html-crawl/src/environnement_server.rs",
            source: include_str!("../../../crates/tn-html-crawl/src/environnement_server.rs"),
        }],
        portal_text: true,
    },
    // ---- tn-publications-mcp ---------------------------------------------
    Assembler {
        tool: "list_publications",
        modules: &[Module {
            path: "crates/tn-publications/src/server.rs",
            source: include_str!("../../../crates/tn-publications/src/server.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "list_publication_issues",
        modules: &[Module {
            path: "crates/tn-publications/src/server.rs",
            source: include_str!("../../../crates/tn-publications/src/server.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "get_foreign_trade",
        modules: &[Module {
            path: "crates/tn-publications/src/server.rs",
            source: include_str!("../../../crates/tn-publications/src/server.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "search_public_procurement",
        modules: &[Module {
            path: "crates/tn-publications/src/server.rs",
            source: include_str!("../../../crates/tn-publications/src/server.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "read_publication_text",
        modules: &[Module {
            path: "crates/tn-publications/src/server.rs",
            source: include_str!("../../../crates/tn-publications/src/server.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "read_publication_table",
        modules: &[Module {
            path: "crates/tn-publications/src/server.rs",
            source: include_str!("../../../crates/tn-publications/src/server.rs"),
        }],
        portal_text: true,
    },
    // ---- tn-geo-mcp ------------------------------------------------------
    // The two that find administrative units answer from tables recorded in
    // `crates/tn-geo/data/` and reviewed there. The one that finds places reads publishers, and
    // the one that reads grids takes numbers from them and no text.
    Assembler {
        tool: "find_administrative_areas",
        modules: &[Module {
            path: "crates/tn-geo-server/src/areas.rs",
            source: include_str!("../../../crates/tn-geo-server/src/areas.rs"),
        }],
        portal_text: false,
    },
    Assembler {
        tool: "find_containing_areas",
        modules: &[Module {
            path: "crates/tn-geo-server/src/containing.rs",
            source: include_str!("../../../crates/tn-geo-server/src/containing.rs"),
        }],
        portal_text: false,
    },
    Assembler {
        tool: "find_geographic_features",
        modules: &[Module {
            path: "crates/tn-geo-server/src/features/mod.rs",
            source: include_str!("../../../crates/tn-geo-server/src/features/mod.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "read_grid_values",
        modules: &[Module {
            path: "crates/tn-geo-server/src/grids/mod.rs",
            source: include_str!("../../../crates/tn-geo-server/src/grids/mod.rs"),
        }],
        portal_text: false,
    },
    Assembler {
        tool: "find_geographic_sources",
        modules: &[Module {
            path: "crates/tn-geo-server/src/evidence/plan.rs",
            source: include_str!("../../../crates/tn-geo-server/src/evidence/plan.rs"),
        }],
        portal_text: false,
    },
    // The records of places and zones, cleaned, come from the module of the tool that lists them.
    Assembler {
        tool: "get_geographic_evidence",
        modules: &[
            Module {
                path: "crates/tn-geo-server/src/evidence/answer.rs",
                source: include_str!("../../../crates/tn-geo-server/src/evidence/answer.rs"),
            },
            Module {
                path: "crates/tn-geo-server/src/features/mod.rs",
                source: include_str!("../../../crates/tn-geo-server/src/features/mod.rs"),
            },
        ],
        portal_text: true,
    },
    Assembler {
        tool: "list_geographic_layers",
        modules: &[Module {
            path: "crates/tn-geo-server/src/layers.rs",
            source: include_str!("../../../crates/tn-geo-server/src/layers.rs"),
        }],
        portal_text: false,
    },
    // ---- tn-ins-mcp ------------------------------------------------------
    Assembler {
        tool: "list_ins_cubes",
        modules: &[Module {
            path: "crates/tn-ins-client/src/server.rs",
            source: include_str!("../../../crates/tn-ins-client/src/server.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "describe_ins_cube",
        modules: &[Module {
            path: "crates/tn-ins-client/src/server.rs",
            source: include_str!("../../../crates/tn-ins-client/src/server.rs"),
        }],
        portal_text: true,
    },
    Assembler {
        tool: "search_ins_indicators",
        modules: &[Module {
            path: "crates/tn-ins-client/src/server.rs",
            source: include_str!("../../../crates/tn-ins-client/src/server.rs"),
        }],
        portal_text: true,
    },
    // The values themselves are attributed in `observations.rs`, which is where the
    // cleaning has to happen: `AttributedSeries::build` cleans every field of an
    // `AttributedLine` and its `Point`s. The element names are fetched in `server.rs` and
    // cleaned there too, inside `build`, with everything else.
    Assembler {
        tool: "get_ins_observations",
        modules: &[
            Module {
                path: "crates/tn-ins-client/src/observations.rs",
                source: include_str!("../../../crates/tn-ins-client/src/observations.rs"),
            },
            Module {
                path: "crates/tn-ins-client/src/server.rs",
                source: include_str!("../../../crates/tn-ins-client/src/server.rs"),
            },
        ],
        portal_text: true,
    },
    // ---- tn-interieur-mcp -----------------------------------------------
    // A CakePHP site with no API, so every string these return was scraped
    // out of HTML someone else controls — titles, category labels, producing
    // directorate names, and every cell of every published table.
    Assembler {
        tool: "search_interior_datasets",
        modules: &[
            Module {
                path: "crates/tn-html-crawl/src/interieur_server.rs",
                source: include_str!("../../../crates/tn-html-crawl/src/interieur_server.rs"),
            },
            // `text_caveats` lives here and attaches the caveat for both
            // servers in this crate. Listed rather than copied: a second copy
            // of that helper is exactly the shape of defect this suite exists
            // to catch.
            Module {
                path: "crates/tn-html-crawl/src/environnement_server.rs",
                source: include_str!("../../../crates/tn-html-crawl/src/environnement_server.rs"),
            },
        ],
        portal_text: true,
    },
    Assembler {
        tool: "get_administrative_divisions",
        modules: &[
            Module {
                path: "crates/tn-html-crawl/src/interieur_server.rs",
                source: include_str!("../../../crates/tn-html-crawl/src/interieur_server.rs"),
            },
            Module {
                path: "crates/tn-html-crawl/src/environnement_server.rs",
                source: include_str!("../../../crates/tn-html-crawl/src/environnement_server.rs"),
            },
        ],
        portal_text: true,
    },
    Assembler {
        tool: "get_interior_dataset",
        modules: &[
            Module {
                path: "crates/tn-html-crawl/src/interieur_server.rs",
                source: include_str!("../../../crates/tn-html-crawl/src/interieur_server.rs"),
            },
            Module {
                path: "crates/tn-html-crawl/src/environnement_server.rs",
                source: include_str!("../../../crates/tn-html-crawl/src/environnement_server.rs"),
            },
        ],
        portal_text: true,
    },
    // The deep-research pair. One entry each rather than four, because the
    // ledger is keyed by tool *name* and all six servers publish these two
    // names — so every module that assembles either is listed together, and a
    // server that added `search` without cleaning would be caught by the module
    // it was added to being absent from this list.
    Assembler {
        tool: "search",
        modules: &[
            Module {
                path: "crates/tn-ckan-server/src/server.rs",
                source: include_str!("../../../crates/tn-ckan-server/src/server.rs"),
            },
            Module {
                path: "crates/tn-html-crawl/src/environnement_server.rs",
                source: include_str!("../../../crates/tn-html-crawl/src/environnement_server.rs"),
            },
            Module {
                path: "crates/tn-html-crawl/src/interieur_server.rs",
                source: include_str!("../../../crates/tn-html-crawl/src/interieur_server.rs"),
            },
            Module {
                path: "crates/tn-publications/src/server.rs",
                source: include_str!("../../../crates/tn-publications/src/server.rs"),
            },
            Module {
                path: "crates/tn-ins-client/src/server.rs",
                source: include_str!("../../../crates/tn-ins-client/src/server.rs"),
            },
        ],
        portal_text: true,
    },
    Assembler {
        tool: "fetch",
        modules: &[
            Module {
                path: "crates/tn-ckan-server/src/server.rs",
                source: include_str!("../../../crates/tn-ckan-server/src/server.rs"),
            },
            Module {
                path: "crates/tn-html-crawl/src/environnement_server.rs",
                source: include_str!("../../../crates/tn-html-crawl/src/environnement_server.rs"),
            },
            Module {
                path: "crates/tn-html-crawl/src/interieur_server.rs",
                source: include_str!("../../../crates/tn-html-crawl/src/interieur_server.rs"),
            },
            Module {
                path: "crates/tn-publications/src/server.rs",
                source: include_str!("../../../crates/tn-publications/src/server.rs"),
            },
            Module {
                path: "crates/tn-ins-client/src/server.rs",
                source: include_str!("../../../crates/tn-ins-client/src/server.rs"),
            },
        ],
        portal_text: true,
    },
];

/// Tool names in `golden/tool-surface.txt`, without their server prefix.
fn published() -> BTreeSet<&'static str> {
    GOLDEN
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split_whitespace().nth(1))
        .collect()
}

#[test]
fn every_published_tool_has_an_entry() {
    let published = published();
    let listed: BTreeSet<&str> = ASSEMBLERS.iter().map(|a| a.tool).collect();

    let missing: Vec<&str> = published.difference(&listed).copied().collect();
    assert!(
        missing.is_empty(),
        "these tools are published but say nothing about where their result is \
         assembled, so nothing checks whether they clean portal text: {missing:?}\n\
         Add an entry to ASSEMBLERS in this file."
    );

    // The other direction, so a removed tool does not leave a stale entry that
    // makes the count look right.
    let stale: Vec<&str> = listed.difference(&published).copied().collect();
    assert!(
        stale.is_empty(),
        "ASSEMBLERS names tools that are no longer published: {stale:?}"
    );
}

/// Whether `source` uses `Sanitiser` in code: a construction, a parameter or a field
/// of that type. Not a comment, and not a `use` line, which is what the plain substring
/// test accepted (#211). This is still only a hint about the source; the guard that a
/// tool's output is clean is the behavioural sweep in `sanitisation_behaviour.rs`.
fn uses_the_sanitiser(source: &str) -> bool {
    source.lines().any(|line| {
        let line = line.trim_start();
        !line.starts_with("//")
            && !line.starts_with("use ")
            && (line.contains("Sanitiser::new(")
                || line.contains(": &mut Sanitiser")
                || line.contains(": &Sanitiser")
                || line.contains(": Sanitiser")
                || line.contains("tn_mcp_security::Sanitiser"))
    })
}

#[test]
fn a_mention_of_the_sanitiser_is_not_a_use_of_it() {
    // The deliberately unsanitised module: it names the type in a comment and imports it,
    // and does neither of the things that clean text.
    let unsanitised = "use tn_mcp_security::Sanitiser;\n// TODO: run Sanitiser over the title\n\
        fn title(raw: &str) -> String { raw.to_owned() }\n";
    assert!(!uses_the_sanitiser(unsanitised));
    let sanitised = "fn title(raw: &str) -> String {\n    let mut clean = Sanitiser::new(b);\n\
        clean.text(raw)\n}\n";
    assert!(uses_the_sanitiser(sanitised));
    let parameter = "fn render(clean: &mut Sanitiser, raw: &str) -> String { clean.text(raw) }";
    assert!(uses_the_sanitiser(parameter));
}

#[test]
fn every_tool_that_returns_portal_text_cleans_it() {
    // The rule, stated once: the module that assembles the result must use the
    // shared `Sanitiser`. Not `sanitize_text` directly — the whole point of the
    // type is that it also carries the record of whether anything changed, and
    // a module reaching past it is a module that has to remember to report.
    let mut offenders = Vec::new();
    for assembler in ASSEMBLERS {
        if assembler.portal_text && !assembler.any_module_uses_the_sanitiser() {
            offenders.push(format!(
                "{} ({})",
                assembler.tool,
                assembler.where_to_look()
            ));
        }
    }
    assert!(
        offenders.is_empty(),
        "these tools return portal-authored text and their module never touches \
         `tn_mcp_security::Sanitiser`:\n  {}\n\
         Portal free text is capped and stripped of control characters before it \
         reaches a caller — see docs/01-program/SECURITY-MODEL.md.",
        offenders.join("\n  ")
    );
}

#[test]
fn every_tool_that_returns_portal_text_says_so() {
    // The label half of the same control. A caller that reads only `caveats`
    // still has to learn that what follows is text a government portal wrote.
    let mut offenders = Vec::new();
    for assembler in ASSEMBLERS {
        // Two ways to satisfy this, and no more. Either the module names the
        // caveat itself, or it calls `tn_mcp_common::text_caveats`, which is the
        // *only* shared helper that emits it — three modules had that logic
        // written out, two of them byte-identical and the third in
        // envelope-builder shape, and it moved to one place.
        //
        // Named rather than loosened: a module that emits the label some fourth
        // way must still fail here, because this test is what would notice.
        let labelled = assembler.any_module_contains("Caveat::PortalSourcedText")
            || assembler.any_module_contains("text_caveats");
        if assembler.portal_text && !labelled {
            offenders.push(format!(
                "{} ({})",
                assembler.tool,
                assembler.where_to_look()
            ));
        }
    }
    assert!(
        offenders.is_empty(),
        "these tools return portal-authored text without a `portal_sourced_text` \
         caveat:\n  {}",
        offenders.join("\n  ")
    );
}

#[test]
fn only_a_tool_over_recorded_tables_is_exempt_from_cleaning() {
    // An exemption is a claim, and a claim needs a reviewer. Keeping the count
    // pinned means adding one shows up as a diff on this line rather than as a
    // quiet `portal_text: false`.
    let exempt: Vec<&str> = ASSEMBLERS
        .iter()
        .filter(|a| !a.portal_text)
        .map(|a| a.tool)
        .collect();

    // Empty from 2026-12-09, when the one exemption, `list_portals`, turned out to return two
    // strings the portal wrote, until the geography tools of 2027-01-02: they answer from
    // tables in the repository, and the test below proves those hold nothing to clean (#746).
    // `read_grid_values` reads publishers and takes no text from them: numbers out of a grid, the
    // time of a file as a day, and words from this project's table of layers (#755).
    // `find_geographic_sources` answers from this project's tables of sources (#773).
    assert_eq!(
        exempt,
        [
            "find_administrative_areas",
            "find_containing_areas",
            "read_grid_values",
            "find_geographic_sources",
            "list_geographic_layers"
        ],
        "the set of tools that claim to return no text a portal wrote at run time has \
         changed. Each claim is a promise that every field of the result was measured, \
         configured or recorded in this repository. Re-read the tool and update this test \
         deliberately."
    );
}

/// The exemption above, proved rather than promised: every name in the recorded tables is
/// exactly what the sanitiser would have left of it.
#[test]
fn the_recorded_names_are_what_the_sanitiser_leaves() {
    let mut clean = tn_mcp_security::Sanitiser::new(tn_mcp_security::Budget::default());
    let mut read = 0;
    for unit in tn_geo::divisions::divisions() {
        let names = [
            Some(unit.french),
            Some(unit.arabic),
            unit.full_french,
            unit.full_arabic,
        ];
        for name in names.into_iter().flatten() {
            assert_eq!(clean.text(name), name, "unit {}", unit.code);
            read += 1;
        }
    }
    assert!(read > 4_000, "only {read} names were read");
    assert!(!clean.changed());
}

#[test]
fn the_security_model_still_states_the_control_this_enforces() {
    // A guard that outlives the rule it enforces is worse than no guard: it
    // passes forever while protecting nothing. If the control is reworded or
    // withdrawn, this fails and the two are reconciled on purpose.
    assert!(
        SECURITY_MODEL.contains("sanitize_text"),
        "SECURITY-MODEL.md no longer names the sanitisation function, so the rule \
         this suite enforces may have changed"
    );
    assert!(
        SECURITY_MODEL.contains("portal_sourced_text"),
        "SECURITY-MODEL.md no longer names the `portal_sourced_text` label"
    );
}

/// The sentence announcing sanitisation is the constant, never a rewrite of it.
///
/// `Sanitiser::REMOVED` exists so the modules — in the words of its own doc
/// comment — "do not each invent a slightly different sentence for the same
/// event". Nine sites announce that event. Eight used the constant and
/// `taxi.rs` hand-wrote its own: *"…removed from at least one **line** before
/// returning it"* against the constant's *"…from at least one **portal-authored
/// field**"*. Same sanitiser, same trigger, two sentences, so a model comparing
/// two tools' caveats would reasonably infer two different things happened.
///
/// The check is the phrase most likely to be retyped rather than the whole
/// sentence, because a near-copy is the failure and a near-copy will not match
/// the constant.
#[test]
fn no_module_writes_its_own_sentence_for_the_sanitisation_caveat() {
    // The distinctive middle of `Sanitiser::REMOVED`. A module reaching for the
    // constant never contains this literally; one retyping the sentence does.
    const RETYPED: &str = "bidi overrides or over-long text were removed";

    let mut offenders = Vec::new();
    for assembler in ASSEMBLERS {
        for module in assembler.modules {
            if module.source.contains(RETYPED) {
                offenders.push(module.path);
            }
        }
    }
    offenders.sort_unstable();
    offenders.dedup();

    assert!(
        offenders.is_empty(),
        "these modules spell out the sanitisation caveat instead of using \
         `Sanitiser::REMOVED`:\n  {}\n\n\
         The constant exists precisely so one event has one sentence. A module that \
         rewrites it produces a caveat that reads as a different finding.",
        offenders.join("\n  ")
    );

    // And the constant is genuinely what the modules use, so the check above is
    // not passing because nothing announces sanitisation any more.
    let announcing = ASSEMBLERS
        .iter()
        .filter(|a| a.any_module_contains("Sanitiser::REMOVED"))
        .count();
    assert!(
        announcing > 5,
        "only {announcing} tools reach for `Sanitiser::REMOVED`; either the caveat has \
         been dropped or this test is looking for the wrong name"
    );
}

#[test]
fn the_guard_would_notice_a_module_that_stopped_cleaning() {
    // The check above passes when nothing is wrong, which is also what a check
    // that has quietly stopped working looks like. This drives the same rule
    // over a module-shaped string that does not clean, and asserts it is
    // caught — so the guard is known to bite without anyone having to break the
    // tree to find out.
    // Driven through `any_module_contains` — the method the real checks call —
    // over a synthetic assembler, rather than `.contains`ed here over a literal.
    // The literal form was the whole weakness: it re-implemented the rule, so
    // deleting or misspelling the real one left this green.
    // The path deliberately does not name a directory in the tree.
    // `the_two_ledgers_cover_the_same_modules` in `provenance.rs` reads this
    // file as text and requires every module path it finds to be one that suite
    // also audits. A synthetic fixture is not a module and must not look like
    // one — it failed exactly that way when first written, and then a second
    // time when the comment explaining it quoted the pattern being scanned for.
    let pretend = Assembler {
        tool: "find_pretend_things",
        modules: &[Module {
            path: "(synthetic fixture, not a module in the tree)",
            source: "fn build() -> Place { Place { name: row.name.clone() } }",
        }],
        portal_text: true,
    };
    assert!(
        !pretend.any_module_contains("Sanitiser"),
        "a module that forwards portal text raw must not satisfy the rule"
    );
    assert!(
        !pretend.any_module_contains("Caveat::PortalSourcedText"),
        "nor the labelling rule"
    );

    // And the same method says yes when the module does clean, so a rule that
    // answered `false` for everything would not pass by refusing the negative
    // case alone.
    let cleans = Assembler {
        tool: "find_pretend_things",
        modules: &[Module {
            path: "(synthetic fixture, not a module in the tree)",
            source: "let clean = Sanitiser::new(budget).text(&row.name); \
                     caveats.push(Caveat::PortalSourcedText);",
        }],
        portal_text: true,
    };
    assert!(
        cleans.any_module_contains("Sanitiser"),
        "a module that does clean must satisfy the rule; if this fails the needle is a \
         typo and every check using it is vacuously true"
    );
    assert!(
        cleans.any_module_contains("Caveat::PortalSourcedText"),
        "and the labelling rule"
    );

    // And the real modules do satisfy it, so the strings being searched for are
    // not typos that would make every check vacuously pass.
    let real = ASSEMBLERS
        .iter()
        .find(|a| a.tool == "find_taxi_lines")
        .expect("find_taxi_lines is listed");
    assert!(real.any_module_contains("Sanitiser"));
    assert!(real.any_module_contains("Caveat::PortalSourcedText"));
}

// ==================================================================== error paths
//
// # The blind spot this closes
//
// Everything above audits **result assemblers**: the code that builds what a tool returns
// when it succeeds. That is where the twenty-two-tool audit of 2026-08-04 looked, and the
// rule it enforces has held there since.
//
// A tool failure is also a string the model reads, and nothing checked those at all. On
// 2026-08-20, of the four `impl From<E> for ToolFailure` conversions in the workspace,
// **three passed portal-authored text straight through**:
//
// - `tn-http` put the first 200 bytes of any 4xx response body into the message. Its own
//   doc comment called the field *"a short, redacted excerpt"*; nothing redacted it, so
//   any portal able to answer 4xx could put control characters and instructions into a
//   string the model reads.
// - `tn-ckan-client` rendered `CkanError::Api` as `"{portal} rejected {action}:
//   {message}"`, where `message` is CKAN's own — reachable on any call a portal chose to
//   reject.
// - `tn-tabular` rendered parser messages, and the parsers quote the file: `calamine`
//   names the zip entry it could not find, and a workbook names its own entries.
//
// Each was written by someone who knew the rule. The suite above could not see any of
// them, because the rule was written about the success path and the failure path is a
// different function in a different file.
//
// # The shape
//
// The same one that has worked three times here: an explicit ledger, and a rule about it
// that fails by naming what broke, plus a check that the ledger cannot fall behind the
// tree. `every_conversion_is_in_the_ledger` scans for `impl From<…> for ToolFailure` and
// fails on one nobody has classified — which is the half that makes the rest durable.

/// One `impl From<E> for ToolFailure`.
struct ErrorPath {
    /// The error type converted.
    error: &'static str,
    /// The module holding the conversion.
    conversion: &'static str,
    /// Whether any variant's `Display` can carry text a portal wrote.
    portal_text: bool,
    /// Where that text is cleaned, and the needle proving it — file, needle.
    ///
    /// A list because cleaning does not have to happen in the conversion. `tn-http`
    /// redacts at construction instead, in `client.rs`, which is *earlier* and therefore
    /// better: the raw bytes never enter the error value at all.
    cleaned_in: &'static [(&'static str, &'static str)],
    /// The portal-authored field that makes it necessary, or why there is none.
    because: &'static str,
}

const ERROR_PATHS: &[ErrorPath] = &[
    ErrorPath {
        error: "HttpError",
        conversion: "crates/tn-http/src/mcp.rs",
        portal_text: true,
        cleaned_in: &[("crates/tn-http/src/client.rs", "fn redact_excerpt")],
        because: "UpstreamClientError.body_excerpt is the portal's own 4xx response body",
    },
    ErrorPath {
        error: "CkanError",
        conversion: "crates/tn-ckan-client/src/mcp.rs",
        portal_text: true,
        cleaned_in: &[("crates/tn-ckan-client/src/mcp.rs", "Sanitiser::new")],
        because: "CkanError::Api renders CKAN's own `message` field",
    },
    ErrorPath {
        error: "TabularError",
        conversion: "crates/tn-tabular/src/mcp.rs",
        portal_text: true,
        cleaned_in: &[("crates/tn-tabular/src/mcp.rs", "Sanitiser::new")],
        because: "Malformed.detail is the parser's message, and parsers quote the file",
    },
];

/// Every conversion that can carry portal text must clean it somewhere.
#[test]
fn every_error_path_that_reaches_the_model_cleans_portal_text() {
    for path in ERROR_PATHS {
        if !path.portal_text {
            continue;
        }
        assert!(
            !path.cleaned_in.is_empty(),
            "{}: carries portal text ({}) and names nowhere that cleans it",
            path.error,
            path.because
        );
        for (file, needle) in path.cleaned_in {
            let source = std::fs::read_to_string(repo_path(file))
                .unwrap_or_else(|e| panic!("{}: cannot read {file}: {e}", path.error));
            assert!(
                source.contains(needle),
                "{}: {file} no longer contains `{needle}`, so the portal text it is \
                 responsible for cleaning ({}) now reaches the model raw",
                path.error,
                path.because
            );
        }
    }
}

/// The ledger cannot fall behind the tree.
///
/// Without this, a fourth conversion added tomorrow is simply absent — and absent is what
/// every one of the three defects above looked like.
#[test]
fn every_conversion_is_in_the_ledger() {
    let mut found: BTreeSet<String> = BTreeSet::new();
    for entry in walk(&repo_path("crates")) {
        let Ok(source) = std::fs::read_to_string(&entry) else {
            continue;
        };
        for line in source.lines() {
            let line = line.trim();
            // Only the impl header, never a doc comment discussing one — `error.rs` in
            // `tn-mcp-common` explains at length why a blanket impl was rejected, and
            // counting that sentence as a conversion is exactly the mistake the live-suite
            // scheduling guard made twice.
            if line.starts_with("impl From<") && line.contains("> for ToolFailure") {
                let relative = tn_conformance::relative(&entry, &repo_path(""));
                found.insert(relative);
            }
        }
    }

    assert!(
        found.len() >= 3,
        "only {} conversions found; the scan is broken, not the tree: {found:?}",
        found.len()
    );

    let listed: BTreeSet<&str> = ERROR_PATHS.iter().map(|p| p.conversion).collect();
    for file in &found {
        assert!(
            listed.contains(file.as_str()),
            "{file} converts an error into a ToolFailure and is not in ERROR_PATHS. \
             Add it, and say whether its Display can carry text a portal wrote — a \
             message a model reads is as much an injection surface as a result field."
        );
    }
    for path in ERROR_PATHS {
        assert!(
            found.contains(path.conversion),
            "ERROR_PATHS names {}, which no longer holds a conversion",
            path.conversion
        );
    }
}

/// Repo-relative path.
fn repo_path(relative: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

/// Every `.rs` file under a directory.
fn walk(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n == "target") {
                    continue;
                }
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    out
}
