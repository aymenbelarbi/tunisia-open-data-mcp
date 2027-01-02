//! The recorded boundaries: that the file is whole, and what they say about known places.
#![allow(clippy::expect_used)]

use tn_geo::containing::{
    Areas, Containing, NEAR_A_BORDER_M, Relation, areas, differences, source,
};
use tn_geo::divisions::{Level, inside};
use tn_geo::{Coordinate, Degrees, Position};

fn at(latitude: f64, longitude: f64) -> Coordinate {
    Coordinate::new(Degrees {
        latitude,
        longitude,
    })
    .expect("a place")
}

fn codes(found: &Containing, relation: Relation) -> Vec<&'static str> {
    found
        .delegations
        .iter()
        .filter(|m| m.relation == relation)
        .map(|m| m.division.code)
        .collect()
}

#[test]
fn every_delegation_of_the_census_is_drawn_once() {
    let areas = areas().expect("the file reads");
    let drawn: Vec<&str> = areas.units().map(|(d, _)| d.code).collect();
    let census: Vec<&str> = inside(None, Level::Delegation).map(|d| d.code).collect();
    assert_eq!(drawn, census);
    let corners: usize = areas.units().map(|(_, area)| area.corners()).sum();
    let largest = areas.units().map(|(_, area)| area.corners()).max();
    let rings: usize = areas.units().map(|(_, area)| area.rings().len()).sum();
    assert_eq!((rings, corners, largest), (318, 38_728, Some(396)));
    let head = source().expect("the head is complete");
    assert_eq!(head.publisher, "World Bank");
    assert!(head.terms.starts_with("Creative Commons Attribution 4.0"));
}

/// Places whose delegation is common knowledge, one at a time read on a map.
#[test]
fn known_places_are_in_their_delegation() {
    let areas = areas().expect("the file reads");
    for (place, latitude, longitude, delegation, governorate) in [
        (
            "the Roman theatre of El Jem",
            35.2964,
            10.7068,
            "El djem",
            "Mahdia",
        ),
        (
            "the centre of Tozeur, an oasis",
            33.9197,
            8.1335,
            "Tozeur",
            "Tozeur",
        ),
        (
            "Houmt Souk on Djerba, an island",
            33.8750,
            10.8570,
            "Djerba houmet souk",
            "Mednine",
        ),
        (
            "Remada in the far south",
            32.3166,
            10.3955,
            "Remada",
            "Tataouine",
        ),
        (
            "Tabarka on the north coast",
            36.9500,
            8.7600,
            "Tabarka",
            "Jendouba",
        ),
    ] {
        let found = areas.containing(at(latitude, longitude));
        let inside: Vec<&str> = found
            .delegations
            .iter()
            .filter(|m| m.relation == Relation::Inside)
            .map(|m| m.division.french)
            .collect();
        assert_eq!(inside, [delegation], "{place}");
        assert_eq!(
            found.governorates.first().map(|(g, _)| g.french),
            Some(governorate),
            "{place}"
        );
        assert!(found.nearest.is_none() && found.not_drawn.is_empty());
    }
}

/// A corner the layer gives two delegations is on the border of both, and no single one is put
/// forward.
#[test]
fn a_shared_corner_returns_both_sides() {
    let areas = areas().expect("the file reads");
    let units: Vec<_> = areas.units().collect();
    let mut shared = 0;
    for (n, (one, area)) in units.iter().enumerate() {
        let Some(corner) = area.rings().first().and_then(|ring| ring.get(1)) else {
            continue;
        };
        let point = at(
            f64::from(corner.latitude) / 1e6,
            f64::from(corner.longitude) / 1e6,
        );
        let Some((other, _)) = units
            .iter()
            .skip(n + 1)
            .find(|(_, other)| other.position_of(point) == Position::Border)
        else {
            continue;
        };
        shared += 1;
        let found = areas.containing(point);
        let on_border = codes(&found, Relation::OnBorder);
        assert!(on_border.contains(&one.code) && on_border.contains(&other.code));
        assert!(codes(&found, Relation::Inside).is_empty());
        assert!(
            found
                .delegations
                .iter()
                .all(|m| m.to_border_m < NEAR_A_BORDER_M)
        );
    }
    assert!(shared > 100, "{shared}");
}

#[test]
fn a_point_at_sea_is_in_nothing_and_the_nearest_is_named_as_such() {
    let areas = areas().expect("the file reads");
    let found = areas.containing(at(36.9, 11.4));
    assert!(found.delegations.is_empty() && found.governorates.is_empty());
    let nearest = found.nearest.expect("the nearest");
    assert_eq!(nearest.division.governorate(), "15");
    assert!(nearest.to_border_m > 10_000.0);
}

/// Boundaries of an older list say which delegations they do not draw, in the nine governorates
/// that have any.
#[test]
fn an_older_edition_names_what_it_does_not_draw() {
    let census = areas().expect("the file reads");
    let older: String = census
        .units()
        .filter(|(d, _)| d.created.is_none())
        .map(|(d, area)| tn_geo::pack::line(d.code, area.rings()) + "\n")
        .collect();
    let older = Areas::read(&older).expect("the older list reads");
    let mut governorates = std::collections::BTreeSet::new();
    for (division, area) in older.units() {
        let Some(corner) = area.rings().first().and_then(|ring| ring.first()) else {
            continue;
        };
        let point = at(
            f64::from(corner.latitude) / 1e6,
            f64::from(corner.longitude) / 1e6,
        );
        let found = older.containing(point);
        for missing in &found.not_drawn {
            assert!(missing.created.is_some());
        }
        if found
            .not_drawn
            .iter()
            .any(|d| d.governorate() == division.governorate())
        {
            governorates.insert(division.governorate());
        }
        assert!(census.containing(point).not_drawn.is_empty());
    }
    assert_eq!(governorates.len(), 9);
}

#[test]
fn a_file_for_something_else_is_refused() {
    for text in ["115151\t0 0 0 9 9 0\n", "9999\t0 0 0 9 9 0\n", "11\tx\n"] {
        assert!(Areas::read(text).is_err());
    }
}

/// The city of Sousse draws Sidi Abdelhamid over ground that the boundaries give to its
/// neighbour. An answer there names both; nowhere else does one mention it.
#[test]
fn where_the_city_of_sousse_draws_otherwise_the_answer_knows() {
    let rows = include_str!("../data/boundary-differences.tsv");
    let written = rows.lines().filter(|l| !l.starts_with('#')).count();
    assert_eq!(differences().len(), written, "a row does not read");

    let areas = areas().expect("the file reads");
    let in_dispute = areas.containing(at(35.7853, 10.6437));
    assert_eq!(codes(&in_dispute, Relation::Inside), ["3166"]);
    let named: Vec<_> = in_dispute
        .differences
        .iter()
        .map(|d| (d.drawn.code, d.other.code, d.body))
        .collect();
    assert_eq!(named, [("3166", "3154", "the city of Sousse")]);

    for (latitude, longitude) in [
        // In the box and not in the ground: the boundaries give it to 3154 as the city does.
        (35.8000, 10.6600),
        // In 3166 and not in the box.
        (35.7600, 10.6200),
        (36.8008, 10.1865),
    ] {
        let found = areas.containing(at(latitude, longitude));
        assert!(!codes(&found, Relation::Inside).is_empty());
        assert!(found.differences.is_empty(), "{latitude} {longitude}");
    }
}
