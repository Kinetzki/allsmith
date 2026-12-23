use std::f64::consts::{PI, TAU};

use glam::DVec2;

use super::{
    Annotation, EXTENSION_GAP, EXTENSION_OVERSHOOT, PaperView, TINY,
    leader::leaders,
    span::{Gap, Span},
    text_box::TextBox,
};
use crate::measure::Corner;

const SMALLEST_RADIUS: f64 = 6.0;
/// Longest straight piece of the drawn arc, in radians.
const FACET: f64 = 3.0 * PI / 180.0;

/// One side of the angle as a ray on paper.
struct Ray {
    along: DVec2,
    /// Distances from the apex between which the shape itself is drawn.
    near: f64,
    far: f64,
}

/// An arc through the text, centred where the two sides meet on paper.
pub fn around(corner: &Corner, view: &PaperView, text: &TextBox) -> Annotation {
    let fallback = || leaders(text, &view.points(&corner.points));
    let Some(arms) = &corner.arms else { return fallback() };
    let [a, b] = arms.each_ref().map(|arm| (view.point(arm.apex), view.vector(arm.along)));
    let Some(apex) = crossing(a, b) else { return fallback() };
    let [first, second] = arms.each_ref().map(|arm| {
        let along = view.vector(arm.along).normalize();
        let distances = view.points(&arm.reach).into_iter().map(|point| (point - apex).dot(along));
        let (near, far) = distances.fold((f64::INFINITY, 0.0), |(near, far), at| (at.min(near), at.max(far)));
        Ray { along, near: near.max(0.0), far }
    });

    let radius = apex.distance(text.centre).max(SMALLEST_RADIUS);
    let start = first.along.to_angle();
    let sweep = first.along.angle_to(second.along);
    let turn = sweep.signum();
    let opening = sweep.abs();
    let text_angle = ((text.centre - apex).normalize_or(first.along).to_angle() - start) * turn;
    let outside = (TAU - opening) / 2.0;
    let text_turn = (text_angle + outside).rem_euclid(TAU) - outside;

    let mut annotation = Annotation::default();
    for ray in [first, second] {
        annotation.lines.extend(extension_line(&ray, radius).map(|line| line.map(|at| apex + ray.along * at)));
    }
    let tangent = DVec2::from_angle(start + turn * text_turn).perp();
    let gap = Gap::around(text_turn * radius, text.reach(tangent));
    let at = |position: f64| apex + DVec2::from_angle(start + turn * position / radius) * radius;
    Span::new(opening * radius, Some(gap)).draw(at, FACET * radius, &mut annotation);
    annotation
}

/// Where two lines, each a point and a direction, cross on paper. `None` when they are parallel
/// or a line is seen end-on.
fn crossing((p, d): (DVec2, DVec2), (q, e): (DVec2, DVec2)) -> Option<DVec2> {
    let (d, e) = (d.try_normalize()?, e.try_normalize()?);
    let sine = d.perp_dot(e);
    (sine.abs() > TINY).then(|| p + d * ((q - p).perp_dot(e) / sine))
}

fn extension_line(ray: &Ray, radius: f64) -> Option<[f64; 2]> {
    if radius > ray.far + TINY {
        Some([(ray.far + EXTENSION_GAP).min(radius), radius + EXTENSION_OVERSHOOT])
    } else if radius < ray.near - TINY {
        Some([(ray.near - EXTENSION_GAP).max(radius), radius - EXTENSION_OVERSHOOT])
    } else {
        None
    }
}
