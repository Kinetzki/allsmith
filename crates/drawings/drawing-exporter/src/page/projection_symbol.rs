use std::f64::consts::TAU;

use allsmith_doc_model::{Point2, ProjectionAngle};

use super::{Layer, Page};

const SMALL_RADIUS: f64 = 1.75;
const LARGE_RADIUS: f64 = 3.5;
const CONE_LENGTH: f64 = 7.0;
/// From the symbol's middle to the middles of the cone and of its round view.
const SPREAD: f64 = 5.5;

/// The ISO 5456 sign: a cone cut off on the left, and the view of that narrow end.
///
/// First angle puts a view from the left on the right, and third angle leaves it on the left.
pub fn draw(page: &mut Page, [x, y]: Point2, size: f64, angle: ProjectionAngle) {
    let (cone, end_view) = match angle {
        ProjectionAngle::First => (x - SPREAD * size, x + SPREAD * size),
        ProjectionAngle::Third => (x + SPREAD * size, x - SPREAD * size),
    };
    let (narrow, wide) = (cone - CONE_LENGTH / 2.0 * size, cone + CONE_LENGTH / 2.0 * size);
    let (small, large) = (SMALL_RADIUS * size, LARGE_RADIUS * size);
    page.outline(Layer::TitleBlock, [[narrow, y - small], [wide, y - large], [wide, y + large], [narrow, y + small]]);
    for radius in [small, large] {
        let point = |step: u32| {
            let (sin, cos) = (TAU * f64::from(step) / 48.0).sin_cos();
            [end_view + radius * cos, y + radius * sin]
        };
        page.outline(Layer::TitleBlock, (0..48).map(point).collect::<Vec<_>>());
    }
}
