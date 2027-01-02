//! Areas built from untrusted input (#709): a pack read from text, and rings built from numbers.
//!
//! What must hold: an area that is accepted answers every question without a panic, and a point
//! inside it is inside its box.
#![no_main]

use tn_geo::area::Position;
use tn_geo::{Area, Coordinate, Corner, Degrees};

fn ask(area: &Area, data: &[u8]) {
    for four in data.chunks_exact(4).take(16) {
        let north = f64::from(i16::from_le_bytes([four[0], four[1]])) / 364.0;
        let east = f64::from(i16::from_le_bytes([four[2], four[3]])) / 182.0;
        let Ok(point) = Coordinate::new(Degrees {
            latitude: north,
            longitude: east,
        }) else {
            continue;
        };
        let position = area.position_of(point);
        let metres = area.metres_to_border(point);
        assert!(metres >= 0.0, "{metres}");
        if position == Position::Inside {
            // A metre, because the point is rounded to a whole microdegree for the test.
            assert!(area.may_be_within(point, 1.0), "{point:?}");
        }
    }
}

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    tn_fuzz::contained(|| {
        let text = String::from_utf8_lossy(data);
        if let Ok(units) = tn_geo::pack::read(&text) {
            for unit in units.iter().take(8) {
                ask(&unit.area, data);
            }
        }
        // Eight bytes a corner; a corner at the extreme value starts a new ring.
        let mut rings: Vec<Vec<Corner>> = vec![Vec::new()];
        for eight in data.chunks_exact(8) {
            let north = i32::from_le_bytes([eight[0], eight[1], eight[2], eight[3]]);
            let east = i32::from_le_bytes([eight[4], eight[5], eight[6], eight[7]]);
            if north == i32::MIN {
                rings.push(Vec::new());
            } else if let Some(ring) = rings.last_mut() {
                ring.push(Corner {
                    latitude: north,
                    longitude: east,
                });
            }
        }
        if let Ok(area) = Area::new(rings) {
            ask(&area, data);
        }
    });
});
