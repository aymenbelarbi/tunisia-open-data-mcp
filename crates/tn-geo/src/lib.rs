//! Geography of Tunisia, without a network, a disk or a protocol.
//!
//! What a coordinate is, what counts as inside Tunisia, how far apart two points are, which
//! area contains a point, and the recorded reference data those questions need. The tools that
//! answer them are in `tn-geo-server`; the place tools of the portals use the same functions,
//! so that one distance and one extent hold in every program (ADR-0033).
//!
//! Nothing here panics on any input, and no message or `Debug` form written for a log holds a
//! coordinate.

pub mod area;
pub mod catalog;
pub mod compare;
pub mod confidence;
pub mod containing;
pub mod coordinate;
pub mod day;
pub mod distance;
pub mod divisions;
pub mod extent;
pub mod indicator;
pub mod nearby;
pub mod normalise;
pub mod pack;
pub mod period;
pub mod projection;
pub mod reading;
pub mod recorded;
pub mod route;
pub mod shape;
pub mod shared;

pub use area::{Area, AreaError, Corner, Position};
pub use coordinate::{Coordinate, CoordinateError, Degrees};
pub use extent::{Extent, TUNISIA};
pub use shape::Shape;
