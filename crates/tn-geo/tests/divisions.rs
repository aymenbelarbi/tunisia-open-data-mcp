//! The recorded table of divisions: that it is whole, and that every name in it is found.
#![allow(clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};

use tn_geo::divisions::{
    Kind, Level, Link, division, divisions, inside, newer_delegations, resolve, source,
};
use tn_mcp_common::place_key;

fn of(level: Level) -> Vec<&'static tn_geo::divisions::Division> {
    inside(None, level).collect()
}

#[test]
fn the_table_is_the_census_of_2024() {
    let (governorates, delegations, sectors) = (
        of(Level::Governorate),
        of(Level::Delegation),
        of(Level::Sector),
    );
    assert_eq!(
        (governorates.len(), delegations.len(), sectors.len()),
        (24, 279, 2_082)
    );
    assert_eq!(divisions().len(), 24 + 279 + 2_082);
    for units in [&governorates, &delegations, &sectors] {
        let people: u64 = units.iter().map(|d| d.population).sum();
        assert_eq!(people, 11_972_169);
    }
    for unit in divisions() {
        assert!(!unit.french.is_empty() && !unit.arabic.is_empty());
        match unit.parent() {
            None => assert_eq!(unit.level, Level::Governorate),
            Some(parent) => assert!(division(parent).is_some(), "{} has no parent", unit.code),
        }
        assert_eq!(unit.district.is_some(), unit.level == Level::Governorate);
    }
    let codes: BTreeSet<&str> = governorates.iter().map(|d| d.code).collect();
    let gazetteer: BTreeSet<&str> = tn_mcp_common::governorates()
        .iter()
        .map(|g| g.ins_code)
        .collect();
    assert_eq!(codes, gazetteer);
    let head = source().expect("the head is complete");
    assert!(head.edition.starts_with("RGPH 2024"));
}

/// The older list is the recorded region dimension of the institute's data portal. The fifteen
/// delegations it lacks are the fifteen that carry a decree.
#[test]
fn a_delegation_has_a_decree_exactly_when_the_2012_list_lacks_it() {
    let dimension = include_str!("../../../fixtures/ins/dimension_regions.xml");
    let older: BTreeSet<&str> = dimension
        .split("KEY=\"")
        .filter_map(|rest| rest.split('"').next())
        .filter(|key| key.len() == 4 && Level::of_code(key).is_some())
        .collect();
    assert_eq!(older.len(), 264);
    let mut newer = 0;
    for delegation in of(Level::Delegation) {
        assert_eq!(
            delegation.created.is_none(),
            older.contains(delegation.code),
            "{} {}",
            delegation.code,
            delegation.french
        );
        let Some(created) = &delegation.created else {
            continue;
        };
        newer += 1;
        assert!(created.decree.starts_with("20") && created.date.len() == 10);
        assert!(created.gazette.starts_with("no. "));
        assert!(!created.taken_from.is_empty());
        for from in &created.taken_from {
            let from = division(from).expect("a delegation");
            assert_eq!(from.governorate(), delegation.governorate());
            assert!(older.contains(from.code));
        }
    }
    assert_eq!(newer, 15);
    let by_link = |link: Link| {
        of(Level::Delegation)
            .iter()
            .filter(|d| d.created.as_ref().is_some_and(|c| c.link == link))
            .count()
    };
    assert_eq!(
        (
            by_link(Link::OrderRead),
            by_link(Link::OrderTitle),
            by_link(Link::ListsCompared)
        ),
        (8, 1, 6)
    );
    let governorates_with_newer = of(Level::Governorate)
        .iter()
        .filter(|g| newer_delegations(g.code).next().is_some())
        .count();
    assert_eq!(governorates_with_newer, 9);
}

#[test]
fn every_name_finds_its_own_unit_inside_its_parent() {
    for unit in of(Level::Delegation).into_iter().chain(of(Level::Sector)) {
        for name in [
            unit.french,
            unit.arabic,
            unit.french_name(),
            unit.arabic_name(),
        ] {
            let found = resolve(name, unit.parent(), Some(unit.level)).expect("a unit");
            assert_eq!(found.kind, Kind::Name, "{name}");
            assert!(
                found.divisions.contains(&unit),
                "{name} did not find {}",
                unit.code
            );
        }
        let coded = resolve(unit.code, None, None).expect("a unit");
        assert_eq!((coded.kind, coded.divisions), (Kind::Code, vec![unit]));
    }
}

/// A name that several sectors share returns them all, in a fixed order.
#[test]
fn a_shared_name_returns_every_unit_that_carries_it() {
    for (pick, names, sectors) in [(0, 102, 264), (1, 138, 358)] {
        let mut shared: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for sector in of(Level::Sector) {
            let name = if pick == 0 {
                sector.french
            } else {
                sector.arabic
            };
            shared.entry(place_key(name)).or_default().push(sector.code);
        }
        shared.retain(|_, codes| codes.len() > 1);
        let carriers: usize = shared.values().map(Vec::len).sum();
        assert_eq!((shared.len(), carriers), (names, sectors));
        for (name, codes) in &shared {
            let found = resolve(name, None, Some(Level::Sector)).expect("units");
            let got: Vec<&str> = found.divisions.iter().map(|d| d.code).collect();
            assert_eq!(&got, codes, "{name}");
        }
    }
    // No two delegations share a name.
    let names: BTreeSet<String> = of(Level::Delegation)
        .iter()
        .map(|d| place_key(d.french))
        .collect();
    assert_eq!(names.len(), 279);
}

#[test]
fn spellings_a_caller_may_use() {
    for (input, within, level, kind, code) in [
        (
            "Ezzouhour",
            None,
            Some(Level::Delegation),
            Kind::Alias,
            "1162",
        ),
        ("Béni Méhira", None, None, Kind::Alias, "5358"),
        ("Safaqis", None, None, Kind::Alias, "34"),
        (
            "La Marsa",
            None,
            Some(Level::Delegation),
            Kind::Name,
            "1171",
        ),
        ("marsa", None, Some(Level::Delegation), Kind::Words, "1171"),
        (
            "ولاية الكاف",
            None,
            Some(Level::Governorate),
            Kind::Name,
            "23",
        ),
        ("Sousse Sidi Abdelhamid", None, None, Kind::Name, "3154"),
        ("الزاوية القصيبة الثريات", None, None, Kind::Name, "3166"),
        (
            "Ezzouhour",
            Some("42"),
            Some(Level::Delegation),
            Kind::Alias,
            "4253",
        ),
        ("٣١", None, None, Kind::Code, "31"),
    ] {
        let found = resolve(input, within, level).expect(input);
        assert_eq!(found.kind, kind, "{input}");
        assert_eq!(
            found.divisions.first().map(|d| d.code),
            Some(code),
            "{input}"
        );
    }
    let both = resolve("Ezzouhour", None, Some(Level::Delegation)).expect("two");
    assert_eq!(both.divisions.len(), 2);
    for nothing in ["", "  ", "Paris", "9999", "-", "Tunisie"] {
        assert_eq!(resolve(nothing, None, None), None, "{nothing:?}");
    }
}

/// Every spelling of the boundary layer finds its delegation, inside the governorate and, unless
/// another unit is published under that name, in the whole country.
#[test]
fn every_spelling_of_the_boundary_layer_finds_its_delegation() {
    let table = include_str!("../data/boundary-names.tsv");
    let rows: Vec<(&str, &str)> = table
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut cells = line.split('\t').skip(1);
            Some((cells.next()?, cells.next()?))
        })
        .collect();
    assert_eq!(rows.len(), 279);
    let mut by_alias = 0;
    for (name, code) in rows {
        let unit = division(code).expect("a census code");
        let found = resolve(name, unit.parent(), Some(Level::Delegation)).expect(name);
        assert_eq!(found.divisions, [unit], "{name}");
        by_alias += usize::from(found.kind == Kind::Alias);
    }
    assert_eq!(by_alias, 16, "spellings that differ from the census");
    for (name, code) in [("R’gim Maàtoug", "6357"), ("Hammet Jrid", "6256")] {
        let found = resolve(name, None, None).expect(name);
        assert_eq!(found.divisions.first().map(|d| d.code), Some(code));
    }
}

/// The ministry of education writes many delegations as people do, and not as the census does:
/// `El Jem` and not `El djem`.
#[test]
fn the_ministry_of_education_s_spellings_find_their_delegation() {
    for (within, spelling, code) in [
        ("11", "TUNIS EL MADINA", "1152"),
        ("11", "تونس باب بحر", "1153"),
        ("22", "JENDOUBA SUD", "2251"),
        ("22", "JENDOUBA NORD", "2252"),
        ("23", "القلعة الخصبة", "2357"),
        ("41", "ALA", "4157"),
        ("41", "سيدي عمر بوحجلة", "4161"),
        ("42", "MAJEL BEN ABBES", "4263"),
        ("33", "El Jem", "3357"),
        ("17", "Ras Jebel", "1764"),
        ("15", "قليبية", "1557"),
        ("52", "Houmt Souk", "5256"),
    ] {
        let found = resolve(spelling, Some(within), Some(Level::Delegation)).expect(spelling);
        let codes: Vec<&str> = found.divisions.iter().map(|d| d.code).collect();
        assert_eq!(codes, [code], "{spelling}");
    }
}
