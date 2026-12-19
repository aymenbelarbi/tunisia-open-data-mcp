//! The cube catalogue, parsed from `GetStructure`.

use quick_xml::events::Event;
use serde::{Deserialize, Serialize};

use crate::error::InsError;
use crate::xml;

const OP: &str = "GetStructure";

/// What a dimension is used for.
///
/// Prognoz reports this as `DimensionType`. It matters because the indicator
/// dimension carries the attribution this crate refuses to publish without,
/// and the time dimension is not selectable the way the others are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DimensionKind {
    /// The indicator dimension — what is being measured.
    Indicator,
    /// A geographic dimension.
    Region,
    /// Time.
    Calendar,
    /// Anything else, including `UNITS`.
    Custom,
}

impl DimensionKind {
    fn parse(raw: &str) -> Self {
        match raw.to_ascii_lowercase().as_str() {
            "indicator" => Self::Indicator,
            "region" => Self::Region,
            "calendar" | "time" => Self::Calendar,
            _ => Self::Custom,
        }
    }
}

/// One dimension of a cube.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dimension {
    /// Stable id, used in `GetDimensionElements`.
    pub id: String,
    /// Numeric key.
    pub key: String,
    /// Display name, tidied.
    pub name: String,
    /// What it is for.
    pub kind: DimensionKind,
    /// When the portal last updated it, verbatim.
    pub last_updated: Option<String>,
}

/// One statistical cube.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cube {
    /// Stable id — `C_NSO`, or an `OBJ*`.
    pub id: String,
    /// Numeric key.
    pub key: String,
    /// Display name, tidied.
    ///
    /// Tidied because several cube names contain literal tab characters.
    pub name: String,
    /// Description as published, **not** repaired.
    pub description: Option<String>,
    /// Dimensions, in the order the portal lists them.
    pub dimensions: Vec<Dimension>,
    /// The years the cube **claims** to cover.
    ///
    /// Declared coverage, which is not actual coverage and must not be reported
    /// as such — the spec asks for the two to be kept separate, and this portal
    /// shows why. `C_NSO` declares 1970–2050, while the actual data behind one
    /// of its indicators runs 2000–2014. Only `GetDataBorders` knows the second
    /// number, and only for a specific selection.
    ///
    /// Useful for one thing: rejecting a window that cannot possibly overlap,
    /// before spending a request on a portal that is slow and fragile.
    pub declared_period: Option<DeclaredPeriod>,
}

/// The years a cube says it covers.
///
/// Present only when the portal declares both years. A cube that declares one
/// year, or neither, has no declared period: a year here is never a stand-in
/// for "unknown".
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
pub struct DeclaredPeriod {
    /// First year claimed.
    pub start_year: i64,
    /// Last year claimed.
    pub finish_year: i64,
}

impl DeclaredPeriod {
    /// Whether a requested window could overlap what is claimed.
    ///
    /// Deliberately permissive: a window that *might* overlap is allowed
    /// through, because the declaration is a claim rather than a measurement
    /// and refusing on it would turn a portal's optimism into our error.
    #[must_use]
    pub const fn could_overlap(&self, from: i64, to: i64) -> bool {
        from <= self.finish_year && to >= self.start_year
    }
}

impl Cube {
    /// The indicator dimension, if this cube has one.
    #[must_use]
    pub fn indicator_dimension(&self) -> Option<&Dimension> {
        self.dimensions
            .iter()
            .find(|d| d.kind == DimensionKind::Indicator)
    }

    /// The region dimension, if this cube has one.
    #[must_use]
    pub fn region_dimension(&self) -> Option<&Dimension> {
        self.dimensions
            .iter()
            .find(|d| d.kind == DimensionKind::Region)
    }
}

/// The whole catalogue.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalogue {
    /// Every cube, in portal order.
    pub cubes: Vec<Cube>,
}

impl Catalogue {
    /// Look a cube up by exact id.
    #[must_use]
    pub fn cube(&self, id: &str) -> Option<&Cube> {
        self.cubes.iter().find(|c| c.id == id)
    }

    /// Find a cube by id, suggesting near matches rather than guessing.
    ///
    /// # Errors
    ///
    /// [`InsError::NotFound`] carrying up to five suggestions. Never returns a
    /// "close enough" cube: with 78 of them, silently answering about the wrong
    /// one produces a plausible, wrong statistic.
    pub fn resolve_cube(&self, query: &str) -> Result<&Cube, InsError> {
        if let Some(cube) = self.cube(query) {
            return Ok(cube);
        }
        let needle = query.to_lowercase();
        let mut scored: Vec<(usize, &Cube)> = self
            .cubes
            .iter()
            .filter_map(|c| {
                let haystack = format!("{} {}", c.id, c.name).to_lowercase();
                haystack.contains(&needle).then_some((c.name.len(), c))
            })
            .collect();
        scored.sort_by_key(|(len, _)| *len);

        Err(InsError::NotFound {
            kind: "cube",
            query: query.to_owned(),
            suggestions: scored
                .iter()
                .take(5)
                .map(|(_, c)| format!("{} ({})", c.id, c.name))
                .collect(),
        })
    }
}

/// Parse a `GetStructure` response.
///
/// # Errors
///
/// [`InsError::DtdRefused`] if the document declares a DTD,
/// [`InsError::PortalStatus`] if the portal reports a non-success status, or
/// [`InsError::Malformed`] if the XML cannot be read.
/// Which half of a `<Period>` the parser is inside.
#[derive(Debug, Clone, Copy)]
enum YearField {
    Start,
    Finish,
}

/// The text a character or entity reference stands for.
///
/// The five predefined entities and numeric character references, nothing else. A DTD is
/// refused before parsing, so no other entity can be defined, and a name this does not know
/// is refused rather than dropped: dropping it is how `&amp;` and `&#233;` used to vanish
/// from descriptions. A reference is one character or one predefined entity, so nothing
/// here can expand.
fn reference_text(reference: &quick_xml::events::BytesRef<'_>) -> Result<String, InsError> {
    let malformed = |detail: String| InsError::Malformed {
        operation: OP,
        detail,
    };
    let name: &str = reference;
    if reference.is_char_ref() {
        return match reference.resolve_char_ref() {
            Ok(Some(c)) => Ok(c.to_string()),
            _ => Err(malformed(format!(
                "`&{};` is not a valid character reference",
                name
            ))),
        };
    }
    quick_xml::escape::resolve_xml_entity(name)
        .map(str::to_owned)
        .ok_or_else(|| {
            malformed(format!(
                "`&{};` is not one of the five predefined XML entities, and a DTD that \
                 could define it is refused",
                name
            ))
        })
}

/// Parse a Prognoz `GetStructure` response into the cube catalogue.
///
/// The portal answers **HTTP 200 for failures**, so the body's own root element is the only
/// real signal — which is why this calls `xml::require_root` rather than reading to EOF and
/// returning whatever it accumulated. Three sibling parsers did the latter and turned a
/// portal error into a confident claim that an indicator has no data.
pub fn parse_structure(body: &str) -> Result<Catalogue, InsError> {
    xml::reject_dtd(body, OP)?;

    let mut reader = quick_xml::reader::Reader::from_str(body);
    reader.config_mut().trim_text(false);

    let mut cubes: Vec<Cube> = Vec::new();
    let mut current: Option<Cube> = None;
    let mut in_description = false;
    let mut collected = String::new();
    let mut year_field: Option<YearField> = None;
    // The declared years of the cube being read: (start, finish).
    let mut bounds: (Option<i64>, Option<i64>) = (None, None);
    let mut root_checked = false;
    let mut buf = Vec::new();

    loop {
        let event = reader
            .read_event_into(&mut buf)
            .map_err(|e| InsError::Malformed {
                operation: OP,
                detail: e.to_string(),
            })?;

        match event {
            Event::Start(e) | Event::Empty(e) => match e.name().as_ref() {
                "Structure" => {
                    // The portal answers HTTP 200 even for failures, so the
                    // body's status is the only real signal.
                    xml::check_status(&xml::attr(&e, "Status"), OP)?;
                    root_checked = true;
                }
                "Source" => {
                    if let Some(cube) = current.take() {
                        cubes.push(cube);
                    }
                    bounds = (None, None);
                    current = Some(Cube {
                        id: xml::attr(&e, "Id"),
                        key: xml::attr(&e, "Key"),
                        name: xml::tidy(&xml::attr(&e, "Name")),
                        description: None,
                        dimensions: Vec::new(),
                        declared_period: None,
                    });
                }
                "Dimension" => {
                    if let Some(cube) = current.as_mut() {
                        cube.dimensions.push(Dimension {
                            id: xml::attr(&e, "Id"),
                            key: xml::attr(&e, "Key"),
                            name: xml::tidy(&xml::attr(&e, "Name")),
                            kind: DimensionKind::parse(&xml::attr(&e, "DimensionType")),
                            last_updated: xml::opt_attr(&e, "LastUpdated"),
                        });
                    }
                }
                "Description" => {
                    in_description = true;
                    collected.clear();
                }
                "StartYear" => {
                    year_field = Some(YearField::Start);
                    collected.clear();
                }
                "FinishYear" => {
                    year_field = Some(YearField::Finish);
                    collected.clear();
                }
                _ => {}
            },
            // Text, character and entity references and CDATA arrive as separate events:
            // a reference is not part of the `Text` event around it. The description and
            // the declared years are therefore read whole, from every one of them, and the
            // years are parsed when their element ends (#342).
            Event::Text(t) if year_field.is_some() || in_description => {
                collected.push_str(&t.xml10_content());
            }
            Event::CData(c) if year_field.is_some() || in_description => {
                collected.push_str(&c.into_inner());
            }
            Event::GeneralRef(r) if year_field.is_some() || in_description => {
                collected.push_str(&reference_text(&r)?);
            }
            Event::End(e) => match e.name().as_ref() {
                "StartYear" | "FinishYear" => {
                    // The portal writes Finish before Start, so neither position
                    // nor order can be relied on — only the element names.
                    if let (Some(which), Some(value), Some(cube)) = (
                        year_field.take(),
                        collected.trim().parse().ok(),
                        current.as_mut(),
                    ) {
                        match which {
                            YearField::Start => bounds.0 = Some(value),
                            YearField::Finish => bounds.1 = Some(value),
                        }
                        // A period exists only once both years are known. One
                        // bound alone used to be stored beside a 0 for the
                        // other, and a year 0 is not "unknown" to anything that
                        // reads it: it reached the model as a year and made the
                        // window check refuse every request (#282).
                        cube.declared_period = match bounds {
                            (Some(start_year), Some(finish_year)) => Some(DeclaredPeriod {
                                start_year,
                                finish_year,
                            }),
                            _ => None,
                        };
                    }
                    collected.clear();
                }
                "Description" => {
                    in_description = false;
                    let description = std::mem::take(&mut collected);
                    // The first Description after a Source belongs to the cube;
                    // dimensions have their own, which are empty in practice.
                    if let Some(cube) = current.as_mut()
                        && cube.description.is_none()
                        && !description.trim().is_empty()
                    {
                        cube.description = Some(description.trim().to_owned());
                    }
                }
                "Source" => {
                    if let Some(cube) = current.take() {
                        cubes.push(cube);
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }

    if let Some(cube) = current.take() {
        cubes.push(cube);
    }

    xml::require_root(root_checked, "Structure", OP)?;

    Ok(Catalogue { cubes })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// The one parser that always had this rule keeps it, behaviourally.
    ///
    /// `every_parser_that_reads_a_portal_document_requires_its_root` checks that the call
    /// is present; this checks that it does something. `require_root(true, ..)` would pass
    /// the scan and refuse nothing.
    #[test]
    fn a_response_without_a_structure_root_is_refused() {
        let err = parse_structure(r"<Fault><Reason>down</Reason></Fault>").expect_err("accepted");
        let InsError::Malformed { detail, .. } = &err else {
            panic!("got {err:?}");
        };
        assert!(detail.contains("<Structure>"), "{detail}");
    }

    const STRUCTURE: &str = include_str!("../../../fixtures/ins/get_structure.xml");

    fn catalogue() -> Catalogue {
        parse_structure(STRUCTURE).expect("the recorded GetStructure response should parse")
    }

    #[test]
    fn the_catalogue_holds_the_seventy_eight_cubes_the_portal_publishes() {
        let cat = catalogue();
        assert_eq!(cat.cubes.len(), 78, "the portal published 78 sources");

        // C_NSO plus 77 OBJ* — if that split changes, the portal restructured.
        let obj = cat.cubes.iter().filter(|c| c.id.starts_with("OBJ")).count();
        assert_eq!(obj, 77);
        assert!(cat.cube("C_NSO").is_some());
    }

    #[test]
    fn the_main_cube_has_its_three_dimensions_typed() {
        let cat = catalogue();
        let nso = cat.cube("C_NSO").expect("C_NSO");

        assert_eq!(nso.name, "Socio-économique");
        assert_eq!(nso.dimensions.len(), 3);
        assert_eq!(
            nso.indicator_dimension().map(|d| d.id.as_str()),
            Some("RDS_DICT_INDICATORS_NSO")
        );
        assert_eq!(
            nso.region_dimension().map(|d| d.id.as_str()),
            Some("RDS_DICT_REGIONS_NSO")
        );
        // `UNITS` is a scale dimension, not a region or an indicator.
        assert_eq!(
            nso.dimensions
                .iter()
                .find(|d| d.id == "UNITS")
                .map(|d| d.kind),
            Some(DimensionKind::Custom)
        );
    }

    #[test]
    fn the_published_mojibake_survives_parsing() {
        // C_NSO's description really does begin "Cِette" — a stray Arabic
        // kasra inside a French word. Repairing it silently would be editing a
        // statistics agency's text.
        let cat = catalogue();
        let description = cat.cube("C_NSO").unwrap().description.as_deref().unwrap();
        assert!(
            description.starts_with("Cِette"),
            "expected the mojibake intact, got {description:?}"
        );
    }

    /// A catalogue of one cube whose description is `description` and whose declared
    /// years are `start`..`finish`, both written as XML text.
    fn one_cube(description: &str, start: &str, finish: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><Structure Status=\"Success\"><Sources>\
             <Source Id=\"C_X\" Key=\"1\" Name=\"X\"><Description>{description}</Description>\
             <Period><FinishYear>{finish}</FinishYear><StartYear>{start}</StartYear></Period>\
             </Source></Sources></Structure>"
        )
    }

    fn description_of(xml: &str) -> Result<Option<String>, InsError> {
        Ok(parse_structure(xml)?.cubes.remove(0).description)
    }

    /// #342: the recorded description wrote its line break as `&lt;br&gt;`. The tag is
    /// shown as published, literally, and the two sentences stay apart; the tools say
    /// descriptions are returned as published and not repaired.
    #[test]
    fn the_recorded_description_keeps_its_escaped_break_tag() {
        let cat = catalogue();
        let description = cat
            .cube("OBJ6943049")
            .expect("the cube is in the recording")
            .description
            .as_deref()
            .expect("it has a description");
        assert_eq!(
            description,
            "Projections de la population 2014-2044 par tranches d'âges et sexe.<br>De 2016 à \
             2020, la projection est disponible au niveau gouvernorat."
        );
    }

    #[test]
    fn entity_and_numeric_references_in_a_description_are_resolved() {
        let xml = one_cube(
            "A &amp; B &#233;t&#233; &lt;br&gt; fin &#xE9; &apos;&quot;",
            "2000",
            "2001",
        );
        assert_eq!(
            description_of(&xml).unwrap().as_deref(),
            Some("A & B été <br> fin é '\"")
        );
    }

    #[test]
    fn a_cdata_section_in_a_description_is_kept_as_written() {
        let xml = one_cube(
            "avant <![CDATA[A & <b>B</b>]]> après &amp; fin",
            "2000",
            "2001",
        );
        assert_eq!(
            description_of(&xml).unwrap().as_deref(),
            Some("avant A & <b>B</b> après & fin")
        );
    }

    #[test]
    fn an_unknown_named_entity_is_refused_rather_than_dropped() {
        let xml = one_cube("A&nbsp;B", "2000", "2001");
        let err = description_of(&xml).expect_err("accepted");
        let InsError::Malformed { detail, .. } = &err else {
            panic!("got {err:?}");
        };
        assert!(detail.contains("nbsp"), "{detail}");
    }

    #[test]
    fn an_invalid_character_reference_is_refused() {
        for bad in ["&#0;", "&#xD800;", "&#99999999999;", "&#x;"] {
            let xml = one_cube(&format!("a{bad}b"), "2000", "2001");
            assert!(
                matches!(description_of(&xml), Err(InsError::Malformed { .. })),
                "{bad} was accepted"
            );
        }
    }

    /// #282: one bound alone is no period. It used to be stored beside a 0 for the other
    /// bound, and that 0 reached the model as a year.
    #[test]
    fn a_cube_with_one_readable_bound_declares_no_period() {
        for (start, finish) in [
            ("2014", ""),
            ("", "2020"),
            ("2014", "soon"),
            ("n/a", "2020"),
        ] {
            let cat = parse_structure(&one_cube("d", start, finish)).unwrap();
            assert_eq!(
                cat.cubes.first().and_then(|c| c.declared_period),
                None,
                "start `{start}`, finish `{finish}`"
            );
        }
        // Both readable: unchanged.
        let cat = parse_structure(&one_cube("d", "2014", "2020")).unwrap();
        let period = cat.cubes.first().and_then(|c| c.declared_period);
        assert_eq!(
            period,
            Some(DeclaredPeriod {
                start_year: 2014,
                finish_year: 2020
            })
        );
    }

    /// A bound read for one cube is not carried into the next.
    #[test]
    fn a_bound_does_not_leak_from_one_cube_to_the_next() {
        let xml = "<?xml version=\"1.0\" encoding=\"utf-8\"?><Structure Status=\"Success\"><Sources>\
             <Source Id=\"C_A\" Key=\"1\" Name=\"A\"><Period><StartYear>2001</StartYear></Period></Source>\
             <Source Id=\"C_B\" Key=\"2\" Name=\"B\"><Period><FinishYear>2009</FinishYear></Period></Source>\
             </Sources></Structure>";
        let cat = parse_structure(xml).unwrap();
        assert_eq!(cat.cubes.len(), 2);
        assert!(cat.cubes.iter().all(|c| c.declared_period.is_none()));
    }

    /// A reference splits the text event; the year is read from the whole text, not from
    /// the part before the reference.
    #[test]
    fn a_declared_year_written_with_a_reference_is_read_whole() {
        let xml = one_cube("d", "20&#49;4", "2020");
        let cat = parse_structure(&xml).unwrap();
        let period = cat
            .cubes
            .first()
            .and_then(|c| c.declared_period)
            .expect("a period");
        assert_eq!((period.start_year, period.finish_year), (2014, 2020));
    }

    #[test]
    fn cube_names_come_back_without_the_portals_tabs() {
        let cat = catalogue();
        for cube in &cat.cubes {
            assert!(
                !cube.name.contains('\t'),
                "{} still contains a literal tab: {:?}",
                cube.id,
                cube.name
            );
            assert_eq!(cube.name, cube.name.trim());
        }
    }

    #[test]
    fn every_cube_has_an_id_and_a_key() {
        for cube in &catalogue().cubes {
            assert!(!cube.id.is_empty(), "a cube has no id");
            assert!(!cube.key.is_empty(), "{} has no key", cube.id);
        }
    }

    #[test]
    fn the_real_foreign_trade_cube_is_the_obj_one_not_the_prognoz_sample() {
        // The original spec named `C_FOREIGNTRADE`, which is a stock Prognoz
        // sample and is not in this portal's catalogue.
        let cat = catalogue();
        assert!(
            cat.cube("C_FOREIGNTRADE").is_none(),
            "C_FOREIGNTRADE is a Prognoz sample, not an INS cube"
        );
        assert!(
            cat.cube("OBJ5259409").is_some(),
            "the real one is OBJ5259409"
        );
    }

    #[test]
    fn an_unknown_cube_suggests_rather_than_guesses() {
        let cat = catalogue();
        let err = cat.resolve_cube("socio").unwrap_err();
        let InsError::NotFound { suggestions, .. } = &err else {
            panic!("expected NotFound, got {err}");
        };
        assert!(
            suggestions.iter().any(|s| s.contains("C_NSO")),
            "expected C_NSO among {suggestions:?}"
        );
        // And an exact id still resolves.
        assert_eq!(cat.resolve_cube("C_NSO").unwrap().id, "C_NSO");
    }

    #[test]
    fn a_nonsense_query_gets_no_false_suggestions() {
        let err = catalogue().resolve_cube("zzzz-not-a-cube").unwrap_err();
        let InsError::NotFound { suggestions, .. } = &err else {
            panic!("expected NotFound");
        };
        assert!(suggestions.is_empty(), "invented {suggestions:?}");
    }

    #[test]
    fn a_failure_status_in_the_body_is_an_error_despite_http_200() {
        let body =
            r#"<?xml version="1.0" encoding="utf-8"?><Structure Status="IncorrectRequest"/>"#;
        assert!(matches!(
            parse_structure(body),
            Err(InsError::PortalStatus { .. })
        ));
    }

    #[test]
    fn a_dtd_bearing_response_is_refused() {
        let body = r#"<!DOCTYPE x [<!ENTITY e SYSTEM "file:///etc/passwd">]><Structure Status="Success"/>"#;
        assert!(matches!(
            parse_structure(body),
            Err(InsError::DtdRefused { .. })
        ));
    }
}
