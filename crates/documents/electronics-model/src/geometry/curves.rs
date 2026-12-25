//! The one rule for how finely curves are cut into straight pieces.

use std::f64::consts::FRAC_PI_4;

/// How far straight pieces may stray from the curve they stand for, in nanometres (A126).
pub const MAX_DEVIATION: f64 = 5_000.0;

/// The largest turn of a circle that a straight piece with both ends on it may stand for. In the unit of `radius`.
pub fn turn_inside(radius: f64, deviation: f64) -> f64 {
    if radius <= deviation { FRAC_PI_4 } else { 2.0 * (1.0 - deviation / radius).acos() }
}

/// The same for a piece that touches the circle in its middle, so that nothing round lies outside of the pieces.
pub fn turn_outside(radius: f64, deviation: f64) -> f64 {
    2.0 * (radius / (radius + deviation)).acos()
}
