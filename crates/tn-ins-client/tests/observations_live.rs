//! The observation tool, end to end against the live portal.
//!
//! The fixture tests in `observations.rs` prove the parser matches what the
//! portal sent *once*. This proves the whole path still works today: catalogue
//! lookup, dimension resolution, request construction, transport, parsing, and
//! the empty-result diagnosis.
//!
//! Kept out of default CI because it needs the portal, which is slow and has
//! been taken down once already by unthrottled probing.
//!
//! ```sh
//! cargo test -p tn-ins-client --features live-tests --test observations_live -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::panic
)]

use tn_ins_client::{Catalogue, Frequency, InsClient, Outcome, Selection};

// When a test skips and when it fails; held to real error values by `no_answer_rule.rs`.
#[path = "support/no_answer.rs"]
mod no_answer;

const CUBE: &str = "C_NSO";
const INDICATOR: &str = "27523489"; // Superficie agricole utilisée totale (SAU)
const REGION: &str = "0"; // Tunisie
const DIM_INDICATORS: &str = "RDS_DICT_INDICATORS_NSO";
const DIM_REGIONS: &str = "RDS_DICT_REGIONS_NSO";

fn selection(indicator: &str) -> Selection {
    Selection::new(CUBE)
        .with(DIM_INDICATORS, indicator)
        .with(DIM_REGIONS, REGION)
}

/// The catalogue, or `None` after printing the skip line when the portal gives none.
///
/// Every test here needs it. The portal not answering and the portal answering
/// `GetStructure` with `IncorrectRequest` are skips (`no_answer::skip_line`). Any other
/// error is an answer and fails the test.
async fn catalogue_or_skip(client: &InsClient) -> Option<Catalogue> {
    match client.structure().await {
        Ok(catalogue) => Some(catalogue),
        Err(error) => match no_answer::skip_line(&error) {
            Some(line) => {
                println!("{line}");
                None
            }
            None => panic!("GetStructure failed: {error}"),
        },
    }
}

#[tokio::test]
#[ignore = "hits the live INS portal"]
async fn observations_still_arrive() {
    let client = InsClient::new().expect("client");
    let Some(catalogue) = catalogue_or_skip(&client).await else {
        return;
    };

    // ---- borders ---------------------------------------------------------
    let borders = client
        .data_borders(&selection(INDICATOR))
        .await
        .expect("borders");
    println!("borders: {}..{}", borders.start, borders.finish);
    assert!(!borders.is_empty(), "this indicator should have data");
    assert!(borders.start >= 1900 && borders.finish >= borders.start);

    // ---- data over that range -------------------------------------------
    let from = borders.start.to_string();
    let to = borders.finish.to_string();
    let series = client
        .data(&selection(INDICATOR), Some((&from, &to)))
        .await
        .expect("data");

    println!("observations: {}", series.len());
    assert!(!series.is_empty(), "the borders promised data");
    assert_eq!(
        series.interpret(&borders),
        Outcome::Data,
        "a non-empty series is data"
    );

    let first = series.observations.first().expect("first");
    println!(
        "first: {} = {:?} ({})",
        first.period.raw, first.value, first.raw_value
    );
    assert_eq!(first.period.frequency, Frequency::Annual);
    assert!(first.value.is_some(), "values should parse as numbers");
    assert_eq!(
        first.coordinates.get(DIM_INDICATORS).map(String::as_str),
        Some(INDICATOR),
        "the portal echoes the selection back on every observation"
    );

    // The count should match the range the borders reported. If it stops
    // matching, either the portal changed or the period filter stopped being
    // applied — and the second is the dangerous one.
    let expected = usize::try_from(borders.finish - borders.start + 1).unwrap_or(0);
    assert_eq!(
        series.len(),
        expected,
        "expected one observation per year in {from}..{to}"
    );

    // ---- the two kinds of nothing ---------------------------------------
    //
    // The distinction the spec requires, checked against the live portal
    // rather than only against a recorded fixture.
    let outside = client
        .data(&selection(INDICATOR), Some(("2200", "2210")))
        .await
        .expect("far-future window");
    assert!(outside.is_empty());
    assert_eq!(
        outside.interpret(&borders),
        Outcome::OutsideRange {
            available_from: borders.start,
            available_to: borders.finish,
        },
        "data exists, just not then"
    );

    let nonexistent = selection("99999999");
    let no_borders = client.data_borders(&nonexistent).await.expect("borders");
    let nothing = client.data(&nonexistent, None).await.expect("data");
    assert!(no_borders.is_empty(), "a fake indicator has no range");
    assert_eq!(
        nothing.interpret(&no_borders),
        Outcome::NoSuchSelection,
        "no data at any period — widening the window will not help"
    );

    // ---- the guard -------------------------------------------------------
    //
    // Not sent to the portal: an unknown dimension id drops the filter and
    // returns the whole cube, 29 MB on C_NSO. The point of the check is that
    // this request never leaves the process.
    let reckless = Selection::new(CUBE).with("RDS_DICT_NOPE", "1");
    let err = client
        .checked_data(&catalogue, &reckless, None)
        .await
        .expect_err("an unknown dimension must be refused locally");
    println!("guard: {err}");
    assert!(err.to_string().contains("RDS_DICT_NOPE"));

    println!("\nall live assertions passed");
}

// ------------------------------------------ dimensions nobody constrained

/// The cube whose figures are split by sex and age band.
///
/// `C_NSO`, which every other test here uses, has one Custom dimension (`UNITS`) that
/// holds a single element — so it cannot show this. Seventy-one of the portal's
/// seventy-eight cubes have Custom dimensions, and this is what they do.
const STRATIFIED_CUBE: &str = "OBJ6943049"; // Projection de la population
const STRATIFIED_INDICATOR: &str = "27968509"; // Projection de la population 2014-2044
const DIM_GENRE: &str = "OBJ6943079";
const DIM_AGE: &str = "OBJ6943089";

fn stratified_args(
    filters: Option<std::collections::BTreeMap<String, String>>,
) -> tn_ins_client::ObservationArgs {
    tn_ins_client::ObservationArgs {
        limit: None,
        offset: None,
        frequency: None,
        availability_only: None,
        cube: Some(STRATIFIED_CUBE.to_owned()),
        indicators: vec![STRATIFIED_INDICATOR.to_owned()],
        region: None,
        filters,
        from_year: Some("2014".to_owned()),
        to_year: Some("2016".to_owned()),
    }
}

/// An unconstrained dimension makes the answer a cross product, and it must say so.
///
/// Measured 2026-08-20: one indicator on this cube, three years, no other filters —
/// **1,782 observations**, split across `Genre` (3 elements), `Tranche d'âge` (18) and
/// `Régions` (31). Fifty-four figures share each year and differ only in coordinates that
/// are opaque numeric keys. A model reading the first figure for 2014 as *the* projected
/// population gets one age band of one sex in one region, with nothing marking it as such.
///
/// Asserted as relationships rather than against `1782`, because the portal's projections
/// are revised: what must hold is that the dimensions are named, that the caveat is
/// present, and that constraining them collapses the split.
#[tokio::test]
#[ignore = "reaches dataportal.ins.tn; run deliberately"]
async fn unconstrained_dimensions_are_named_rather_than_flattened_in_silence() {
    use rmcp::handler::server::wrapper::Parameters;

    let probe = InsClient::new().expect("client");
    if catalogue_or_skip(&probe).await.is_none() {
        return;
    }
    let server = tn_ins_client::InsMcpServer::new().expect("the server builds");

    let loose = server
        .get_ins_observations(Parameters(stratified_args(None)))
        .await
        .expect("observations")
        .0;

    let named: Vec<&str> = loose
        .data
        .stratified_by
        .iter()
        .map(|d| d.id.as_str())
        .collect();
    assert!(
        named.contains(&DIM_GENRE) && named.contains(&DIM_AGE),
        "the sex and age dimensions were not reported as splitting the answer: {named:?}"
    );
    assert!(
        loose
            .data
            .stratified_by
            .iter()
            .all(|d| !d.name.is_empty() && d.name != d.id),
        "the dimensions were named by id alone, which a model cannot act on: {:?}",
        loose.data.stratified_by
    );
    assert!(
        loose.caveats.iter().any(|c| matches!(
            c,
            tn_mcp_common::Caveat::PartialCoverage { detail } if detail.contains("filters")
        )),
        "no caveat told the caller the figures share periods: {:?}",
        loose.caveats
    );

    // TOOL-15's labels and paging, live (review DOCS-04). 1,782 values is more than one
    // page holds, so there is a next page, and it holds values this one did not; and the
    // region coordinate is named, from the cube's own dimension.
    let next = loose
        .data
        .next_offset
        .expect("1,782 values fit on one page; the paging was not reached");
    assert!(
        loose.data.series.series().iter().any(|line| line
            .coordinate_labels()
            .values()
            .any(|name| !name.is_empty())),
        "no series named any of its coordinates"
    );
    let mut args = stratified_args(None);
    args.offset = Some(next);
    let later = server
        .get_ins_observations(Parameters(args))
        .await
        .expect("the next page")
        .0;
    let first_page: std::collections::BTreeSet<String> = loose
        .data
        .series
        .series()
        .iter()
        .flat_map(|line| {
            line.points()
                .iter()
                .map(move |p| format!("{:?} {}", line.coordinates(), p.period))
        })
        .collect();
    assert!(
        later
            .data
            .series
            .series()
            .iter()
            .all(|line| line.points().iter().all(|p| {
                !first_page.contains(&format!("{:?} {}", line.coordinates(), p.period))
            })),
        "the second page repeated a value from the first"
    );

    // Constraining both collapses the split — which is what the caveat tells the caller
    // to do, so it has to work.
    let mut filters = std::collections::BTreeMap::new();
    filters.insert(DIM_GENRE.to_owned(), "27968519".to_owned());
    filters.insert(DIM_AGE.to_owned(), "27968549".to_owned());
    let tight = server
        .get_ins_observations(Parameters(stratified_args(Some(filters))))
        .await
        .expect("observations")
        .0;

    assert!(
        tight.data.count < loose.data.count,
        "constraining two dimensions did not narrow the result: {} vs {}",
        tight.data.count,
        loose.data.count
    );
    let still: Vec<&str> = tight
        .data
        .stratified_by
        .iter()
        .map(|d| d.id.as_str())
        .collect();
    assert!(
        !still.contains(&DIM_GENRE) && !still.contains(&DIM_AGE),
        "`filters` did not reach the request: {still:?}"
    );
}

/// An empty indicator list is a request for the whole cube, and must be refused.
///
/// The argument has been documented *"At least one"* since it was written and nothing
/// enforced it. `validate_against` cannot catch it — there is no bad dimension id to
/// object to, there are no dimensions at all — so the request went out unconstrained.
/// This is the 29 MB response that check exists to prevent, reached by the one input it
/// cannot see.
///
/// No network: the guard runs before anything is sent, which is the point.
#[tokio::test]
#[ignore = "reaches dataportal.ins.tn for the catalogue; run deliberately"]
async fn an_empty_indicator_list_is_refused_rather_than_fetching_the_whole_cube() {
    use rmcp::handler::server::wrapper::Parameters;

    let probe = InsClient::new().expect("client");
    if catalogue_or_skip(&probe).await.is_none() {
        return;
    }
    let server = tn_ins_client::InsMcpServer::new().expect("the server builds");
    let mut args = stratified_args(None);
    args.indicators = Vec::new();

    let Err(refused) = server.get_ins_observations(Parameters(args)).await else {
        panic!("an empty indicator list was sent to the portal");
    };
    assert!(
        refused.to_string().contains("at least one"),
        "refused for the wrong reason: {refused}"
    );
}
