//! From what a publisher answers to features: a name, a few details and a shape.
//!
//! Nothing is corrected. A record whose position is not one in Tunisia is left out and counted,
//! with the reason (#741).

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;
use tn_geo::area::{Area, Corner, encloses_a_surface};
use tn_geo::containing;
use tn_geo::divisions::{Level, resolve};
use tn_geo::reading::{Published, Reading, read_pair};
use tn_geo::recorded::Recorded;
use tn_geo::shared::SharedPoints;
use tn_geo::{Coordinate, Degrees, Shape, TUNISIA, day};
use tn_tabular::{Cell, TabularTable};

use super::table::{Detail, Layer, ReadAs};

/// In the table, the third coordinate of a point: for an earthquake, how deep it was.
pub(crate) const ALTITUDE: &str = "@altitude";

/// How many records of one layer are kept.
const MAX_FEATURES: usize = 20_000;

/// How far outside the governorate that a publisher names a record must lie before this is said.
/// The outlines are simplified and a building can stand on a border, so a smaller distance says
/// little.
const FAR_FROM_ITS_GOVERNORATE_M: f64 = 5_000.0;

/// The code of the governorate a publisher names: `SILIANA`, or `Sfax 2` for the second office of
/// a ministry in Sfax.
fn governorate(text: &str) -> Option<&'static str> {
    let name = text.trim_end_matches(|c: char| !c.is_alphabetic());
    match resolve(name, None, Some(Level::Governorate))?
        .divisions
        .as_slice()
    {
        [only] => Some(only.code),
        _ => None,
    }
}

/// A value that is passed on.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    Number(f64),
    Text(String),
}

/// One record.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Feature {
    pub name: Option<String>,
    pub name_ar: Option<String>,
    /// The day or the time of an event.
    pub date: Option<String>,
    /// The details that have a value, under the names of the table.
    pub details: Vec<(&'static str, Value)>,
    pub shape: Shape,
    /// The place of `shape`, worked out once.
    pub place: Coordinate,
    /// Whether this is a point and the publisher gives its very position to several records.
    pub shared: bool,
    /// Metres from `place` to the governorate its publisher names, when that is far.
    pub astray: Option<f64>,
}

/// Why a record is left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeftOut {
    /// It has no position, or none that can be read.
    NoPosition,
    /// Its latitude and longitude are the wrong way round.
    Exchanged,
    /// Its position is in metres of a projection that the file does not name.
    ProjectedMetres,
    /// It is a point outside Tunisia and its waters.
    OutsideTunisia,
    /// It has no name, and the layer is of no use without one.
    NoName,
    /// It is a military or a police site.
    Withheld,
    /// The layer has more records than are kept.
    TooMany,
}

/// The records of one layer.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct LayerData {
    pub features: Vec<Feature>,
    pub left_out: BTreeMap<LeftOut, usize>,
    /// The service said that it holds more than it gave.
    pub cut: bool,
}

/// `tn_cache` asks this of every value, so that one can be written to disk. A layer never is: it
/// is kept in memory and read again from its publisher. Were a cache of layers ever given a
/// folder, it would log that it cannot write and go on from memory.
impl serde::Serialize for LayerData {
    fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom("a layer is kept in memory only"))
    }
}

/// As for [`serde::Serialize`] above.
impl<'de> serde::Deserialize<'de> for LayerData {
    fn deserialize<D: serde::Deserializer<'de>>(_: D) -> Result<Self, D::Error> {
        Err(serde::de::Error::custom("a layer is kept in memory only"))
    }
}

/// Why an answer could not be read as a layer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ReadError {
    #[error("the layer no longer has the column `{0}`")]
    Column(String),
    #[error("the answer is not the GeoJSON it was: {0}")]
    NotGeoJson(String),
    #[error("the service refused the question: {0}")]
    Refused(String),
    #[error("the dated copy cannot be read: {0}")]
    Copy(String),
}

/// One published value.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Raw<'a> {
    Nothing,
    Number(f64),
    Text(&'a str),
}

impl<'a> Raw<'a> {
    fn text(self) -> Option<Cow<'a, str>> {
        match self {
            Self::Nothing => None,
            Self::Number(number) => Some(Cow::Owned(number.to_string())),
            Self::Text(text) => Some(Cow::Borrowed(text.trim())).filter(|t| !t.is_empty()),
        }
    }

    fn published(self) -> Option<Published<'a>> {
        match self {
            Self::Nothing => None,
            Self::Number(number) => Some(Published::Number(number)),
            Self::Text(text) => Some(Published::Text(text)),
        }
    }

    /// The day or the time it states, or `None`.
    fn moment(self, read: ReadAs) -> Option<String> {
        let time = match self {
            Self::Nothing => None,
            // A count of milliseconds: nothing else these services send has a fraction or a sign.
            #[allow(clippy::cast_possible_truncation)]
            Self::Number(number) => day::of_milliseconds(number as i64),
            Self::Text(text) => day::written(text),
        }?;
        Some(match (read, time.get(..10)) {
            (ReadAs::Day, Some(day)) => day.to_owned(),
            _ => time,
        })
    }

    fn value(self, read: ReadAs) -> Option<Value> {
        let text = || self.text().map(|text| Value::Text(text.into_owned()));
        match read {
            ReadAs::Text => text(),
            ReadAs::Number => match self {
                Self::Number(number) => Some(Value::Number(number)),
                _ => self
                    .text()
                    .and_then(|t| tn_mcp_common::number::parse_decimal(&t))
                    .map(Value::Number)
                    .or_else(text),
            },
            // What is not a day is still an answer: `Pending (Force Majeur)`.
            ReadAs::Day | ReadAs::Time => self.moment(read).map(Value::Text).or_else(text),
        }
    }
}

/// The name, the date and the details of a record, which `cell` looks up by column.
struct Words {
    withheld: bool,
    name: Option<String>,
    name_ar: Option<String>,
    date: Option<String>,
    details: Vec<(&'static str, Value)>,
}

fn words<'a>(layer: &'static Layer, cell: impl Fn(&str) -> Raw<'a>) -> Words {
    let name = |column: &Option<String>| {
        let text = cell(column.as_deref()?).text()?;
        let bare = text.to_lowercase();
        (!layer.unnamed.contains(&bare)).then(|| text.into_owned())
    };
    let detail = |detail: &'static Detail| {
        let raw = std::iter::once(&detail.from)
            .chain(&detail.or)
            .map(|column| cell(column))
            .find(|raw| *raw != Raw::Nothing)?;
        Some((detail.name.as_str(), raw.value(detail.read)?))
    };
    Words {
        withheld: layer.withheld.iter().any(|withheld| {
            cell(&withheld.from).text().is_some_and(|text| {
                let text = tn_mcp_common::fold(&text);
                withheld.begins.iter().any(|word| text.starts_with(word))
            })
        }),
        name: name(&layer.name),
        name_ar: name(&layer.name_ar),
        date: layer
            .date
            .as_ref()
            .and_then(|date| cell(&date.from).moment(date.read)),
        details: layer.details.iter().filter_map(detail).collect(),
    }
}

impl LayerData {
    fn leave_out(&mut self, why: LeftOut) {
        *self.left_out.entry(why).or_default() += 1;
    }

    fn add(&mut self, layer: &Layer, words: Words, drawn: Result<Shape, LeftOut>) {
        if words.withheld {
            return self.leave_out(LeftOut::Withheld);
        }
        let placed = drawn.and_then(|shape| {
            let place = shape.place().ok_or(LeftOut::NoPosition)?;
            Ok((shape, place))
        });
        let (shape, place) = match placed {
            Ok(placed) => placed,
            Err(why) => return self.leave_out(why),
        };
        if layer.needs_name && words.name.is_none() && words.name_ar.is_none() {
            return self.leave_out(LeftOut::NoName);
        }
        if self.features.len() >= MAX_FEATURES {
            return self.leave_out(LeftOut::TooMany);
        }
        self.features.push(Feature {
            name: words.name,
            name_ar: words.name_ar,
            date: words.date,
            details: words.details,
            shape,
            place,
            shared: false,
            astray: None,
        });
    }

    /// Mark the records that lie far from the governorate their publisher names for them: the
    /// position or the name is wrong, and nobody but the publisher can say which.
    fn mark_astray(&mut self, layer: &Layer) {
        let (Some(named), Some(areas)) = (&layer.governorate, containing::areas()) else {
            return;
        };
        let mut codes: HashMap<String, Option<&'static str>> = HashMap::new();
        for feature in &mut self.features {
            let Some((_, Value::Text(text))) =
                feature.details.iter().find(|(name, _)| name == named)
            else {
                continue;
            };
            let code = *codes
                .entry(text.clone())
                .or_insert_with(|| governorate(text));
            feature.astray = code
                .and_then(|code| areas.metres_to(code, feature.place))
                .filter(|metres| *metres > FAR_FROM_ITS_GOVERNORATE_M);
        }
    }

    /// Mark the points that stand for several records.
    fn mark_shared(&mut self) {
        let points = self.features.iter().filter(|f| f.shape.is_a_point());
        let shared = SharedPoints::of(points.map(|f| f.place));
        for feature in self.features.iter_mut().filter(|f| f.shape.is_a_point()) {
            feature.shared = shared.has(feature.place);
        }
    }

    /// The records of both, this one's first.
    pub(crate) fn join(mut self, other: Self) -> Self {
        self.features.extend(other.features);
        for (why, count) in other.left_out {
            *self.left_out.entry(why).or_default() += count;
        }
        self.cut |= other.cut;
        self.mark_shared();
        self
    }

    /// How many records were left out, whatever the reason.
    pub(crate) fn without(&self) -> usize {
        self.left_out.values().sum()
    }

    /// About how many bytes it holds, for the cache's budget.
    pub(crate) fn approximate_bytes(&self) -> usize {
        use std::mem::size_of;
        let text = |t: &Option<String>| t.as_ref().map_or(0, String::len);
        self.features
            .iter()
            .map(|f| {
                let shape = match &f.shape {
                    Shape::Point(_) => 0,
                    Shape::Lines(lines) => lines.iter().map(Vec::len).sum(),
                    Shape::Area(area) => area.corners(),
                } * size_of::<Corner>();
                let details: usize = f
                    .details
                    .iter()
                    .map(|(_, value)| {
                        size_of::<(&str, Value)>()
                            + match value {
                                Value::Number(_) => 0,
                                Value::Text(text) => text.len(),
                            }
                    })
                    .sum();
                size_of::<Feature>()
                    + text(&f.name)
                    + text(&f.name_ar)
                    + text(&f.date)
                    + details
                    + shape
            })
            .sum()
    }
}

/// The records of a table of points: its column names, and its rows as they come.
fn from_rows<'a>(
    layer: &'static Layer,
    columns: &[&str],
    rows: impl Iterator<Item = Vec<Raw<'a>>>,
) -> Result<LayerData, ReadError> {
    let Some((latitude, longitude)) = layer.position() else {
        return Err(ReadError::Column("latitude".to_owned()));
    };
    let index: HashMap<&str, usize> = columns.iter().enumerate().map(|(n, c)| (*c, n)).collect();
    if let Some((missing, _)) = layer.columns().find(|(column, or)| {
        !index.contains_key(column) && !or.iter().any(|c| index.contains_key(c.as_str()))
    }) {
        return Err(ReadError::Column(missing.to_owned()));
    }
    let mut data = LayerData::default();
    for row in rows {
        let cell = |column: &str| {
            index
                .get(column)
                .and_then(|n| row.get(*n))
                .copied()
                .unwrap_or(Raw::Nothing)
        };
        // A row with nothing in any of these columns is the end of a sheet, not a record.
        let empty = |column| cell(column).text().is_none();
        if layer
            .columns()
            .all(|(column, or)| empty(column) && or.iter().all(|c| empty(c)))
        {
            continue;
        }
        let drawn = match read_pair(cell(latitude).published(), cell(longitude).published()) {
            Reading::Place(point) => Ok(Shape::Point(point)),
            Reading::NotACoordinate => Err(LeftOut::NoPosition),
            Reading::Exchanged => Err(LeftOut::Exchanged),
            Reading::ProjectedMetres => Err(LeftOut::ProjectedMetres),
            Reading::OutsideTunisia => Err(LeftOut::OutsideTunisia),
        };
        data.add(layer, words(layer, cell), drawn);
    }
    data.mark_shared();
    data.mark_astray(layer);
    Ok(data)
}

/// The records of a file that the portal posts.
///
/// # Errors
///
/// [`ReadError::Column`] when a column of the table of layers is not in the file.
pub(crate) fn from_table(
    layer: &'static Layer,
    table: &TabularTable,
) -> Result<LayerData, ReadError> {
    let columns: Vec<&str> = table.column_names().collect();
    let rows = table.rows.iter().map(|row| {
        row.iter()
            .map(|cell| match cell {
                Cell::Null => Raw::Nothing,
                #[allow(clippy::cast_precision_loss)]
                Cell::Integer(whole) => Raw::Number(*whole as f64),
                Cell::Float(number) => Raw::Number(*number),
                Cell::Boolean(true) => Raw::Text("true"),
                Cell::Boolean(false) => Raw::Text("false"),
                Cell::Text(text) => Raw::Text(text),
            })
            .collect()
    });
    from_rows(layer, &columns, rows)
}

/// A dated copy: what its head states, and its records.
///
/// # Errors
///
/// [`ReadError::Copy`] for a head without one of its facts, and [`ReadError::Column`].
pub(crate) fn from_copy(
    layer: &'static Layer,
    text: &'static str,
) -> Result<(Recorded, LayerData), ReadError> {
    let head = Recorded::read(text).map_err(|key| ReadError::Copy(format!("no `{key}`")))?;
    let mut lines = text.lines().filter(|line| !line.starts_with('#'));
    let columns: Vec<&str> = lines
        .next()
        .ok_or_else(|| ReadError::Copy("no rows".to_owned()))?
        .split('\t')
        .collect();
    let rows = lines.map(|line| {
        line.split('\t')
            .map(|cell| {
                if cell.is_empty() {
                    Raw::Nothing
                } else {
                    Raw::Text(cell)
                }
            })
            .collect()
    });
    Ok((head, from_rows(layer, &columns, rows)?))
}

// --------------------------------------------------------------------- GeoJSON

/// Longitude, latitude and, for some points, a third number.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pair {
    longitude: f64,
    latitude: f64,
    third: Option<f64>,
}

impl<'de> Deserialize<'de> for Pair {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Numbers;
        impl<'de> serde::de::Visitor<'de> for Numbers {
            type Value = Pair;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("two or three numbers")
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut numbers: A,
            ) -> Result<Pair, A::Error> {
                let missing = || serde::de::Error::custom("a position with fewer than two numbers");
                let pair = Pair {
                    longitude: numbers.next_element()?.ok_or_else(missing)?,
                    latitude: numbers.next_element()?.ok_or_else(missing)?,
                    third: numbers.next_element::<Option<f64>>()?.flatten(),
                };
                while numbers.next_element::<serde::de::IgnoredAny>()?.is_some() {}
                Ok(pair)
            }
        }
        deserializer.deserialize_seq(Numbers)
    }
}

impl Pair {
    fn point(self) -> Option<Coordinate> {
        Coordinate::new(Degrees {
            latitude: self.latitude,
            longitude: self.longitude,
        })
        .ok()
    }

    fn corner(self) -> Option<Corner> {
        self.point().map(Corner::nearest)
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", content = "coordinates")]
enum Geometry {
    Point(Pair),
    LineString(Vec<Pair>),
    MultiLineString(Vec<Vec<Pair>>),
    Polygon(Vec<Vec<Pair>>),
    MultiPolygon(Vec<Vec<Vec<Pair>>>),
}

#[derive(Deserialize)]
struct RawFeature {
    #[serde(default)]
    properties: Option<serde_json::Map<String, serde_json::Value>>,
    #[serde(default)]
    geometry: Option<Geometry>,
}

/// The most characters of a service's own error that a caller is shown.
const MOST_OF_A_REFUSAL: usize = 300;

/// ArcGIS answers a wrong question with HTTP 200 and this.
#[derive(Deserialize)]
struct ServiceError {
    #[serde(default)]
    message: String,
    #[serde(default)]
    details: Vec<String>,
}

#[derive(Default, Deserialize)]
struct Extra {
    #[serde(default, rename = "exceededTransferLimit")]
    exceeded: bool,
}

#[derive(Deserialize)]
struct Collection {
    features: Option<Vec<RawFeature>>,
    error: Option<ServiceError>,
    #[serde(default, rename = "exceededTransferLimit")]
    exceeded: bool,
    #[serde(default)]
    properties: Option<Extra>,
    /// What a map service of the other kind says there is.
    #[serde(default, rename = "numberMatched")]
    matched: Option<serde_json::Value>,
}

/// Rings or lines. A corner that is not a position makes the whole drawing unusable, and none is
/// dropped on the quiet.
fn corners(lines: Vec<Vec<Pair>>) -> Option<Vec<Vec<Corner>>> {
    lines
        .into_iter()
        .map(|line| line.into_iter().map(Pair::corner).collect())
        .collect()
}

fn drawn(geometry: Option<Geometry>) -> Result<Shape, LeftOut> {
    let lines = |lines| {
        corners(lines)
            .and_then(Shape::lines)
            .ok_or(LeftOut::NoPosition)
    };
    let area = |rings| {
        corners(rings)
            // A ring that encloses nothing takes nothing from the area.
            .map(|rings| rings.into_iter().filter(|r| encloses_a_surface(r)))
            .and_then(|rings| Area::new(rings).ok())
            .map(Shape::Area)
            .ok_or(LeftOut::NoPosition)
    };
    match geometry {
        None => Err(LeftOut::NoPosition),
        Some(Geometry::Point(pair)) => match pair.point() {
            None => Err(LeftOut::NoPosition),
            Some(point) if TUNISIA.contains(point) => Ok(Shape::Point(point)),
            Some(_) => Err(LeftOut::OutsideTunisia),
        },
        Some(Geometry::LineString(line)) => lines(vec![line]),
        Some(Geometry::MultiLineString(many)) => lines(many),
        Some(Geometry::Polygon(rings)) => area(rings),
        Some(Geometry::MultiPolygon(many)) => area(many.into_iter().flatten().collect()),
    }
}

/// The records of one answer of a map service.
///
/// # Errors
///
/// [`ReadError`]: not GeoJSON, an error that the service wrote as an answer, or a column that is
/// gone.
pub(crate) fn from_geojson(layer: &'static Layer, answer: &[u8]) -> Result<LayerData, ReadError> {
    let read: Collection = serde_json::from_slice(answer).map_err(|wrong| {
        // Where it is wrong and not what it holds: the text is the publisher's.
        ReadError::NotGeoJson(format!("line {}, column {}", wrong.line(), wrong.column()))
    })?;
    if let Some(error) = read.error {
        let said = std::iter::once(error.message)
            .chain(error.details)
            .filter(|text| !text.trim().is_empty())
            .collect::<Vec<_>>()
            .join("; ");
        // The service's own words go to a model: cleaned and cut like any text of a publisher.
        let said: String = said.chars().take(MOST_OF_A_REFUSAL).collect();
        let said = tn_mcp_security::Sanitiser::new(tn_mcp_security::Budget::default()).text(&said);
        return Err(ReadError::Refused(said));
    }
    let Some(features) = read.features else {
        return Err(ReadError::NotGeoJson("it has no `features`".to_owned()));
    };
    // These services write every column of a record, the empty ones included.
    if let Some(columns) = features.first().and_then(|f| f.properties.as_ref())
        && let Some((missing, _)) = layer.columns().find(|(column, or)| {
            !columns.contains_key(*column) && !or.iter().any(|c| columns.contains_key(c))
        })
    {
        return Err(ReadError::Column(missing.to_owned()));
    }
    let more = read
        .matched
        .and_then(|n| n.as_u64())
        .is_some_and(|n| usize::try_from(n).is_ok_and(|n| n > features.len()));
    let mut data = LayerData {
        cut: more || read.exceeded || read.properties.is_some_and(|p| p.exceeded),
        ..LayerData::default()
    };
    for feature in features {
        let third = match &feature.geometry {
            Some(Geometry::Point(pair)) => pair.third,
            _ => None,
        };
        let properties = feature.properties.unwrap_or_default();
        let words = words(layer, |column| {
            if column == ALTITUDE {
                return third.map_or(Raw::Nothing, Raw::Number);
            }
            match properties.get(column) {
                Some(serde_json::Value::Number(number)) => {
                    number.as_f64().map_or(Raw::Nothing, Raw::Number)
                }
                Some(serde_json::Value::String(text)) => Raw::Text(text),
                Some(serde_json::Value::Bool(true)) => Raw::Text("true"),
                Some(serde_json::Value::Bool(false)) => Raw::Text("false"),
                _ => Raw::Nothing,
            }
        });
        data.add(layer, words, drawn(feature.geometry));
    }
    data.mark_shared();
    Ok(data)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::panic)]

    use super::*;
    use crate::features::table::layers;

    fn layer(id: &str) -> &'static Layer {
        layers()
            .iter()
            .find(|layer| layer.id == id)
            .expect("a layer")
    }

    fn csv(layer: &'static Layer, text: &str) -> Result<LayerData, ReadError> {
        let table = tn_tabular::parse(
            text.as_bytes(),
            tn_tabular::TabularFormat::Csv,
            &tn_tabular::IngestLimits::default(),
        )
        .expect("a table");
        from_table(layer, &table)
    }

    const CENTRES: &str =
        "maison_culture_f,maison_culture_a,gov_name_f,adresse_a,Latitude,Longitude\n";

    /// What was seen in the files of the portals, one row each (#741).
    #[test]
    fn a_position_that_is_not_one_is_left_out_and_counted_by_its_reason() {
        let data = csv(
            layer("cultural-centres"),
            &format!(
                "{CENTRES}\
                 Ibn Khaldoun,دار الثقافة,Tunis,rue,36.79803,10.18280\n\
                 exchanged,,Tunis,,10.18280,36.79803\n\
                 metres,,Tunis,,4073000.5,605000.2\n\
                 empty,,Tunis,,,\n\
                 words,,Tunis,,nord,est\n\
                 Paris,,Tunis,,48.85,2.35\n\
                 ,,,,,\n"
            ),
        )
        .expect("a layer");
        assert_eq!(data.features.len(), 1);
        assert_eq!(
            data.left_out,
            BTreeMap::from([
                (LeftOut::NoPosition, 2),
                (LeftOut::Exchanged, 1),
                (LeftOut::ProjectedMetres, 1),
                (LeftOut::OutsideTunisia, 1),
            ])
        );
    }

    #[test]
    fn a_position_given_to_three_records_is_marked_and_one_given_to_two_is_not() {
        let data = csv(
            layer("cultural-centres"),
            &format!(
                "{CENTRES}a,,T,,36.8,10.1\nb,,T,,36.8,10.1\nc,,T,,36.8,10.1\n\
                 d,,T,,35.8,10.6\ne,,T,,35.8,10.6\n"
            ),
        )
        .expect("a layer");
        let shared: Vec<bool> = data.features.iter().map(|f| f.shared).collect();
        assert_eq!(shared, [true, true, true, false, false]);

        // The same for a map service, also when the three come on two pages.
        let event = |n: u32| {
            format!(
                r#"{{"properties":{{"place":"{n}","time":{n},"mag":2,"magType":"ml","status":"reviewed"}},
                    "geometry":{{"type":"Point","coordinates":[11.63,35.63,5]}}}}"#
            )
        };
        let page = |of: &[u32]| {
            let events: Vec<String> = of.iter().map(|n| event(*n)).collect();
            from_geojson(
                layer("earthquakes"),
                format!(r#"{{"features":[{}]}}"#, events.join(",")).as_bytes(),
            )
            .expect("a layer")
        };
        let two = page(&[1, 2]);
        assert!(two.features.iter().all(|f| !f.shared));
        let three = two.join(page(&[3]));
        assert!(three.features.iter().all(|f| f.shared));
    }

    /// The education ministry's file has a school of the Zaghouan region in the middle of Sousse.
    #[test]
    fn a_position_far_from_the_governorate_its_publisher_names_is_marked_and_kept() {
        let schools = layer("schools");
        let read = csv(
            schools,
            "nom_etablissement,nom_etablissement_ar,Latitude initiale,Longitude initiale,\
             code_etablissement,Type,delegation,cre_ar\n\
             In Sousse,,35.8256,10.6084,1,E,D,زغوان\n\
             In Zaghouan,,36.4029,10.1429,2,E,D,زغوان\n\
             Of the second office,,34.74,10.76,3,E,D,صفاقس 2\n\
             Of no governorate,,35.8256,10.6084,4,E,D,Elsewhere\n",
        )
        .expect("the file reads");
        let astray: Vec<bool> = read.features.iter().map(|f| f.astray.is_some()).collect();
        assert_eq!(astray, [true, false, false, false]);
        let metres = read.features.first().and_then(|f| f.astray).expect("far");
        assert!((40_000.0..120_000.0).contains(&metres), "{metres}");
    }

    /// A spelling that is not known would switch the check off for its records without a word.
    #[test]
    fn every_governorate_named_in_a_dated_copy_is_known() {
        for layer in layers().iter().filter(|l| l.governorate.is_some()) {
            let copy = crate::features::store::copy_of(layer).expect("a copy");
            let named = layer.governorate.as_deref().expect("a detail");
            for feature in &copy.data.features {
                let Some((_, Value::Text(text))) =
                    feature.details.iter().find(|(name, _)| *name == named)
                else {
                    panic!("{}: {:?} names no governorate", layer.id, feature.name);
                };
                assert!(governorate(text).is_some(), "{}: {text}", layer.id);
            }
        }
    }

    #[test]
    fn a_column_that_is_gone_is_named() {
        let gone = csv(layer("libraries"), "Latitude,Longitude\n36.8,10.1\n");
        assert_eq!(gone, Err(ReadError::Column("bibliotheque_f".to_owned())));
        let gone = from_geojson(
            layer("sousse-quarters"),
            br#"{"type":"FeatureCollection","features":[{"properties":{"Arrond":"x"},"geometry":null}]}"#,
        );
        assert_eq!(gone, Err(ReadError::Column("Quartier_F".to_owned())));
    }

    /// The services name this column in two ways; either is the column.
    #[test]
    fn another_spelling_of_a_column_is_the_column() {
        let data = from_geojson(
            layer("hydrocarbon-open-blocks"),
            br#"{"features":[{"properties":{"Name":"A","N_":"C1","Size_Km_":"12,5","Lcation":"x"},
                "geometry":{"type":"Polygon","coordinates":[[[9,34],[10,34],[10,35],[9,34]]]}}]}"#,
        )
        .expect("a layer");
        let feature = data.features.first().expect("a feature");
        assert_eq!(
            feature.details,
            [
                ("number", Value::Text("C1".to_owned())),
                ("area_km2", Value::Number(12.5)),
                ("group", Value::Text("x".to_owned())),
            ]
        );
    }

    /// Military and police sites, and a street whose name is only the word "street".
    #[test]
    fn what_the_table_withholds_is_counted_and_never_kept() {
        let data = from_geojson(
            layer("sousse-zoning-2008"),
            "{\"features\":[
              {\"properties\":{\"NOM\":\"Zone militaire\",\"cat\":\"ZM\",\"des\":\"\"},\"geometry\":null},
              {\"properties\":{\"NOM\":\"S\u{e9}curit\u{e9}\",\"cat\":\"E\",\"des\":\"\"},\"geometry\":null},
              {\"properties\":{\"NOM\":\"Culture\",\"cat\":\"E\",\"des\":\" \"},
               \"geometry\":{\"type\":\"Polygon\",\"coordinates\":[[[10.6,35.8],[10.7,35.8],[10.7,35.9],[10.6,35.8]]]}}]}"
                .as_bytes(),
        )
        .expect("a layer");
        assert_eq!(data.features.len(), 1);
        assert_eq!(data.left_out, BTreeMap::from([(LeftOut::Withheld, 2)]));

        let line = r#""geometry":{"type":"LineString","coordinates":[[10.6,35.8],[10.7,35.8]]}"#;
        let streets = format!(
            r#"{{"features":[
              {{"properties":{{"NomFr":"Rue","NomAr":null,"Largeur":0}},{line}}},
              {{"properties":{{"NomFr":"Rue","NomAr":"نهج أحمد بوعاشور","Largeur":0}},{line}}}]}}"#
        );
        let data = from_geojson(layer("sousse-streets"), streets.as_bytes()).expect("a layer");
        assert_eq!(data.left_out, BTreeMap::from([(LeftOut::NoName, 1)]));
        let kept = data.features.first().expect("the named street");
        assert_eq!(kept.name, None);
        assert_eq!(kept.name_ar.as_deref(), Some("نهج أحمد بوعاشور"));
    }

    #[test]
    fn an_answer_that_is_an_error_or_a_page_says_so() {
        let sousse = layer("sousse-quarters");
        let refused = from_geojson(
            sousse,
            br#"{"error":{"code":400,"message":"Invalid URL","details":["Invalid URL"]}}"#,
        );
        assert_eq!(
            refused,
            Err(ReadError::Refused("Invalid URL; Invalid URL".to_owned()))
        );
        for answer in ["<html></html>", "{}", "[1]"] {
            assert!(
                matches!(
                    from_geojson(sousse, answer.as_bytes()),
                    Err(ReadError::NotGeoJson(_))
                ),
                "{answer}"
            );
        }
        // No record is an answer: there may have been no fire.
        let none = from_geojson(layer("burnt-areas"), br#"{"features":[]}"#).expect("a layer");
        assert!(none.features.is_empty());
    }

    /// Cut by characters and not by bytes, so that Arabic is cut as Latin is.
    #[test]
    fn a_long_refusal_is_cut_in_every_script() {
        for letter in ["a", "\u{639}"] {
            let answer = format!(
                r#"{{"error":{{"message":" {}"}}}}"#,
                letter.repeat(MOST_OF_A_REFUSAL * 2)
            );
            let Err(ReadError::Refused(said)) =
                from_geojson(layer("sousse-quarters"), answer.as_bytes())
            else {
                panic!("{letter}: not refused")
            };
            assert!(said.chars().count() <= MOST_OF_A_REFUSAL, "{letter}");
        }
    }

    /// The recorded answers, cut after every byte, and with every byte changed. Nothing that is
    /// cut passes for an answer, and no change stops the program.
    #[test]
    fn an_answer_cut_or_changed_at_any_byte_is_read_or_refused() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/geo");
        for (id, file) in [
            ("sousse-schools", "sousse-schools-1.json"),
            ("earthquakes", "earthquakes-1.json"),
            ("sousse-streets", "sousse-streets-1.json"),
        ] {
            let answer = std::fs::read(folder.join(file)).expect("a recorded answer");
            let whole = answer.trim_ascii_end().len();
            let layer = layer(id);
            for end in 0..whole {
                let cut = answer.get(..end).expect("a start");
                assert!(from_geojson(layer, cut).is_err(), "{file}, {end} bytes");
            }
            for at in 0..whole {
                for now in [b'0', b'-', b'"', b'[', b'}', 0xFF] {
                    let mut changed = answer.clone();
                    *changed.get_mut(at).expect("a byte of the answer") = now;
                    let _ = from_geojson(layer, &changed);
                }
            }
        }
    }

    /// An outline has as many corners as its publisher likes. One over the limit is left out and
    /// counted, and the others stay.
    #[test]
    fn an_outline_over_the_limit_is_left_out_and_counted() {
        let record = |corners: usize| {
            let ring = "[10.6,35.8],[10.7,35.8],".repeat(corners / 2 - 1);
            format!(
                r#"{{"properties":{{"ID":1}},"geometry":{{"type":"Polygon","coordinates":[[{ring}[10.7,35.9],[10.6,35.8]]]}}}}"#
            )
        };
        let layer = layer("burnt-areas");
        let columns = |record: String| {
            let all: serde_json::Map<String, serde_json::Value> = layer
                .columns()
                .map(|(column, _)| (column.to_owned(), serde_json::Value::from("1")))
                .collect();
            record.replace(
                r#"{"ID":1}"#,
                &serde_json::to_string(&all).expect("serialises"),
            )
        };
        let answer = format!(
            r#"{{"features":[{},{}]}}"#,
            columns(record(4)),
            columns(record(tn_geo::area::MAX_CORNERS + 2))
        );
        let data = from_geojson(layer, answer.as_bytes()).expect("a layer");
        assert_eq!(data.features.len(), 1);
        assert_eq!(data.left_out, BTreeMap::from([(LeftOut::NoPosition, 1)]));
    }

    #[test]
    fn a_service_that_gives_less_than_it_holds_is_marked() {
        let layer = layer("burnt-areas");
        for (said, cut) in [
            (r#""exceededTransferLimit":true"#, true),
            (r#""properties":{"exceededTransferLimit":true}"#, true),
            (r#""numberMatched":1"#, true),
            (r#""numberMatched":"unknown""#, false),
            (r#""numberMatched":0"#, false),
        ] {
            let data = from_geojson(layer, format!(r#"{{"features":[],{said}}}"#).as_bytes())
                .expect("a layer");
            assert_eq!(data.cut, cut, "{said}");
        }
    }

    /// The copies are made by this reader from the publishers' files (`examples/record_layers.rs`).
    #[test]
    fn every_dated_copy_reads_and_holds_most_of_its_layer() {
        for layer in layers().iter().filter(|layer| layer.copy.is_some()) {
            let copy = crate::features::store::copy_of(layer).expect("a copy");
            assert_eq!(copy.head.sha256.len(), 64, "{}", layer.id);
            assert_eq!(copy.head.address, layer.address(), "{}", layer.id);
            let all = copy.data.features.len() + copy.data.without();
            assert_eq!(all, layer.records as usize, "{}", layer.id);
            assert!(copy.data.features.len() * 100 >= all * 99, "{}", layer.id);
        }
    }
}
