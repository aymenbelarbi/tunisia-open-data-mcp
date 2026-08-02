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
pub fn parse_structure(body: &str) -> Result<Catalogue, InsError> {
    xml::reject_dtd(body, OP)?;

    let mut reader = quick_xml::reader::Reader::from_str(body);
    reader.config_mut().trim_text(false);

    let mut cubes: Vec<Cube> = Vec::new();
    let mut current: Option<Cube> = None;
    let mut in_description = false;
    let mut description = String::new();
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
                b"Structure" => {
                    // The portal answers HTTP 200 even for failures, so the
                    // body's status is the only real signal.
                    xml::check_status(&xml::attr(&e, "Status"), OP)?;
                    root_checked = true;
                }
                b"Source" => {
                    if let Some(cube) = current.take() {
                        cubes.push(cube);
                    }
                    current = Some(Cube {
                        id: xml::attr(&e, "Id"),
                        key: xml::attr(&e, "Key"),
                        name: xml::tidy(&xml::attr(&e, "Name")),
                        description: None,
                        dimensions: Vec::new(),
                    });
                }
                b"Dimension" => {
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
                b"Description" => {
                    in_description = true;
                    description.clear();
                }
                _ => {}
            },
            Event::Text(t) if in_description => {
                // `xml10_content` decodes and resolves the five predefined
                // entities. It does not — and cannot — resolve a custom entity,
                // which is the other half of why a DTD is refused outright.
                if let Ok(text) = t.xml10_content() {
                    description.push_str(&text);
                }
            }
            Event::End(e) => match e.name().as_ref() {
                b"Description" => {
                    in_description = false;
                    // The first Description after a Source belongs to the cube;
                    // dimensions have their own, which are empty in practice.
                    if let Some(cube) = current.as_mut()
                        && cube.description.is_none()
                        && !description.trim().is_empty()
                    {
                        cube.description = Some(description.trim().to_owned());
                    }
                }
                b"Source" => {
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

    if !root_checked {
        return Err(InsError::Malformed {
            operation: OP,
            detail: "no <Structure> root element".to_owned(),
        });
    }

    Ok(Catalogue { cubes })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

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
