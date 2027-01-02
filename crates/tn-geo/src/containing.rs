//! Which delegation and governorate a point is in, according to the recorded boundaries.
//!
//! The boundaries are simplified lines, so close to one of them the answer "this side" is worth
//! little. Within [`NEAR_A_BORDER_M`] of a border the areas on both sides are returned, each
//! with what it is to the point, and no single one is put forward.

use std::sync::OnceLock;

use crate::area::{Area, Position};
use crate::coordinate::{Coordinate, Degrees};
use crate::divisions::{Division, Level, division, inside};
use crate::pack::{self, PackError};
use crate::recorded::{Recorded, rows};

/// The recorded boundaries of the delegations.
const DELEGATIONS: &str = include_str!("../data/delegations.tsv");
/// Where another body draws a delegation otherwise.
const DIFFERENCES: &str = include_str!("../data/boundary-differences.tsv");

/// How close to a border, in metres, an answer names the areas on both sides.
pub const NEAR_A_BORDER_M: f64 = 1_000.0;

/// What an area is to a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Relation {
    /// The point is inside it.
    Inside,
    /// The point is exactly on its border.
    OnBorder,
    /// The point is outside it, within [`NEAR_A_BORDER_M`] of its border.
    Beside,
}

impl Relation {
    /// The relation as tools write it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Inside => "inside",
            Self::OnBorder => "on_border",
            Self::Beside => "beside",
        }
    }
}

/// A delegation and what it is to the point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Match {
    /// The delegation.
    pub division: &'static Division,
    /// Whether the point is inside, on the border, or beside it.
    pub relation: Relation,
    /// Metres from the point to the nearest place on the delegation's border.
    pub to_border_m: f64,
}

/// What the recorded boundaries say about a point.
#[derive(Debug, Clone, PartialEq)]
pub struct Containing {
    /// The delegations the point is in, on the border of, or beside: in that order, then by
    /// code. Empty for a point at sea or abroad.
    pub delegations: Vec<Match>,
    /// The governorates of those delegations, each with the closest relation among them.
    pub governorates: Vec<(&'static Division, Relation)>,
    /// For a point in no delegation and beside none: the nearest one. It does not contain the
    /// point.
    pub nearest: Option<Match>,
    /// Delegations of those governorates that the boundaries do not draw, because they were
    /// created after the edition the boundaries show. Their area is inside one of the others.
    pub not_drawn: Vec<&'static Division>,
    /// Tunisian public bodies that put the point in another delegation than the boundaries do.
    pub differences: Vec<&'static Difference>,
}

/// Ground that a Tunisian public body gives to another delegation than the recorded boundaries
/// do.
#[derive(Debug, Clone, PartialEq)]
pub struct Difference {
    /// The delegation that has it in the recorded boundaries.
    pub drawn: &'static Division,
    /// The delegation the public body gives it to.
    pub other: &'static Division,
    /// The public body, as an answer names it.
    pub body: &'static str,
    /// The box around that ground: its south-west and north-east corners.
    within: (Coordinate, Coordinate),
}

impl Difference {
    fn read(line: &'static str) -> Option<Self> {
        let mut cells = line.split('\t');
        let (drawn, other) = (division(cells.next()?)?, division(cells.next()?)?);
        let mut corner = || {
            let mut degrees = || cells.next()?.parse().ok();
            Coordinate::new(Degrees {
                latitude: degrees()?,
                longitude: degrees()?,
            })
            .ok()
        };
        let within = (corner()?, corner()?);
        Some(Self {
            drawn,
            other,
            body: cells.next().filter(|body| !body.is_empty())?,
            within,
        })
    }

    fn concerns(&self, drawn: &Division, point: Coordinate) -> bool {
        let (south_west, north_east) = self.within;
        self.drawn.code == drawn.code
            && (south_west.latitude()..=north_east.latitude()).contains(&point.latitude())
            && (south_west.longitude()..=north_east.longitude()).contains(&point.longitude())
    }
}

/// The recorded differences.
#[must_use]
pub fn differences() -> &'static [Difference] {
    static ROWS: OnceLock<Vec<Difference>> = OnceLock::new();
    ROWS.get_or_init(|| {
        rows(DIFFERENCES)
            .filter_map(|(_, line)| Difference::read(line))
            .collect()
    })
}

/// The areas of one recorded file, each with its division.
#[derive(Debug)]
pub struct Areas {
    units: Vec<(&'static Division, Area)>,
    not_drawn: Vec<&'static Division>,
}

/// Why a file of areas cannot be joined to the table of divisions.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AreasError {
    /// The file itself is wrong.
    #[error(transparent)]
    Pack(#[from] PackError),
    /// An area is drawn for a code that is not a delegation's.
    #[error("{0} is not the code of a delegation")]
    NotADelegation(String),
}

impl Areas {
    /// Read a file of delegations.
    ///
    /// # Errors
    ///
    /// [`AreasError`].
    pub fn read(text: &str) -> Result<Self, AreasError> {
        let units = pack::read(text)?
            .into_iter()
            .map(|unit| {
                division(unit.code)
                    .filter(|d| d.level == Level::Delegation)
                    .map(|d| (d, unit.area))
                    .ok_or_else(|| AreasError::NotADelegation(unit.code.to_owned()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let not_drawn = inside(None, Level::Delegation)
            .filter(|d| !units.iter().any(|(drawn, _)| drawn.code == d.code))
            .collect();
        Ok(Self { units, not_drawn })
    }

    /// The areas with their divisions, in the order of their codes.
    pub fn units(&self) -> impl Iterator<Item = (&'static Division, &Area)> {
        self.units.iter().map(|(division, area)| (*division, area))
    }

    /// The areas that make up the governorate or the delegation with this code. Empty for a
    /// sector, which is not drawn.
    #[must_use]
    pub fn of(&self, code: &str) -> Vec<&Area> {
        self.units()
            .filter(|(division, _)| division.code == code || division.is_within(code))
            .map(|(_, area)| area)
            .collect()
    }

    /// Metres from `point` to the governorate or delegation with this code: 0 inside it and on
    /// its border. `None` for a unit that is not drawn.
    #[must_use]
    pub fn metres_to(&self, code: &str, point: Coordinate) -> Option<f64> {
        let areas = self.of(code);
        if areas
            .iter()
            .any(|area| area.position_of(point) != Position::Outside)
        {
            return Some(0.0);
        }
        areas
            .iter()
            .map(|area| area.metres_to_border(point))
            .min_by(f64::total_cmp)
    }

    /// What the boundaries say about `point`.
    #[must_use]
    pub fn containing(&self, point: Coordinate) -> Containing {
        let mut delegations: Vec<Match> = self
            .units()
            .filter(|(_, area)| area.may_be_within(point, NEAR_A_BORDER_M))
            .filter_map(|(division, area)| {
                let to_border_m = area.metres_to_border(point);
                let relation = match area.position_of(point) {
                    Position::Inside => Relation::Inside,
                    Position::Border => Relation::OnBorder,
                    Position::Outside if to_border_m <= NEAR_A_BORDER_M => Relation::Beside,
                    Position::Outside => return None,
                };
                Some(Match {
                    division,
                    relation,
                    to_border_m,
                })
            })
            .collect();
        delegations.sort_by_key(|m| (m.relation, m.division.code));

        let mut governorates: Vec<(&'static Division, Relation)> = Vec::new();
        for found in &delegations {
            if let Some(governorate) = division(found.division.governorate())
                && !governorates.iter().any(|(g, _)| g.code == governorate.code)
            {
                governorates.push((governorate, found.relation));
            }
        }
        let nearest = if delegations.is_empty() {
            self.units()
                .map(|(division, area)| Match {
                    division,
                    relation: Relation::Beside,
                    to_border_m: area.metres_to_border(point),
                })
                .min_by(|a, b| a.to_border_m.total_cmp(&b.to_border_m))
        } else {
            None
        };
        let not_drawn = self
            .not_drawn
            .iter()
            .copied()
            .filter(|d| governorates.iter().any(|(g, _)| d.is_within(g.code)))
            .collect();
        let differences = differences()
            .iter()
            .filter(|difference| {
                delegations
                    .iter()
                    .filter(|m| m.relation == Relation::Inside)
                    .any(|m| difference.concerns(m.division, point))
            })
            .collect();
        Containing {
            delegations,
            governorates,
            nearest,
            not_drawn,
            differences,
        }
    }
}

/// The recorded boundaries of the delegations, read on first use. Always there in a build that
/// passed its tests.
#[must_use]
pub fn areas() -> Option<&'static Areas> {
    static AREAS: OnceLock<Option<Areas>> = OnceLock::new();
    AREAS.get_or_init(|| Areas::read(DELEGATIONS).ok()).as_ref()
}

/// What the file of boundaries states about itself. Always there in a build that passed its
/// tests.
#[must_use]
pub fn source() -> Option<&'static Recorded> {
    static HEAD: OnceLock<Option<Recorded>> = OnceLock::new();
    HEAD.get_or_init(|| Recorded::read(DELEGATIONS).ok())
        .as_ref()
}
