use glam::DVec2;

use super::{
    Annotation, EXTENSION_GAP, EXTENSION_OVERSHOOT, TINY,
    leader::{direction, leaders},
    span::{Gap, Span},
    text_box::TextBox,
};

/// One end of a straight dimension on paper.
pub struct End {
    pub foot: DVec2,
    /// Points of the measured shape. An extension line starts at the nearest one.
    pub reach: Vec<DVec2>,
}

/// A dimension line through the text, parallel to the measured distance.
pub fn between(from: &End, to: &End, text: &TextBox) -> Annotation {
    let Some(along) = direction(from.foot, to.foot) else { return leaders(text, &[from.foot]) };
    let across = along.perp();
    let length = from.foot.distance(to.foot);
    let mut level = (text.centre - from.foot).dot(across);
    let mut gap = Some(Gap::around((text.centre - from.foot).dot(along), text.reach(along)));
    if gap.is_some_and(|gap| gap.collides(length)) {
        level -= level.signum() * (text.reach(across) + EXTENSION_OVERSHOOT);
        gap = None;
    }

    let mut annotation = Annotation::default();
    for end in [from, to] {
        annotation.lines.extend(extension_line(end, along, across, level - (end.foot - from.foot).dot(across)));
    }
    let at = |position: f64| from.foot + along * position + across * level;
    Span::new(length, gap).draw(at, f64::INFINITY, &mut annotation);
    annotation
}

/// Runs from the shape to just past the dimension line, which passes `level` beyond the foot.
/// There is none when the dimension line crosses the shape itself.
fn extension_line(end: &End, along: DVec2, across: DVec2, level: f64) -> Option<[DVec2; 2]> {
    let square_to_foot = end.reach.iter().map(|point| *point - end.foot).filter(|p| p.dot(along).abs() < 10.0 * TINY);
    let (low, high) = square_to_foot
        .map(|point| point.dot(across))
        .fold(None, |range: Option<(f64, f64)>, at| {
            Some(range.map_or((at, at), |(low, high)| (low.min(at), high.max(at))))
        })
        .unwrap_or((0.0, 0.0));
    let point = |at: f64| end.foot + across * at;
    if level > high + TINY {
        Some([point((high + EXTENSION_GAP).min(level)), point(level + EXTENSION_OVERSHOOT)])
    } else if level < low - TINY {
        Some([point((low - EXTENSION_GAP).max(level)), point(level - EXTENSION_OVERSHOOT)])
    } else {
        None
    }
}
