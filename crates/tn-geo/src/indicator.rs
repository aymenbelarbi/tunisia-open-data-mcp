//! What can be asked: a closed list of indicators, each with one meaning (#769).
//!
//! The list is `data/indicators.toml`, read once. An indicator says what kind of fact it is,
//! in which unit its values are given, when two values are about the same time and how far apart
//! two of them can be and still agree. Which source answers it is the work of [`crate::route`].

use std::sync::LazyLock;

use serde::Deserialize;

/// The one subject an indicator belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Units, quarters, streets, plans and the legal reference system.
    Administration,
    /// People, and the places that serve them.
    PeopleAndServices,
    /// The rights to look for oil and gas and to produce them.
    OilAndGas,
    /// Heights of the ground.
    Relief,
    /// Water on and under the ground.
    Water,
    /// Rain, evaporation and the air.
    WeatherAndAir,
    /// What covers the ground and what grows on it.
    LandAndPlants,
    /// Soils, rocks and the magnetic field.
    SoilAndRock,
    /// Earthquakes, faults, fires and tsunamis.
    Hazards,
    /// The sea, its zones and the shore.
    SeaAndCoast,
    /// Pictures taken from satellites.
    PicturesFromSpace,
}

impl Theme {
    /// Every theme, in the order of the table.
    pub const ALL: [Self; 11] = [
        Self::Administration,
        Self::PeopleAndServices,
        Self::OilAndGas,
        Self::Relief,
        Self::Water,
        Self::WeatherAndAir,
        Self::LandAndPlants,
        Self::SoilAndRock,
        Self::Hazards,
        Self::SeaAndCoast,
        Self::PicturesFromSpace,
    ];

    /// As it is written in the table and in a call.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Administration => "administration",
            Self::PeopleAndServices => "people_and_services",
            Self::OilAndGas => "oil_and_gas",
            Self::Relief => "relief",
            Self::Water => "water",
            Self::WeatherAndAir => "weather_and_air",
            Self::LandAndPlants => "land_and_plants",
            Self::SoilAndRock => "soil_and_rock",
            Self::Hazards => "hazards",
            Self::SeaAndCoast => "sea_and_coast",
            Self::PicturesFromSpace => "pictures_from_space",
        }
    }
}

/// What kind of fact an indicator is. It decides which source comes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// What a body has decided or registered. A Tunisian body's own record comes first.
    Identity,
    /// What an instrument, a satellite or a model finds. The kind of evidence comes first.
    Physical,
}

/// When two values of an indicator are about the same time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SamePeriod {
    /// It does not change from year to year.
    Any,
    /// Both are of the same year.
    Year,
    /// Both are of the same month.
    Month,
}

/// How far apart two values can be and still agree.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tolerance {
    /// In the unit of the indicator.
    pub value: f64,
    /// Where the number comes from.
    pub because: String,
}

/// One indicator.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Indicator {
    /// Its id.
    pub id: String,
    /// Its subject.
    pub theme: Theme,
    /// The question it stands for, in a few words.
    pub asks: String,
    /// What kind of fact it is.
    pub kind: Kind,
    /// The unit of its values. `None` for a class and for a list of places.
    pub unit: Option<String>,
    /// How far apart two values can be and still agree.
    pub tolerance: Option<Tolerance>,
    /// When two values are about the same time.
    pub same_period: SamePeriod,
    /// Whether a Tunisian body answers for it by law or by its task.
    pub national_expected: bool,
    /// The indicators worth showing next to it, as context and never as a check.
    pub beside: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    indicator: Vec<Indicator>,
}

const TABLE: &str = include_str!("../data/indicators.toml");

fn read(text: &str) -> Result<Vec<Indicator>, toml::de::Error> {
    toml::from_str::<Table>(text).map(|table| table.indicator)
}

/// Every indicator, in the order of the table. Empty only in a build whose tests fail.
#[must_use]
pub fn indicators() -> &'static [Indicator] {
    static INDICATORS: LazyLock<Vec<Indicator>> = LazyLock::new(|| read(TABLE).unwrap_or_default());
    &INDICATORS
}

/// The indicator with this id.
#[must_use]
pub fn indicator(id: &str) -> Option<&'static Indicator> {
    indicators().iter().find(|indicator| indicator.id == id)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn the_table_reads_and_every_indicator_is_said_once() {
        let table = read(TABLE).expect("the table of indicators");
        let ids: BTreeSet<&str> = table.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids.len(), table.len());
        for indicator in &table {
            let id = &indicator.id;
            assert!(!indicator.asks.ends_with('.'), "{id}");
            for beside in &indicator.beside {
                assert!(ids.contains(beside.as_str()), "{id}: {beside}");
                assert_ne!(beside, id);
            }
            if let Some(tolerance) = &indicator.tolerance {
                assert!(tolerance.value > 0.0, "{id}");
                assert!(indicator.unit.is_some(), "{id}: a tolerance needs a unit");
                assert!(tolerance.because.len() > 20, "{id}: where is it from?");
            }
        }
        for theme in Theme::ALL {
            assert!(table.iter().any(|i| i.theme == theme), "{theme:?} is empty");
            let read: Theme = serde::Deserialize::deserialize(serde::de::value::StrDeserializer::<
                serde::de::value::Error,
            >::new(theme.word()))
            .expect("a theme of the table");
            assert_eq!(read, theme);
        }
    }

    #[test]
    fn a_field_that_is_missing_or_unknown_is_refused() {
        let entry = "[[indicator]]\nid = \"a\"\ntheme = \"water\"\nasks = \"b\"\n\
                     kind = \"physical\"\nsame_period = \"any\"\nnational_expected = false\n\
                     beside = []\n";
        assert!(read(entry).is_ok());
        assert!(read(&entry.replace("kind = \"physical\"\n", "")).is_err());
        assert!(read(&format!("{entry}colour = \"blue\"\n")).is_err());
    }
}
