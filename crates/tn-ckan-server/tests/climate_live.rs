//! The climate tools, end to end against the live agriculture portal.
//!
//! # The test that would have caught #40 on day one
//!
//! The first version of these tools baked a twelve-name measurement vocabulary
//! into a constant, taken from one station's first 500 rows. Unit tests passed,
//! a survey existed, and the tool still refused fifteen measurements the portal
//! records — and, worse, silently returned an empty success for a sixteenth,
//! because accent-folding mapped `Température` onto `HC Air temperature` at
//! stations that record only the former.
//!
//! Neither the unit tests nor the survey could catch that. The unit tests
//! agreed with the constant because both came from the same sample. The survey
//! recorded *schemas*, and the schema was never wrong — every station really
//! does use the same five columns. The bug was in the **values**, and only
//! calling the tool against every station finds it.
//!
//! So the assertion here is deliberately the whole corpus, not a sample:
//! **every measurement the portal reports, at every station, must be one the
//! tool resolves to itself.** A sample would have missed the French-labelled
//! family entirely — it is 8 stations out of 17.
//!
//! # If this skips, it is the network, not the portal
//!
//! Behind a TLS-intercepting proxy whose CA carries name constraints, rustls
//! refuses `catalog.agridata.tn` and every test here skips with a message.
//! OpenSSL does not enforce those constraints, so `curl` reaches the same host
//! — which is what `scripts/survey-portal.sh agridata` exists for. A skip is
//! therefore **not** evidence the tools work; run this from an ordinary network
//! before believing it.
//!
//! ```sh
//! cargo test -p tn-ckan-server --features live-tests --test climate_live -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout
)]

use std::collections::{BTreeMap, BTreeSet};
use tn_ckan_server::{ObservationArgs, PortalId, StationArgs};

mod common;

fn observation_args(station: &str, measurement: Option<&str>) -> ObservationArgs {
    ObservationArgs {
        offset: None,
        station: station.to_owned(),
        measurement: measurement.map(str::to_owned),
        from: None,
        to: None,
        limit: Some(20),
    }
}

/// Every station's vocabulary, printed and unioned.
///
/// The numbers this reports are the ones the documentation quotes. Re-run it
/// rather than trusting the prose.
#[tokio::test]
#[ignore = "hits the live agriculture portal, one request per station"]
async fn every_measurement_the_portal_reports_is_one_the_tool_accepts() {
    let Some(client) = common::client(PortalId::Agridata).await else {
        return;
    };

    let envelope = tn_ckan_server::list_climate_stations(
        &client,
        &tn_ckan_server::fan_out_cache(),
        &StationArgs::default(),
    )
    .await
    .expect("list stations");
    let stations = &envelope.data.stations;

    println!("{} stations listed\n", envelope.data.matched);

    let mut corpus: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut silent = Vec::new();

    for station in stations {
        println!(
            "  {:<58} {:>2} measurements",
            station.name.chars().take(58).collect::<String>(),
            station.measurements.len()
        );
        if station.measurements.is_empty() {
            silent.push(station.name.clone());
            continue;
        }
        for measurement in &station.measurements {
            corpus
                .entry(measurement.name.clone())
                .or_default()
                .extend(measurement.units.iter().cloned());
        }
    }

    let counts: Vec<usize> = stations.iter().map(|s| s.measurements.len()).collect();
    println!(
        "\n=== {} distinct measurements across the corpus",
        corpus.len()
    );
    println!(
        "=== per station: {} to {}",
        counts
            .iter()
            .filter(|c| **c > 0)
            .min()
            .copied()
            .unwrap_or(0),
        counts.iter().max().copied().unwrap_or(0)
    );
    for (name, units) in &corpus {
        let flag = if units.len() > 1 {
            "  <-- UNITS DISAGREE"
        } else {
            ""
        };
        println!(
            "  {:<34} {}{flag}",
            name,
            units.iter().cloned().collect::<Vec<_>>().join(", ")
        );
    }
    if !silent.is_empty() {
        println!(
            "\n{} stations reported no vocabulary: {silent:?}",
            silent.len()
        );
    }

    // The measurement has to have happened before its result means anything —
    // the same guard `pdf_survey` needed, for the same reason.
    assert!(
        corpus.len() >= 10,
        "only {} measurements found across {} stations; the portal is not answering \
         well enough for this assertion to mean anything",
        corpus.len(),
        stations.len()
    );

    // The heart of it. Every name the portal reports must resolve — through the
    // real tool, against the station that reports it — to that same name.
    // Ambiguity and refusal both fail here.
    for station in stations {
        for measurement in &station.measurements {
            let result = tn_ckan_server::climate_observations(
                &client,
                &observation_args(&station.name, Some(&measurement.name)),
            )
            .await;

            let envelope = result.unwrap_or_else(|e| {
                panic!(
                    "station `{}` reports `{}`, and asking for it failed: {e}",
                    station.name, measurement.name
                )
            });

            // A name the station itself listed must not come back empty. That
            // is precisely the shape the old bug produced.
            assert!(
                envelope.data.matched > 0,
                "station `{}` lists `{}` in its own vocabulary but returned no observations \
                 for it — this is the #40 failure mode",
                station.name,
                measurement.name
            );
            for observation in &envelope.data.observations {
                assert_eq!(
                    observation.measurement, measurement.name,
                    "asked station `{}` for `{}` and got `{}`",
                    station.name, measurement.name, observation.measurement
                );
            }
        }
    }
}

/// The exact pair that failed: two names for temperature, no station with both.
#[tokio::test]
#[ignore = "hits the live agriculture portal"]
async fn both_temperature_families_return_their_own_data() {
    let Some(client) = common::client(PortalId::Agridata).await else {
        return;
    };

    let envelope = tn_ckan_server::list_climate_stations(
        &client,
        &tn_ckan_server::fan_out_cache(),
        &StationArgs::default(),
    )
    .await
    .expect("list stations");

    for wanted in ["Température", "HC Air temperature"] {
        let Some(station) = envelope
            .data
            .stations
            .iter()
            .find(|s| s.measurements.iter().any(|m| m.name == wanted))
        else {
            println!("no station currently reports `{wanted}`; skipping");
            continue;
        };

        let observations = tn_ckan_server::climate_observations(
            &client,
            &observation_args(&station.name, Some(wanted)),
        )
        .await
        .expect("observations");

        println!(
            "{:<58} {wanted}: {} readings",
            station.name.chars().take(58).collect::<String>(),
            observations.data.matched
        );

        assert!(
            observations.data.matched > 0,
            "station `{}` reports `{wanted}` and returned nothing for it",
            station.name
        );
        assert_eq!(
            observations.data.measurements,
            vec![wanted.to_owned()],
            "asking for `{wanted}` returned a different measurement"
        );
    }
}

/// An unaccented, lowercase spelling must reach an accented name.
///
/// The second bug this file exists for: the fold used `to_ascii_lowercase`,
/// which leaves `É` untouched, so `Évapotranspiration Horaire` — recorded at
/// real stations — could not be reached by typing `evapotranspiration`.
#[tokio::test]
#[ignore = "hits the live agriculture portal"]
async fn an_unaccented_spelling_reaches_an_accented_measurement() {
    let Some(client) = common::client(PortalId::Agridata).await else {
        return;
    };

    let envelope = tn_ckan_server::list_climate_stations(
        &client,
        &tn_ckan_server::fan_out_cache(),
        &StationArgs::default(),
    )
    .await
    .expect("list stations");

    // Any measurement carrying an accent, whichever the portal happens to hold.
    let accented = envelope.data.stations.iter().find_map(|s| {
        s.measurements
            .iter()
            .find(|m| !m.name.is_ascii())
            .map(|m| (s.name.clone(), m.name.clone()))
    });
    let Some((station, measurement)) = accented else {
        println!("no station reports an accented measurement; skipping");
        return;
    };

    let unaccented: String = measurement
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'é' | 'è' | 'ê' => 'e',
            'à' | 'â' => 'a',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'ù' | 'û' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect();
    println!("{station}: `{measurement}` reached as `{unaccented}`");

    let observations = tn_ckan_server::climate_observations(
        &client,
        &observation_args(&station, Some(&unaccented)),
    )
    .await
    .expect("observations");
    assert!(
        observations.data.matched > 0,
        "`{unaccented}` did not reach `{measurement}` at station `{station}`"
    );
}

/// A name no station uses is an empty answer with an explanation, never an error.
#[tokio::test]
#[ignore = "hits the live agriculture portal"]
async fn an_unknown_measurement_is_an_empty_answer_not_a_refusal() {
    let Some(client) = common::client(PortalId::Agridata).await else {
        return;
    };

    let envelope = tn_ckan_server::list_climate_stations(
        &client,
        &tn_ckan_server::fan_out_cache(),
        &StationArgs::default(),
    )
    .await
    .expect("list stations");
    let Some(station) = envelope.data.stations.first() else {
        println!("no stations listed; skipping");
        return;
    };

    let result = tn_ckan_server::climate_observations(
        &client,
        &observation_args(&station.name, Some("Concentration de chlorophylle")),
    )
    .await;

    // The old code answered this with NotFound and the sentence "is not a
    // measurement these stations record", which was false for fifteen real
    // names. Not knowing a name is not grounds for a claim about the portal.
    let envelope = result.expect("an unknown measurement must not be an error");
    assert_eq!(envelope.data.matched, 0);
    assert!(
        !envelope.caveats.is_empty(),
        "an empty result for an unknown measurement must say why it is empty"
    );
    println!("caveats: {:?}", envelope.caveats);
}

/// Values are numbers, and every one belongs to the station that returned it.
#[tokio::test]
#[ignore = "hits the live agriculture portal"]
async fn readings_come_back_typed_and_within_their_station() {
    let Some(client) = common::client(PortalId::Agridata).await else {
        return;
    };

    let envelope = tn_ckan_server::list_climate_stations(
        &client,
        &tn_ckan_server::fan_out_cache(),
        &StationArgs::default(),
    )
    .await
    .expect("list stations");
    let Some(station) = envelope
        .data
        .stations
        .iter()
        .find(|s| !s.measurements.is_empty())
    else {
        println!("no station reported a vocabulary; skipping");
        return;
    };

    let observations =
        tn_ckan_server::climate_observations(&client, &observation_args(&station.name, None))
            .await
            .expect("observations");
    let found = &observations.data;

    println!(
        "{}: {} readings, {} unparseable, measurements {:?}",
        found.station, found.matched, found.unparseable_values, found.measurements
    );
    for observation in found.observations.iter().take(5) {
        println!(
            "  {}  {:<28} {:>10.3} {}",
            observation.observed_at,
            observation.measurement.chars().take(28).collect::<String>(),
            observation.value,
            observation.unit.as_deref().unwrap_or("(no unit)")
        );
    }

    assert!(
        found.matched > 0,
        "station `{}` returned nothing",
        found.station
    );
    // The citation names the station's own readings, not the portal's front
    // page (review CORR-03).
    assert!(
        observations
            .source
            .url
            .as_deref()
            .is_some_and(|url| url.contains("/api/3/action/datastore_search?resource_id=")),
        "readings were cited by {:?}, which does not name the station's resource",
        observations.source.url
    );
    for observation in &found.observations {
        assert!(
            observation.value.is_finite(),
            "a non-finite value reached the caller"
        );
        assert!(!observation.observed_at.trim().is_empty());
        // Anything returned must be something this station actually records.
        assert!(
            station
                .measurements
                .iter()
                .any(|m| m.name == observation.measurement),
            "station `{}` returned `{}`, which is not in its own vocabulary",
            found.station,
            observation.measurement
        );
    }
}
