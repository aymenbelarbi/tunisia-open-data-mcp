//! The rules of the planner, each on a few made-up sources, and four properties over thousands of
//! made-up questions (#770).
//!
//! The plans for the real sources are pinned in `tests/conformance/golden/geo-plans/`.

#![allow(clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use tn_geo::catalog::{Authority, Evidence, ReadAs, Source};
use tn_geo::coordinate::Coordinate;
use tn_geo::extent::{Extent, Region};
use tn_geo::indicator::{Indicator, Kind, SamePeriod, indicator, indicators};
use tn_geo::period::{Every, Period, Series, Span};
use tn_geo::route::{
    Access, Check, Corroborate, Gate, MAX_CELLS, MAX_READS, National, Offer, Place, Plan, Purpose,
    Request, Role, Time, Wanted, plan,
};

fn period(text: &str) -> Period {
    Period::read(text).expect("a period")
}

fn span(text: &str) -> Span {
    Span::read(text).expect("a span")
}

fn today() -> Period {
    period("2027-01")
}

/// A source. It lives as long as the test run, as the real ones live as long as the program.
fn source(id: &str, authority: Authority, evidence: Evidence, lineage: &[&str]) -> &'static Source {
    Box::leak(Box::new(Source {
        id: id.to_owned(),
        title: id.to_owned(),
        publisher: id.to_owned(),
        publisher_kind: "research".to_owned(),
        authority,
        evidence,
        read: ReadAs::Grid,
        address: format!("https://{id}.example"),
        edition: "one".to_owned(),
        cite: id.to_owned(),
        terms: "none stated".to_owned(),
        terms_ref: None,
        may_be_copied: false,
        lineage: lineage.iter().map(|part| (*part).to_owned()).collect(),
        crs: Some("EPSG:4326".to_owned()),
        recon: Vec::new(),
        verified: "2027-01-02".to_owned(),
        not_read: None,
        offers: Vec::new(),
    }))
}

fn grid(source: &'static Source, indicator: &str, cell_metres: u32, time: Time) -> Offer {
    Offer {
        source,
        layer: None,
        indicator: indicator.to_owned(),
        measure: None,
        holds: "a value".to_owned(),
        access: Access::Grid,
        cell_metres: Some(cell_metres),
        time,
        covers: Region::Country,
        sends_place: false,
        point_by: None,
        only_at_a_point: None,
    }
}

fn places(source: &'static Source, indicator: &str) -> Offer {
    Offer {
        access: Access::Features,
        cell_metres: None,
        ..grid(source, indicator, 1, Time::Once(None))
    }
}

fn link(offer: Offer) -> Offer {
    Offer {
        access: Access::Link,
        ..offer
    }
}

fn monthly(from: &str) -> Time {
    Time::Steps(Series {
        every: Every::Month,
        from: period(from),
        to: None,
        late: 1,
    })
}

fn yearly(from: &str) -> Time {
    Time::Steps(Series {
        every: Every::Year,
        from: period(from),
        to: None,
        late: 1,
    })
}

fn known(id: &str) -> &'static Indicator {
    indicator(id).expect("an indicator")
}

/// A delegation of 400 square kilometres in the middle of the country.
fn delegation() -> Place {
    Place::unit(
        Extent::between((35.4, 35.6), (9.9, 10.1)).expect("a box"),
        400.0,
    )
}

fn point() -> Place {
    Place::point(Coordinate::new_for_test(35.5, 10.0)).expect("a point")
}

trait ForTest {
    fn new_for_test(latitude: f64, longitude: f64) -> Coordinate;
}

impl ForTest for Coordinate {
    fn new_for_test(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate::new(tn_geo::coordinate::Degrees {
            latitude,
            longitude,
        })
        .expect("a coordinate")
    }
}

fn ask(id: &str) -> Request<'static> {
    Request {
        indicator: known(id),
        place: delegation(),
        when: None,
        today: today(),
        purpose: Purpose::Measure,
        largest_cell_metres: None,
        corroborate: Corroborate::WhenUseful,
        max_reads: MAX_READS,
    }
}

fn refused(plan: &Plan<'_>, id: &str) -> (Gate, String) {
    plan.refused
        .iter()
        .find(|refusal| refusal.offer.id() == id)
        .map(|refusal| (refusal.gate, refusal.reason.clone()))
        .unwrap_or_else(|| panic!("{id} was not refused: {plan:?}"))
}

fn first<'a>(plan: &'a Plan<'_>) -> &'a str {
    plan.primary().expect("a first source").offer.id()
}

use Authority::{External, National as Tunisian};
use Evidence::{
    AdministrativeRecord, DerivedProduct, DirectMeasurement, Model, SatelliteObservation,
};

// ---------------------------------------------------------------------------- what comes first

/// For a fact that a body decided, its own record wins, however good another source is.
#[test]
fn a_tunisian_body_comes_first_for_what_it_decided() {
    assert_eq!(known("hill_lake").kind, Kind::Identity);
    let offers = [
        places(
            source("world", External, DirectMeasurement, &["a"]),
            "hill_lake",
        ),
        places(
            source("ministry", Tunisian, DerivedProduct, &["b"]),
            "hill_lake",
        ),
    ];
    let plan = plan(&offers, &ask("hill_lake"));
    assert_eq!(first(&plan), "ministry");
    assert_eq!(plan.national, National::Read);
    assert_eq!(
        plan.primary().expect("a step").why,
        "A Tunisian body answers for it, which comes before world."
    );
}

/// For what is measured, the kind of evidence wins, and a Tunisian source only among equals.
#[test]
fn the_kind_of_evidence_comes_first_for_what_is_measured() {
    assert_eq!(known("rainfall").kind, Kind::Physical);
    let model = source("ministry-model", Tunisian, Model, &["a"]);
    let seen = source("satellite", External, SatelliteObservation, &["b"]);
    let also_seen = source("ministry-pictures", Tunisian, SatelliteObservation, &["c"]);
    let of = |source| grid(source, "rainfall", 1_000, monthly("2000-01"));

    let two = [of(model), of(seen)];
    let plan_of_two = plan(&two, &ask("rainfall"));
    assert_eq!(first(&plan_of_two), "satellite");
    assert_eq!(
        plan_of_two.primary().expect("a step").why,
        "An observation from a satellite comes before a model, which ministry-model is."
    );
    assert_eq!(plan_of_two.national, National::Refused);

    let three = [of(model), of(seen), of(also_seen)];
    let plan_of_three = plan(&three, &ask("rainfall"));
    assert_eq!(first(&plan_of_three), "ministry-pictures");
    assert_eq!(
        plan_of_three.primary().expect("a step").why,
        "A Tunisian body answers for it, which comes before satellite."
    );
}

#[test]
fn the_score_then_the_newer_data_then_the_name_decide_between_equals() {
    let new = |id| source(id, External, SatelliteObservation, &[id]);
    let coarse = grid(
        new("a-coarse"),
        "elevation",
        9_000,
        Time::Once(Some(span("2020"))),
    );
    let fine = grid(
        new("b-fine"),
        "elevation",
        30,
        Time::Once(Some(span("2000"))),
    );
    let fine_and_new = grid(
        new("c-new"),
        "elevation",
        30,
        Time::Once(Some(span("2015"))),
    );
    let same = grid(
        new("d-same"),
        "elevation",
        30,
        Time::Once(Some(span("2015"))),
    );

    let offers = [coarse.clone(), fine.clone()];
    let by_score = plan(&offers, &ask("elevation"));
    assert_eq!(first(&by_score), "b-fine");
    let why = &by_score.primary().expect("a step").why;
    assert!(why.starts_with("It fits better than a-coarse: "), "{why}");

    let offers = [fine.clone(), fine_and_new.clone()];
    let by_date = plan(&offers, &ask("elevation"));
    assert_eq!(first(&by_date), "c-new");
    assert_eq!(
        by_date.primary().expect("a step").why,
        "It fits as well as b-fine, and its data are newer."
    );

    let offers = [same, fine_and_new];
    let by_name = plan(&offers, &ask("elevation"));
    assert_eq!(first(&by_name), "c-new");
    assert_eq!(
        by_name.primary().expect("a step").why,
        "It fits as well as d-same; the order of the names decides."
    );

    let offers = [coarse];
    let alone = plan(&offers, &ask("elevation"));
    assert_eq!(
        alone.primary().expect("a step").why,
        "The only source that can be read for this."
    );
}

// -------------------------------------------------------------------------------------- gates

#[test]
fn a_source_of_another_place_or_time_is_refused_and_says_what_it_has() {
    let any = source("any", External, SatelliteObservation, &["a"]);
    let elsewhere = Offer {
        covers: Region::Sousse,
        ..places(any, "hill_lake")
    };
    let offers = [elsewhere];
    assert_eq!(
        refused(&plan(&offers, &ask("hill_lake")), "any"),
        (Gate::Area, "It covers the city of Sousse.".to_owned())
    );

    let in_2015 = Request {
        when: Some(span("2015")),
        ..ask("land_cover")
    };
    for (time, says) in [
        (Time::Once(Some(span("2021"))), "It is about 2021."),
        (
            Time::Once(None),
            "It gives the state of today and no earlier one.",
        ),
        (yearly("2017"), "Its values begin in 2017."),
        (Time::Events(period("2016")), "Its records begin in 2016."),
    ] {
        let offers = [grid(any, "land_cover", 10, time)];
        assert_eq!(
            refused(&plan(&offers, &in_2015), "any"),
            (Gate::Time, says.to_owned())
        );
    }

    let in_march = Request {
        when: Some(span("2025-03")),
        ..ask("rainfall")
    };
    let offers = [grid(any, "rainfall", 1_000, yearly("2017"))];
    assert_eq!(
        refused(&plan(&offers, &in_march), "any"),
        (
            Gate::Time,
            "It has one value a year and none for a month.".to_owned()
        )
    );
    // The same source has the year.
    let in_2025 = Request {
        when: Some(span("2025")),
        ..ask("rainfall")
    };
    assert_eq!(first(&plan(&offers, &in_2025)), "any");
}

/// Something that does not change is not refused for its date.
#[test]
fn the_date_of_a_map_does_not_matter_for_what_does_not_change() {
    assert_eq!(known("elevation").same_period, SamePeriod::Any);
    let offers = [grid(
        source("old", External, DirectMeasurement, &["a"]),
        "elevation",
        30,
        Time::Once(Some(span("2000"))),
    )];
    let request = Request {
        when: Some(span("2026-05")),
        ..ask("elevation")
    };
    let plan = plan(&offers, &request);
    assert_eq!(plan.primary().expect("a step").score.time, 25);
}

/// The case of the design: gravity seen from space says something about a region, and nothing
/// about a delegation.
#[test]
fn a_cell_wider_than_the_place_is_refused() {
    let gravity = source("gravity", External, SatelliteObservation, &["grace"]);
    let offers = [grid(
        gravity,
        "water_mass_change",
        110_000,
        monthly("2002-04"),
    )];
    let (gate, reason) = refused(&plan(&offers, &ask("water_mass_change")), "gravity");
    assert_eq!(gate, Gate::Resolution);
    assert_eq!(
        reason,
        "One of its values stands for a cell about 110 km wide, which is wider than the place \
         asked about."
    );
    let country = Request {
        place: Place::country(155_000.0),
        ..ask("water_mass_change")
    };
    let wide = plan(&offers, &country);
    assert_eq!(first(&wide), "gravity");
    // A country has no point, so the step says that it needs one.
    assert!(wide.primary().expect("a step").needs_point);

    // A point has no width, but the caller can say how fine a value has to be.
    let fine = Request {
        place: point(),
        largest_cell_metres: Some(1_500),
        ..ask("water_mass_change")
    };
    let (gate, reason) = refused(&plan(&offers, &fine), "gravity");
    assert_eq!(gate, Gate::Resolution);
    assert!(
        reason.ends_with("and at most 1.5 km was asked for."),
        "{reason}"
    );
}

/// The case of the design: two maps of two years are no change over time.
#[test]
fn a_change_over_time_needs_three_dates_by_one_method() {
    let covers = |id, time| {
        grid(
            source(id, External, SatelliteObservation, &[id]),
            "land_cover",
            10,
            time,
        )
    };
    let offers = [
        covers("map-2020", Time::Once(Some(span("2020")))),
        covers("map-2021", Time::Once(Some(span("2021")))),
        covers("maps-of-each-year", yearly("2017")),
        covers("young", yearly("2024")),
    ];
    let request = Request {
        purpose: Purpose::Trend,
        when: Some(span("2017..2025")),
        ..ask("land_cover")
    };
    let trend = plan(&offers, &request);
    let step = trend.primary().expect("a step");
    assert_eq!(step.offer.id(), "maps-of-each-year");
    let times = step.times.expect("years");
    assert_eq!(
        (times.first, times.last, times.count),
        (period("2017"), period("2025"), 9)
    );
    for id in ["map-2020", "map-2021"] {
        assert_eq!(
            refused(&trend, id),
            (
                Gate::Purpose,
                "It has one date, which shows no change.".to_owned()
            )
        );
    }
    assert_eq!(
        refused(&trend, "young").1,
        "A change over time needs 3 dates by one method, and it has 2."
    );

    // A value that is itself a rate is a change over time.
    let rate = source("rate", External, DerivedProduct, &["a"]);
    let offers = [Offer {
        time: Time::Rate(span("2000..2025")),
        access: Access::Recorded,
        cell_metres: None,
        ..places(rate, "shoreline_change")
    }];
    let request = Request {
        purpose: Purpose::Trend,
        ..ask("shoreline_change")
    };
    assert_eq!(first(&plan(&offers, &request)), "rate");
}

#[test]
fn a_grid_is_no_list_of_places() {
    let offers = [grid(
        source("grid", External, SatelliteObservation, &["a"]),
        "surface_water",
        30,
        yearly("1984"),
    )];
    let request = Request {
        purpose: Purpose::Locate,
        ..ask("surface_water")
    };
    assert_eq!(refused(&plan(&offers, &request), "grid").0, Gate::Purpose);
}

#[test]
fn what_needs_more_reads_than_are_left_is_refused() {
    let years = source("years", External, SatelliteObservation, &["a"]);
    let offers = [grid(years, "land_cover", 10, yearly("2017"))];
    let request = Request {
        purpose: Purpose::Trend,
        max_reads: 2,
        ..ask("land_cover")
    };
    assert_eq!(
        refused(&plan(&offers, &request), "years"),
        (
            Gate::Cost,
            "It needs 3 or more reads, and 2 are left.".to_owned()
        )
    );
    // With five, the newest five are read, and the answer says that seven are not.
    let request = Request {
        max_reads: 5,
        when: Some(span("2017..2025")),
        ..request
    };
    let five = plan(&offers, &request);
    let times = five.primary().expect("a step").times.expect("years");
    assert_eq!(
        (times.first, times.count, times.left_out),
        (period("2021"), 5, 4)
    );
}

// -------------------------------------------------------------------------------------- check

#[test]
fn a_second_source_is_read_when_it_was_made_from_something_else() {
    let seen = |id, lineage: &[&str]| {
        grid(
            source(id, External, SatelliteObservation, lineage),
            "elevation",
            30,
            Time::Once(Some(span("2010"))),
        )
    };
    let compare = Request {
        purpose: Purpose::Compare,
        ..ask("elevation")
    };
    let offers = [
        seen("a", &["radar", "copy"]),
        seen("b", &["radar"]),
        seen("c", &["photographs"]),
        seen("d", &["lasers"]),
    ];
    let checked = plan(&offers, &compare);
    assert_eq!(first(&checked), "a");
    let second = checked.corroborating().expect("a check");
    assert_eq!((second.offer.id(), second.independent), ("c", Some(true)));
    assert_eq!(checked.check, Check::Read(Wanted::Purpose));
    assert_eq!(checked.steps.len(), 2, "one check is enough");
    for id in ["b", "d"] {
        let (gate, reason) = refused(&checked, id);
        assert_eq!(gate, Gate::AddsNothing);
        assert!(
            reason.starts_with("It fits, and a already answers"),
            "{reason}"
        );
    }

    // With nothing independent, the other one is shown and said to be no check.
    let related = plan(&offers[..2], &compare);
    assert_eq!(related.check, Check::Missing(Wanted::Purpose));
    assert!(related.corroborating().is_none());
    let beside = &related.steps[1];
    assert_eq!(
        (beside.role, beside.independent),
        (Role::Contextual, Some(false))
    );
    assert_eq!(
        beside.why,
        "Made from the same data as a, so it is no check of it."
    );

    // A source that does not say what it was made from is no check either.
    let unknown = [seen("a", &["radar"]), seen("b", &[])];
    let unknown = plan(&unknown, &compare);
    assert_eq!(unknown.check, Check::Missing(Wanted::Purpose));
    assert_eq!(unknown.steps[1].independent, None);
}

#[test]
fn a_second_source_is_wanted_for_a_reason_that_is_named() {
    let of = |evidence, covers, time| {
        [Offer {
            covers,
            ..grid(
                source("one", External, evidence, &["a"]),
                "rainfall",
                1_000,
                time,
            )
        }]
    };
    let now = monthly("2000-01");
    let ended = Time::Steps(Series {
        every: Every::Month,
        from: period("2000-01"),
        to: Some(period("2026-06")),
        late: 1,
    });
    let check = |offers: &[Offer], request: &Request<'_>| plan(offers, request).check;
    let plain = ask("rainfall");
    let whole = Region::Country;
    assert_eq!(
        check(&of(SatelliteObservation, whole, now), &plain),
        Check::NotWanted
    );
    assert_eq!(
        check(&of(Model, whole, now), &plain),
        Check::Missing(Wanted::Model)
    );
    assert_eq!(
        check(&of(SatelliteObservation, whole, ended), &plain),
        Check::Missing(Wanted::Old)
    );
    let around_sousse = Request {
        place: Place::unit(
            Extent::between((35.7, 35.9), (10.5, 10.7)).expect("a box"),
            300.0,
        ),
        ..plain
    };
    assert_eq!(
        check(
            &of(SatelliteObservation, Region::Sousse, now),
            &around_sousse
        ),
        Check::Missing(Wanted::Part)
    );
    let always = Request {
        corroborate: Corroborate::Always,
        ..plain
    };
    assert_eq!(
        check(&of(SatelliteObservation, whole, now), &always),
        Check::Missing(Wanted::Asked)
    );
    let never = Request {
        corroborate: Corroborate::Never,
        purpose: Purpose::Compare,
        ..plain
    };
    assert_eq!(check(&of(Model, whole, now), &never), Check::NotWanted);
}

/// A check of another month says nothing, so it is read at the time of the first source.
#[test]
fn the_check_is_read_at_the_time_of_the_first_source() {
    let of = |id, time| {
        grid(
            source(id, External, SatelliteObservation, &[id]),
            "rainfall",
            1_000,
            time,
        )
    };
    let offers = [
        of("a-first", monthly("2000-01")),
        of(
            "b-ended",
            Time::Steps(Series {
                every: Every::Month,
                from: period("2000-01"),
                to: Some(period("2026-06")),
                late: 1,
            }),
        ),
        of("c-second", monthly("2010-01")),
    ];
    let request = Request {
        purpose: Purpose::Trend,
        ..ask("rainfall")
    };
    let trend = plan(&offers, &request);
    let (one, two) = (
        trend.primary().expect("a step").times.expect("months"),
        trend
            .corroborating()
            .expect("a check")
            .times
            .expect("months"),
    );
    assert_eq!(
        (one.first, one.last),
        (period("2025-12"), period("2026-11"))
    );
    assert_eq!(two.last, one.last);
    // Twelve cells for the first source leave four of the sixteen for the check.
    assert_eq!((one.count, two.count), (12, 4));
    assert_eq!(trend.reads, MAX_CELLS);
}

// ------------------------------------------------------------------------- links and context

/// A register without outlines says which unit holds a point only with the outlines of another
/// source, so that source is no check of it.
#[test]
fn outlines_that_place_a_point_are_no_second_source_for_it() {
    let outlines = source("outlines", External, DerivedProduct, &["a"]);
    let recorded = |offer: Offer| Offer {
        access: Access::Recorded,
        ..offer
    };
    let offers = [
        recorded(Offer {
            point_by: Some(outlines),
            ..places(
                source("register", Tunisian, AdministrativeRecord, &["b"]),
                "administrative_unit",
            )
        }),
        recorded(Offer {
            only_at_a_point: Some("It says which unit holds a point".to_owned()),
            ..places(outlines, "administrative_unit")
        }),
    ];
    let request = Request {
        corroborate: Corroborate::Always,
        ..ask("administrative_unit")
    };

    let named = plan(&offers, &request);
    assert_eq!(first(&named), "register");
    let (gate, reason) = refused(&named, "outlines");
    assert_eq!(gate, Gate::Area, "{reason}");

    let at_a_point = plan(
        &offers,
        &Request {
            place: point(),
            ..request
        },
    );
    assert_eq!(first(&at_a_point), "register");
    assert_eq!(at_a_point.steps.len(), 1);
    let (gate, reason) = refused(&at_a_point, "outlines");
    assert_eq!(gate, Gate::AddsNothing, "{reason}");
    assert!(matches!(at_a_point.check, Check::Missing(_)));
}

#[test]
fn a_source_that_is_not_read_is_given_as_a_link() {
    let ministry = source("ministry", Tunisian, AdministrativeRecord, &["gauges"]);
    let seen = source("satellite", External, SatelliteObservation, &["b"]);
    let offers = [
        link(places(ministry, "rainfall")),
        grid(seen, "rainfall", 5_000, monthly("1981-01")),
    ];
    let linked = plan(&offers, &ask("rainfall"));
    assert_eq!(first(&linked), "satellite");
    assert_eq!(linked.links.len(), 1);
    assert_eq!(linked.national, National::Linked);

    let only_link = plan(&offers[..1], &ask("rainfall"));
    assert!(only_link.steps.is_empty());
    assert_eq!(only_link.links[0].id(), "ministry");

    let nothing = plan(&[], &ask("rainfall"));
    assert!(nothing.steps.is_empty() && nothing.links.is_empty());
    assert_eq!(nothing.national, National::None);
}

#[test]
fn what_helps_to_understand_is_shown_beside_when_it_was_asked_for() {
    let of = |id, of_what: &str, lineage: &[&str], time| {
        grid(
            source(id, External, SatelliteObservation, lineage),
            of_what,
            100,
            time,
        )
    };
    let offers = [
        of("rain", "rainfall", &["clouds"], monthly("1981-01")),
        of(
            "green",
            "vegetation_anomaly",
            &["landsat"],
            monthly("2017-01"),
        ),
        of(
            "water-use",
            "evapotranspiration",
            &["clouds"],
            monthly("2018-01"),
        ),
        link(of("stress", "crop_stress", &["avhrr"], monthly("1984-10"))),
    ];
    let request = Request {
        purpose: Purpose::Context,
        when: Some(span("2026-07..2026-11")),
        ..ask("rainfall")
    };
    let context = plan(&offers, &request);
    let steps: Vec<(&str, Role, u32)> = context
        .steps
        .iter()
        .map(|step| (step.offer.id(), step.role, step.reads))
        .collect();
    assert_eq!(
        steps,
        [
            ("rain", Role::Primary, 5),
            ("green", Role::Contextual, 3),
            ("water-use", Role::Contextual, 3),
        ]
    );
    assert_eq!(
        context.steps[1].why,
        format!(
            "Shown beside the answer: {}.",
            known("vegetation_anomaly").asks
        )
    );
    assert_eq!(context.steps[2].independent, Some(false));
    // What can only be linked is linked.
    assert_eq!(context.links[0].id(), "stress");
    // Nobody asked for context here.
    let plain = plan(&offers, &ask("rainfall"));
    assert_eq!(plain.steps.len(), 1);
}

// --------------------------------------------------------------------------------- properties

/// A generator of numbers that are the same in every run (SplitMix64).
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, limit: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(limit).expect("a limit")).expect("a number")
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }
}

/// Forty sources of every kind. They are made once, because each stays in memory.
fn sources(numbers: &mut Numbers) -> Vec<&'static Source> {
    (0..40)
        .map(|n| {
            let lineage = ["radar", "landsat", "modis", "gauges", "model"];
            let parts: Vec<&str> = (0..numbers.below(3))
                .map(|_| numbers.one_of(&lineage))
                .collect();
            source(
                &format!("s{n:02}"),
                numbers.one_of(&[Tunisian, External]),
                numbers.one_of(&[
                    AdministrativeRecord,
                    DirectMeasurement,
                    SatelliteObservation,
                    Evidence::Interpolated,
                    Model,
                    DerivedProduct,
                ]),
                &parts,
            )
        })
        .collect()
}

fn some_span(numbers: &mut Numbers) -> Span {
    loop {
        let mut period = || {
            let year = 1985 + numbers.below(44);
            if numbers.below(2) == 0 {
                format!("{year}")
            } else {
                format!("{year}-{:02}", 1 + numbers.below(12))
            }
        };
        if let Some(span) = Span::read(&format!("{}..{}", period(), period())) {
            return span;
        }
    }
}

fn some_offer(numbers: &mut Numbers, sources: &[&'static Source], n: usize) -> Offer {
    // A few indicators that stand beside each other, so that offers meet.
    let of = [
        "rainfall",
        "vegetation",
        "vegetation_anomaly",
        "land_cover",
        "evapotranspiration",
        "surface_water",
    ];
    let span = some_span(numbers);
    let series = Series {
        every: numbers.one_of(&[Every::Day, Every::TenDays, Every::Month, Every::Year]),
        from: span.first(),
        to: (numbers.below(3) == 0).then(|| span.last()),
        late: u32::try_from(numbers.below(15)).expect("a number"),
    };
    let access = numbers.one_of(&[
        Access::Grid,
        Access::Grid,
        Access::Features,
        Access::Recorded,
        Access::Link,
    ]);
    Offer {
        source: sources[numbers.below(sources.len())],
        layer: Some(format!("layer-{n:02}")),
        indicator: numbers.one_of(&of).to_owned(),
        measure: None,
        holds: "something".to_owned(),
        access,
        cell_metres: (access != Access::Features)
            .then(|| numbers.one_of(&[10, 100, 5_000, 25_000, 110_000])),
        time: match numbers.below(5) {
            0 => Time::Once(None),
            1 => Time::Once(Some(span)),
            2 => Time::Events(span.first()),
            3 => Time::Rate(span),
            _ => Time::Steps(series),
        },
        covers: numbers.one_of(&[Region::Country, Region::Country, Region::Sousse]),
        sends_place: false,
        point_by: None,
        only_at_a_point: None,
    }
}

fn some_request(numbers: &mut Numbers) -> Request<'static> {
    let ids = [
        "rainfall",
        "vegetation",
        "land_cover",
        "surface_water",
        "evapotranspiration",
    ];
    let (south, west) = (35.6 + numbers.below(20) as f64 / 100.0, 10.4);
    let place = match numbers.below(3) {
        0 => point(),
        1 => Place::unit(
            Extent::between((south, south + 0.2), (west, west + 0.2)).expect("a box"),
            [30.0, 400.0, 9_000.0][numbers.below(3)],
        ),
        _ => Place::country(155_000.0),
    };
    Request {
        indicator: known(numbers.one_of(&ids)),
        place,
        when: (numbers.below(3) != 0).then(|| some_span(numbers)),
        today: today(),
        purpose: numbers.one_of(&[
            Purpose::Locate,
            Purpose::Measure,
            Purpose::Compare,
            Purpose::Trend,
            Purpose::Context,
        ]),
        largest_cell_metres: (numbers.below(4) == 0).then(|| numbers.one_of(&[50, 1_000, 30_000])),
        corroborate: numbers.one_of(&[
            Corroborate::Never,
            Corroborate::WhenUseful,
            Corroborate::Always,
        ]),
        max_reads: u32::try_from(1 + numbers.below(30)).expect("a number"),
    }
}

/// What a plan reads, as text: enough to tell two plans apart.
fn reads(plan: &Plan<'_>) -> String {
    let steps: Vec<String> = plan
        .steps
        .iter()
        .map(|s| {
            format!(
                "{} {} {:?} {:?} {}",
                s.offer.id(),
                s.offer.indicator,
                s.role,
                s.times,
                s.reads
            )
        })
        .collect();
    let links: Vec<&str> = plan.links.iter().map(|offer| offer.id()).collect();
    format!("{steps:?} {links:?} {:?}", plan.check)
}

/// The gates, written a second time and in another way, for what a plan may not contain.
fn breaks_a_gate(offer: &Offer, request: &Request<'_>, width_km: Option<f64>) -> bool {
    let cell = offer.cell_metres.map(f64::from);
    cell.zip(width_km)
        .is_some_and(|(cell, km)| cell > km * 1_000.0)
        || cell
            .zip(request.largest_cell_metres)
            .is_some_and(|(cell, most)| cell > f64::from(most))
}

#[test]
fn four_things_hold_for_every_plan() {
    let mut numbers = Numbers(770);
    let sources = sources(&mut numbers);
    let (mut with_steps, mut with_check, mut gates) = (0, 0, std::collections::BTreeSet::new());
    for round in 0..6_000 {
        let count = 1 + numbers.below(24);
        let offers: Vec<Offer> = (0..count)
            .map(|n| some_offer(&mut numbers, &sources, n))
            .collect();
        let request = some_request(&mut numbers);
        let made = plan(&offers, &request);
        with_steps += usize::from(!made.steps.is_empty());
        with_check += usize::from(made.corroborating().is_some());
        gates.extend(made.refused.iter().map(|refusal| refusal.gate));

        // 1. No plan reads more than it may.
        let cells: u32 = made
            .steps
            .iter()
            .filter(|step| step.offer.access == Access::Grid)
            .map(|step| step.reads)
            .sum();
        let sum: u32 = made.steps.iter().map(|step| step.reads).sum();
        assert_eq!(sum, made.reads, "{round}");
        assert!(sum <= request.max_reads.min(MAX_READS), "{round}: {made:?}");
        assert!(cells <= MAX_CELLS, "{round}: {made:?}");

        // 2. No plan holds a source that does not pass a gate, or one source twice.
        let width = match request.place {
            place if place == Place::country(155_000.0) => Some(155_000_f64.sqrt()),
            place if place == point() => None,
            _ => [30.0_f64, 400.0, 9_000.0]
                .into_iter()
                .map(f64::sqrt)
                .find(|km| {
                    (0..20).any(|n| {
                        let south = 35.6 + f64::from(n) / 100.0;
                        Extent::between((south, south + 0.2), (10.4, 10.4 + 0.2))
                            .is_some_and(|extent| request.place == Place::unit(extent, km * km))
                    })
                }),
        };
        let mut seen = std::collections::BTreeSet::new();
        for step in &made.steps {
            assert!(
                !breaks_a_gate(step.offer, &request, width),
                "{round}: {step:?}"
            );
            assert!(step.offer.access != Access::Link, "{round}: {step:?}");
            assert!(seen.insert(step.offer.id()), "{round}: {step:?}");
            assert!(step.score.total() <= 100 && step.coverage > 0.0, "{round}");
            if let (Time::Steps(series), Some(times)) = (step.offer.time, step.times) {
                assert!(times.first >= series.first(), "{round}: {step:?}");
                assert!(times.count <= MAX_STEPS_OF_A_PLAN, "{round}: {step:?}");
                assert_eq!(
                    times.count,
                    series.steps_between(times.first, times.last) + 1,
                    "{round}: {step:?}"
                );
            }
        }
        for offer in &made.links {
            assert!(!breaks_a_gate(offer, &request, width), "{round}: {offer:?}");
        }

        // 3. The same question gets the same plan, in whatever order the sources stand.
        let mut turned = offers.clone();
        turned.rotate_left(numbers.below(count));
        turned.reverse();
        assert_eq!(reads(&made), reads(&plan(&turned, &request)), "{round}");

        // 4. A source that was refused by a gate changes nothing by being there.
        let kept: Vec<Offer> = offers
            .iter()
            .filter(|offer| {
                !made.refused.iter().any(|refusal| {
                    refusal.gate != Gate::AddsNothing && refusal.offer.id() == offer.id()
                })
            })
            .cloned()
            .collect();
        assert_eq!(reads(&made), reads(&plan(&kept, &request)), "{round}");
    }
    // The questions were not all of one kind.
    assert!(
        with_steps > 2_000 && with_check > 100,
        "{with_steps} {with_check}"
    );
    assert_eq!(gates.len(), 6, "{gates:?}");
}

const MAX_STEPS_OF_A_PLAN: u32 = 12;

/// Every indicator that is shown beside another exists, and none stands beside itself.
#[test]
fn what_stands_beside_an_indicator_is_another_one() {
    for one in indicators() {
        for id in &one.beside {
            assert!(indicator(id).is_some(), "{}: {id}", one.id);
            assert_ne!(id, &one.id);
        }
    }
}
