use std::f64::consts::{FRAC_PI_4, PI, TAU};

use glam::{DMat2, DVec2};

use super::{
    Annotation, PaperView, TAIL, TINY,
    leader::{connect, direction, leaders},
    span::{Gap, Span},
    straight::{self, End},
    text_box::TextBox,
};
use crate::measure::Circle;

/// A circle as the view shows it: round, an ellipse, or a line when seen from the side.
pub struct PaperCircle {
    centre: DVec2,
    shape: Shape,
}

enum Shape {
    /// The point at angle `a` is `centre + axes * (cos a, sin a)`.
    Open { axes: DMat2, start: f64, sweep: f64, is_closed: bool },
    /// `half` leads from the centre to one end. `rims` are the centres of all coaxial circles.
    SideOn { half: DVec2, rims: Vec<DVec2> },
}

impl PaperCircle {
    pub fn new(circle: &Circle, view: &PaperView) -> Self {
        let centre = view.point(circle.centre);
        let radius = circle.radius * view.map.scale;
        let Some(plane) = circle.plane else {
            let axes = DMat2::from_diagonal(DVec2::splat(radius));
            return Self { centre, shape: Shape::Open { axes, start: 0.0, sweep: TAU, is_closed: true } };
        };
        let axes = DMat2::from_cols(view.vector(plane.x), view.vector(plane.y)) * circle.radius;
        let shape = if axes.determinant().abs() > TINY * radius * radius {
            Shape::Open { axes, start: plane.start, sweep: plane.sweep, is_closed: plane.is_closed() }
        } else {
            let axis = view.vector(plane.x.cross(plane.y));
            Shape::SideOn { half: axis.perp().normalize_or(DVec2::X) * radius, rims: view.points(&circle.rims) }
        };
        Self { centre, shape }
    }
}

pub fn radius(circle: &PaperCircle, text: &TextBox) -> Annotation {
    match circle.shape {
        Shape::SideOn { half, .. } => {
            let side = if (text.centre - circle.centre).dot(half) < 0.0 { -half } else { half };
            leaders(text, &[circle.centre + side])
        }
        Shape::Open { axes, start, sweep, .. } => leader(circle.centre, axes, start, sweep, text),
    }
}

pub fn diameter(circle: &PaperCircle, text: &TextBox) -> Annotation {
    match &circle.shape {
        Shape::SideOn { half, rims } => {
            let end =
                |half: DVec2| End { foot: circle.centre + half, reach: rims.iter().map(|rim| *rim + half).collect() };
            straight::between(&end(-*half), &end(*half), text)
        }
        Shape::Open { axes, start, sweep, is_closed } => {
            let tip = toward_text(circle.centre, *axes, text);
            if *is_closed && circle.centre.distance(text.centre) < tip.length() {
                chord(circle.centre, tip, text)
            } else {
                leader(circle.centre, *axes, *start, *sweep, text)
            }
        }
    }
}

/// An arrow from the text to a hole. From the side it ends on the hole's axis.
pub fn callout(circle: &PaperCircle, text: &TextBox) -> Annotation {
    match circle.shape {
        Shape::SideOn { .. } => leaders(text, &[circle.centre]),
        Shape::Open { axes, start, sweep, .. } => leader(circle.centre, axes, start, sweep, text),
    }
}

/// From the centre to the point of the full circle that lies in the text's direction.
fn toward_text(centre: DVec2, axes: DMat2, text: &TextBox) -> DVec2 {
    let on_circle = axes.inverse() * (text.centre - centre);
    axes * on_circle.try_normalize().unwrap_or(DVec2::from_angle(FRAC_PI_4))
}

/// A line across the whole circle, through its centre and the text inside it.
fn chord(centre: DVec2, tip: DVec2, text: &TextBox) -> Annotation {
    let along = tip.normalize_or(DVec2::X);
    let start = centre - tip;
    let gap = Gap::around((text.centre - start).dot(along), text.reach(along));
    let mut annotation = Annotation::default();
    Span::new(2.0 * tip.length(), Some(gap)).draw(|at| start + along * at, f64::INFINITY, &mut annotation);
    annotation
}

/// A line that points through the centre and ends with an arrow on the curve.
fn leader(centre: DVec2, axes: DMat2, start: f64, sweep: f64, text: &TextBox) -> Annotation {
    let mut annotation = Annotation::default();
    let is_centred = text.centre.distance(centre) < TINY;
    let angle = if is_centred {
        start + sweep.min(FRAC_PI_4 * 2.0) / 2.0
    } else {
        (axes.inverse() * (text.centre - centre)).to_angle()
    };
    let point = |angle: f64| centre + axes * DVec2::from_angle(angle);
    let past_start = |angle: f64| (angle - start).rem_euclid(TAU);

    if past_start(angle) <= sweep {
        let tip = point(angle);
        let outward = direction(centre, tip).unwrap_or(DVec2::X);
        let room = (tip - text.centre).dot(outward) - text.reach(outward);
        if room >= super::ARROW_LENGTH {
            let gap = Gap::around((text.centre - centre).dot(outward), text.reach(outward));
            if gap.start > 0.0 {
                annotation.lines.push([centre, centre + outward * gap.start]);
            }
            annotation.lines.push([centre + outward * gap.end, tip]);
            annotation.arrows.push([tip, outward]);
        } else if centre.distance(text.centre) < centre.distance(tip) {
            annotation.lines.push([tip, tip + outward * TAIL]);
            annotation.arrows.push([tip, -outward]);
        } else {
            connect(text, tip, &mut annotation);
            annotation.arrows.push([tip, -outward]);
        }
    } else if past_start(angle + PI) <= sweep {
        let tip = point(angle + PI);
        connect(text, tip, &mut annotation);
        annotation.arrows.push([tip, direction(centre, tip).unwrap_or(DVec2::X)]);
    } else {
        // The text is off to the side of an arc, so the leader bends to stay radial.
        let beyond_end = past_start(angle) - sweep;
        let before_start = TAU - past_start(angle);
        let tip = point(if beyond_end < before_start { start + sweep } else { start });
        let outward = direction(centre, tip).unwrap_or(DVec2::X);
        let elbow = tip + outward * TAIL;
        annotation.lines.push([tip, elbow]);
        connect(text, elbow, &mut annotation);
        annotation.arrows.push([tip, -outward]);
    }
    annotation
}
