//! Shapes that are drawn as a whole.

use std::f64::consts::PI;

use allsmith_doc_model::{ConstraintRule, EntityId, Point2, limits::MAX_LENGTH_MM};
use allsmith_sketch_outline::SAME_POINT;

use crate::{
    SketchPlace, ToolError,
    draft::Draft,
    error::invalid,
    plane::{distance, left_of, moved, towards, unit, way},
};

const SIDES: std::ops::RangeInclusive<u32> = 3..=50;

pub fn length(field: &'static str, value: f64) -> Result<(), ToolError> {
    if (SAME_POINT..=MAX_LENGTH_MM).contains(&value) {
        return Ok(());
    }
    Err(invalid(field, format!("has to be above 0 and at most {MAX_LENGTH_MM} mm")))
}

/// The point to go around, and where it is.
fn center(draft: &mut Draft, field: &'static str, place: SketchPlace) -> Result<(EntityId, Point2), ToolError> {
    match place {
        SketchPlace::Point(point) => {
            let at = draft.at(point).ok_or_else(|| invalid(field, "has to be a point of this sketch"))?;
            Ok((point, at))
        }
        SketchPlace::At(at) if at.iter().all(|value| value.abs() <= MAX_LENGTH_MM) => Ok((draft.point(at), at)),
        SketchPlace::At(_) => Err(invalid(field, format!("has to lie within {MAX_LENGTH_MM} mm of the origin"))),
    }
}

pub fn slot(
    draft: &mut Draft,
    from: SketchPlace,
    to: SketchPlace,
    width: f64,
    construction: bool,
) -> Result<(), ToolError> {
    let is_held = [from, to].iter().all(|end| matches!(end, SketchPlace::Point(_)));
    let (first, from) = center(draft, "from", from)?;
    let (last, to) = center(draft, "to", to)?;
    length("width", width)?;
    let apart = distance(from, to);
    if apart < SAME_POINT {
        return Err(invalid("to", "has to be another place than `from`"));
    }
    let to_left = left_of(unit(way(from, to)));
    let half = width / 2.0;
    let [right_first, right_last, left_last, left_first] =
        [(from, -half), (to, -half), (to, half), (from, half)].map(|(at, by)| draft.point(moved(at, to_left, by)));
    let right = draft.line(right_first, right_last);
    let around_last = draft.arc(last, right_last, left_last);
    let left = draft.line(left_last, left_first);
    let around_first = draft.arc(first, left_first, right_first);
    for (line, arc) in [(right, around_first), (right, around_last), (left, around_first), (left, around_last)] {
        draft.rule(ConstraintRule::Tangent { a: line, b: arc });
    }
    draft.rule(ConstraintRule::Equal { a: around_first, b: around_last });
    // Two points that were there say themselves how long it is and which way it lies.
    if !is_held {
        draft.rule(ConstraintRule::Distance { a: first, b: last, value: apart });
        draft.keep_level(right);
    }
    draft.rule(ConstraintRule::Distance { a: right_first, b: left, value: width });
    if construction {
        [right, around_last, left, around_first].into_iter().for_each(|curve| draft.set_construction(curve));
    }
    Ok(())
}

/// Corners on a circle with sides of equal length can only be regular. Sides that touch a circle inside could also
/// make a rhombus.
pub fn polygon(
    draft: &mut Draft,
    around: SketchPlace,
    sides: u32,
    across: f64,
    angle: f64,
    construction: bool,
) -> Result<(), ToolError> {
    let (middle, at) = center(draft, "center", around)?;
    length("across", across)?;
    if !SIDES.contains(&sides) {
        return Err(invalid("sides", format!("has to be from {} to {}", SIDES.start(), SIDES.end())));
    }
    if angle.is_nan() || angle.abs() > 360.0 {
        return Err(invalid("angle", "has to be from -360 to 360 degrees"));
    }
    let (inner, step) = (across / 2.0, 360.0 / f64::from(sides));
    let outer = inner / (PI / f64::from(sides)).cos();
    let circle = draft.guide(middle, outer);
    let corner = |index: u32| moved(at, towards(angle + step * (f64::from(index) - 0.5)), outer);
    let corners: Vec<_> = (0..sides).map(|index| draft.point(corner(index))).collect();
    let next = corners.iter().cycle().skip(1);
    let lines: Vec<_> = corners.iter().zip(next).map(|(start, end)| draft.line(*start, *end)).collect();
    for point in &corners {
        draft.rule(ConstraintRule::PointOn { point: *point, curve: circle });
    }
    for line in &lines[1..] {
        draft.rule(ConstraintRule::Equal { a: lines[0], b: *line });
    }
    lines.iter().any(|line| draft.keep_level(*line));
    // Only an even number of sides has one opposite of each.
    let size = match sides % 2 {
        0 => ConstraintRule::Distance { a: corners[0], b: lines[lines.len() / 2], value: across },
        _ => ConstraintRule::Distance { a: middle, b: lines[0], value: inner },
    };
    draft.rule(size);
    if construction {
        lines.iter().for_each(|line| draft.set_construction(*line));
    }
    Ok(())
}
