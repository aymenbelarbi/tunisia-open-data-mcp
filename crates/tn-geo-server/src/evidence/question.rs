//! What a caller asks of the two tools that bring sources together, checked.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use tn_geo::area::Area;
use tn_geo::divisions::Division;
use tn_geo::extent::Extent;
use tn_geo::indicator::{Indicator, Theme, indicator, indicators};
use tn_geo::nearby::MAX_RADIUS_KM;
use tn_geo::period::{Period, Span};
use tn_geo::route::{Access, Time};
use tn_geo::{Coordinate, containing, route};
use tn_mcp_common::{ToolFailure, Window};

use crate::areas::parent;
use crate::grids::period::month_of;
use crate::offers::offers;
use crate::point::in_tunisia;

/// The radius around a point in which places are looked for, when a caller gives none.
pub(crate) const DEFAULT_RADIUS_KM: f64 = 25.0;

/// How many reads a call may make.
const READS: Window = Window::new(route::MAX_READS, route::MAX_READS);

/// The id of an indicator. Its schema lists the table, so the table is the only list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct IndicatorId(pub(crate) String);

impl JsonSchema for IndicatorId {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "IndicatorId".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let ids: Vec<&str> = indicators().iter().map(|one| one.id.as_str()).collect();
        json_schema!({ "type": "string", "enum": ids })
    }
}

/// The name of a theme. Its schema lists them all.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ThemeId(pub(crate) String);

impl JsonSchema for ThemeId {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "ThemeId".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let words: Vec<&str> = Theme::ALL.iter().map(|theme| theme.word()).collect();
        json_schema!({ "type": "string", "enum": words })
    }
}

/// What the answer is for. It decides which sources can serve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    /// Which places there are and where.
    Locate,
    /// A value or a fact.
    #[default]
    Measure,
    /// A value set against another source's.
    Compare,
    /// A change over time: three dates or more by one method.
    Trend,
    /// A value, with what helps to understand it.
    Context,
}

impl From<Purpose> for route::Purpose {
    fn from(purpose: Purpose) -> Self {
        match purpose {
            Purpose::Locate => Self::Locate,
            Purpose::Measure => Self::Measure,
            Purpose::Compare => Self::Compare,
            Purpose::Trend => Self::Trend,
            Purpose::Context => Self::Context,
        }
    }
}

/// When a second source, made from something else, is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Corroborate {
    /// Not.
    Never,
    /// When the purpose or the first source calls for it.
    #[default]
    WhenUseful,
    /// Whenever there is one.
    Always,
}

impl From<Corroborate> for route::Corroborate {
    fn from(corroborate: Corroborate) -> Self {
        match corroborate {
            Corroborate::Never => Self::Never,
            Corroborate::WhenUseful => Self::WhenUseful,
            Corroborate::Always => Self::Always,
        }
    }
}

/// Arguments of `get_geographic_evidence`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EvidenceArgs {
    /// What is asked.
    pub indicator: IndicatorId,
    /// Where: a governorate or a delegation, by name or code. Instead of a point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub within: Option<String>,
    /// Where: the latitude of a point, in decimal degrees. Needs `longitude`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    /// The longitude of that point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
    /// How far around the point places are looked for, in kilometres. Defaults to 25.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within_km: Option<f64>,
    /// The first month or year, `2025-03` or `2025`. Alone it is that month or year, and for
    /// earthquakes and burnt areas everything since. Omit for the newest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub from: Option<String>,
    /// The last one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub to: Option<String>,
    /// What the answer is for. Defaults to `measure`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<Purpose>,
    /// Whether a second source is read. Defaults to `when_useful`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corroborate: Option<Corroborate>,
    /// The widest cell that will do, in metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub largest_cell_metres: Option<u32>,
    /// The most layers and cells to read, 1–24. Defaults to 24.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = READS.schema())]
    pub max_reads: Option<u32>,
}

impl EvidenceArgs {
    /// The question for the newest value of `indicator` in the whole country.
    pub(crate) const fn about(indicator: IndicatorId) -> Self {
        Self {
            indicator,
            within: None,
            latitude: None,
            longitude: None,
            within_km: None,
            from: None,
            to: None,
            purpose: None,
            corroborate: None,
            largest_cell_metres: None,
            max_reads: None,
        }
    }
}

/// Arguments of `find_geographic_sources`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SourcesArgs {
    /// What is asked. Or give a `theme`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indicator: Option<IndicatorId>,
    /// A subject: the first source of each of its indicators is given. Instead of `indicator`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<ThemeId>,
    /// Where: a governorate or a delegation, by name or code. Omit every place for the country.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub within: Option<String>,
    /// Where: the latitude of a point, in decimal degrees. Needs `longitude`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    /// The longitude of that point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
    /// How far around the point places are looked for, in kilometres. Defaults to 25.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within_km: Option<f64>,
    /// The first month or year, `2025-03` or `2025`. Alone it is that month or year, and for
    /// earthquakes and burnt areas everything since. Omit for the newest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub from: Option<String>,
    /// The last one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub to: Option<String>,
    /// What the answer is for. Defaults to `measure`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<Purpose>,
    /// Whether a second source is planned. Defaults to `when_useful`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corroborate: Option<Corroborate>,
    /// The widest cell that will do, in metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub largest_cell_metres: Option<u32>,
    /// The most layers and cells to read, 1–24. Defaults to 24.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = READS.schema())]
    pub max_reads: Option<u32>,
}

impl From<&EvidenceArgs> for SourcesArgs {
    fn from(args: &EvidenceArgs) -> Self {
        Self {
            indicator: Some(args.indicator.clone()),
            theme: None,
            within: args.within.clone(),
            latitude: args.latitude,
            longitude: args.longitude,
            within_km: args.within_km,
            from: args.from.clone(),
            to: args.to.clone(),
            purpose: args.purpose,
            corroborate: args.corroborate,
            largest_cell_metres: args.largest_cell_metres,
            max_reads: args.max_reads,
        }
    }
}

impl SourcesArgs {
    /// The same question for the other tool.
    pub(crate) fn evidence(&self, indicator: &Indicator) -> EvidenceArgs {
        EvidenceArgs {
            indicator: IndicatorId(indicator.id.clone()),
            within: self.within.clone(),
            latitude: self.latitude,
            longitude: self.longitude,
            within_km: self.within_km,
            from: self.from.clone(),
            to: self.to.clone(),
            purpose: self.purpose,
            corroborate: self.corroborate,
            largest_cell_metres: self.largest_cell_metres,
            max_reads: self.max_reads,
        }
    }

    /// The indicators asked about, and whether a theme gave them.
    pub(crate) fn indicators(&self) -> Result<(Vec<&'static Indicator>, bool), ToolFailure> {
        match (&self.indicator, &self.theme) {
            (Some(id), None) => Ok((vec![known(id)?], false)),
            (None, Some(theme)) => {
                let Some(theme) = Theme::ALL.iter().find(|known| known.word() == theme.0) else {
                    let words: Vec<&str> = Theme::ALL.iter().map(|known| known.word()).collect();
                    return Err(ToolFailure::invalid_arguments(
                        "`theme` is not one of this server's",
                    )
                    .suggesting(format!("The themes are {}.", words.join(", "))));
                };
                let of_it = indicators().iter().filter(|one| one.theme == *theme);
                Ok((of_it.collect(), true))
            }
            _ => Err(ToolFailure::invalid_arguments(
                "give an `indicator` or a `theme`, and not both",
            )
            .suggesting(
                "A `theme` lists the indicators of a subject with the first source of each.",
            )),
        }
    }
}

fn known(id: &IndicatorId) -> Result<&'static Indicator, ToolFailure> {
    indicator(&id.0).ok_or_else(|| {
        ToolFailure::invalid_arguments("`indicator` is not one of this server's").suggesting(
            "Call `find_geographic_sources` with a `theme` for the indicators of a subject.",
        )
    })
}

/// A unit that was asked about, and a place inside it.
#[derive(Debug, Clone)]
pub(crate) struct Unit {
    pub division: &'static Division,
    /// The box around it.
    pub extent: Extent,
    pub square_km: f64,
    /// A place inside its largest part, for what is read at a point.
    pub place: Coordinate,
}

/// Where a question is about.
#[derive(Debug, Clone)]
pub(crate) enum Where {
    Country,
    Unit(Unit),
    /// A point, and how far around it places are looked for.
    Point(Coordinate, f64),
}

impl Where {
    /// As the planner has it.
    fn place(&self) -> Option<route::Place> {
        match self {
            Self::Country => {
                let areas = containing::areas()?;
                let square_km = areas.units().map(|(_, area)| area.square_km()).sum();
                Some(route::Place::country(square_km))
            }
            Self::Unit(unit) => Some(route::Place::unit(unit.extent, unit.square_km)),
            Self::Point(point, _) => route::Place::point(*point),
        }
    }

    /// The point at which a cell is read.
    pub(crate) const fn point(&self) -> Option<Coordinate> {
        match self {
            Self::Country => None,
            Self::Unit(unit) => Some(unit.place),
            Self::Point(point, _) => Some(*point),
        }
    }
}

/// A question, checked.
#[derive(Debug, Clone)]
pub(crate) struct Asked {
    pub indicator: &'static Indicator,
    pub place: Where,
    /// The time as it was given.
    time: Option<Given>,
    /// What that means for this indicator.
    pub when: Option<Span>,
    pub purpose: Purpose,
    pub corroborate: Corroborate,
    /// The question for the planner.
    pub request: route::Request<'static>,
    /// What was changed in it.
    pub notes: Vec<String>,
}

impl Asked {
    /// Check `args`, asked at `now`, in seconds since 1970.
    ///
    /// # Errors
    ///
    /// An `invalid_arguments` failure that names the argument and what would do.
    pub(crate) fn read(args: &EvidenceArgs, now: u64) -> Result<Self, ToolFailure> {
        let indicator = known(&args.indicator)?;
        let mut notes = Vec::new();
        let place = place_of(args, &mut notes)?;
        let today = month_of(now)
            .ok_or_else(|| ToolFailure::internal("the clock of this computer gives no date"))?;
        let time = time_of(args)?;
        let when = time.and_then(|time| time.of(indicator, today));
        let purpose = args.purpose.unwrap_or_default();
        let corroborate = args.corroborate.unwrap_or_default();
        let request = route::Request {
            indicator,
            place: place
                .place()
                .ok_or_else(|| ToolFailure::internal("the recorded outlines could not be read"))?,
            when,
            today,
            purpose: purpose.into(),
            largest_cell_metres: args.largest_cell_metres.filter(|metres| *metres > 0),
            corroborate: corroborate.into(),
            max_reads: READS.resolve(args.max_reads),
        };
        Ok(Self {
            indicator,
            place,
            time,
            when,
            purpose,
            corroborate,
            request,
            notes,
        })
    }

    /// The same question about another indicator.
    pub(crate) fn about(&self, indicator: &'static Indicator) -> Self {
        let when = self
            .time
            .and_then(|time| time.of(indicator, self.request.today));
        Self {
            indicator,
            when,
            request: route::Request {
                indicator,
                when,
                ..self.request
            },
            ..self.clone()
        }
    }
}

fn given(text: &Option<String>) -> Option<&str> {
    text.as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

fn place_of(args: &EvidenceArgs, notes: &mut Vec<String>) -> Result<Where, ToolFailure> {
    let point = match (args.latitude, args.longitude) {
        (Some(latitude), Some(longitude)) => Some(in_tunisia(latitude, longitude)?),
        (None, None) => None,
        _ => {
            return Err(ToolFailure::invalid_arguments(
                "a point needs both `latitude` and `longitude`",
            ));
        }
    };
    match (point, given(&args.within)) {
        (Some(_), Some(_)) => Err(ToolFailure::invalid_arguments(
            "give a unit in `within` or a point, and not both",
        )
        .suggesting("Which unit holds a point is said by `find_containing_areas`.")),
        (None, _) if args.within_km.is_some() => Err(ToolFailure::invalid_arguments(
            "`within_km` needs a point: `latitude` and `longitude`",
        )),
        (Some(point), None) => {
            let asked = args.within_km.unwrap_or(DEFAULT_RADIUS_KM);
            if !(asked.is_finite() && asked > 0.0) {
                return Err(ToolFailure::invalid_arguments(format!(
                    "`within_km` must be a number above 0; got {asked}"
                )));
            }
            if asked > MAX_RADIUS_KM {
                notes.push(format!(
                    "`within_km` was brought down to {MAX_RADIUS_KM}, which covers the country."
                ));
            }
            Ok(Where::Point(point, asked.min(MAX_RADIUS_KM)))
        }
        (None, Some(name)) => unit(parent(name)?).map(Where::Unit),
        (None, None) => Ok(Where::Country),
    }
}

/// A governorate or a delegation with its outlines.
fn unit(division: &'static Division) -> Result<Unit, ToolFailure> {
    let areas = containing::areas().map_or_else(Vec::new, |areas| areas.of(division.code));
    let largest: Option<(&Area, f64)> = areas
        .iter()
        .map(|area| (*area, area.square_km()))
        .max_by(|(_, one), (_, other)| one.total_cmp(other));
    let around = areas
        .iter()
        .filter_map(|area| area.extent())
        .reduce(Extent::with);
    match (around, largest.and_then(|(area, _)| area.place())) {
        (Some(extent), Some(place)) => Ok(Unit {
            division,
            extent,
            square_km: areas.iter().map(|area| area.square_km()).sum(),
            place,
        }),
        _ => Err(ToolFailure::invalid_arguments(format!(
            "this server has no outline of {} ({})",
            division.french_name(),
            division.code
        ))
        .suggesting("Ask about a point with `latitude` and `longitude`.")),
    }
}

/// A time as a caller gives it.
#[derive(Debug, Clone, Copy)]
struct Given {
    from: Period,
    to: Option<Period>,
}

impl Given {
    /// `from` alone is one month or year of a series, and of a list of events the time since.
    fn of(self, indicator: &Indicator, today: Period) -> Option<Span> {
        let to = self.to.unwrap_or(if is_a_list_of_events(indicator) {
            today
        } else {
            self.from
        });
        Span::new(self.from, to).or_else(|| Span::new(self.from, self.from))
    }
}

fn is_a_list_of_events(indicator: &Indicator) -> bool {
    offers()
        .iter()
        .filter(|offer| offer.indicator == indicator.id && offer.access != Access::Link)
        .any(|offer| matches!(offer.time, Time::Events(_)))
}

fn time_of(args: &EvidenceArgs) -> Result<Option<Given>, ToolFailure> {
    let read = |name: &str, text: Option<&str>| {
        text.map(|text| {
            Period::read(text).ok_or_else(|| {
                ToolFailure::invalid_arguments(format!("`{name}` must be a year or a month"))
                    .suggesting("Write it as `2025` or `2025-03`.")
            })
        })
        .transpose()
    };
    let (from, to) = (
        read("from", given(&args.from))?,
        read("to", given(&args.to))?,
    );
    match (from, to) {
        (None, None) => Ok(None),
        (None, Some(_)) => Err(ToolFailure::invalid_arguments("`to` needs `from`")
            .suggesting("Give both, or `from` alone for one month or year.")),
        (Some(from), Some(to)) if Span::new(from, to).is_none() => {
            Err(ToolFailure::invalid_arguments("`from` is after `to`")
                .suggesting("Exchange the two."))
        }
        (Some(from), to) => Ok(Some(Given { from, to })),
    }
}
