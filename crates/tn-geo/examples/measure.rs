//! Times the two scans the geographic answers rest on, to decide whether either needs an index.
//!
//! ```sh
//! cargo run --release -p tn-geo --example measure
//! ```
//!
//! No network and no clock in the results but the one that times them: the points are drawn with
//! a fixed seed and the areas are the recorded delegations. The published figures and what was
//! decided from them are in `docs/04-ops-reference/PERFORMANCE.md`.

use std::hint::black_box;
use std::time::{Duration, Instant};

use tn_geo::containing::areas;
use tn_geo::nearby::within;
use tn_geo::{Coordinate, Degrees, TUNISIA};

/// As many places as the largest layer a tool reads today, ten times and a hundred times that.
const SIZES: [usize; 3] = [12_000, 120_000, 1_200_000];
const SEARCHES: usize = 101;
const LOOKUPS: usize = 20_001;

fn main() {
    let mut seed = 20_270_101_u64;
    let mut draw = |low: f64, high: f64| {
        // SplitMix64, as in `tests/invariants.rs`.
        seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        #[allow(clippy::cast_precision_loss)]
        let unit = (z >> 11) as f64 / (1_u64 << 53) as f64;
        unit.mul_add(high - low, low)
    };
    let ((south, north), (west, east)) = (TUNISIA.latitudes(), TUNISIA.longitudes());
    let mut point = || {
        Coordinate::new(Degrees {
            latitude: draw(south, north),
            longitude: draw(west, east),
        })
    };

    println!("| Work | Size | Median | 99th percentile |\n|---|--:|--:|--:|");
    for size in SIZES {
        let places: Vec<Coordinate> = std::iter::repeat_with(&mut point)
            .take(size)
            .flatten()
            .collect();
        let times = (0..SEARCHES)
            .filter_map(|_| point().ok())
            .map(|centre| {
                let start = Instant::now();
                let found = within(
                    centre,
                    25.0,
                    places.iter().enumerate(),
                    |item| *item.1,
                    |item| item.0,
                );
                black_box(found.len());
                start.elapsed()
            })
            .collect();
        row("places within 25 km of a point", size, times);
    }
    let Some(areas) = areas() else {
        println!("the recorded areas do not read");
        return;
    };
    let times = (0..LOOKUPS)
        .filter_map(|_| point().ok())
        .map(|at| {
            let start = Instant::now();
            black_box(areas.containing(at));
            start.elapsed()
        })
        .collect();
    row(
        "the delegations at a point, or the nearest one",
        areas.units().count(),
        times,
    );
}

fn row(work: &str, size: usize, mut times: Vec<Duration>) {
    times.sort_unstable();
    let at = |share: usize| times.get(times.len() * share / 100).copied();
    if let (Some(median), Some(high)) = (at(50), at(99)) {
        println!("| {work} | {size} | {median:.2?} | {high:.2?} |");
    }
}
