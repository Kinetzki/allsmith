//! Checks on single values of pages and boards.

use allsmith_doc_checks::{Check, DocError, Within, ensure, invalid, text};

use super::tangle::not_tangled;
use crate::{
    Length, NetName, Patch, Point, Shape, Size, TextPlace, TextStyle,
    limits::{MAX_CORNERS, MAX_DISTANCE, MAX_PAGE, MAX_RULE},
};

/// KiCad derives names of nets from those of pins, and some are long.
const MAX_NET_CHARS: usize = 1000;

pub(crate) fn at_most(what: &'static str, count: usize, limit: usize) -> Check {
    if count <= limit { Ok(()) } else { Err(DocError::LimitReached { what, limit }) }
}

pub(super) fn place(field: &str, point: Point) -> Check {
    near_origin(field, point, MAX_DISTANCE)
}

pub(super) fn page_place(field: &str, point: Point) -> Check {
    near_origin(field, point, MAX_PAGE)
}

fn near_origin(field: &str, point: Point, limit: Length) -> Check {
    if point.x.abs() <= limit.nm() && point.y.abs() <= limit.nm() {
        return Ok(());
    }
    Err(invalid(field, format!("must be within {} mm of the origin", limit.mm())))
}

pub(super) fn length(field: &str, value: Length) -> Check {
    positive(field, value, MAX_DISTANCE)
}

fn positive(field: &str, value: Length, limit: Length) -> Check {
    if value > Length::ZERO && value <= limit {
        return Ok(());
    }
    Err(invalid(field, format!("must be above 0 and at most {} mm", limit.mm())))
}

fn zero_or_more(field: &str, value: Length, limit: Length) -> Check {
    if value >= Length::ZERO && value <= limit {
        return Ok(());
    }
    Err(invalid(field, format!("must be from 0 to {} mm", limit.mm())))
}

/// A length that may be zero.
pub(super) fn width(field: &str, value: Length) -> Check {
    zero_or_more(field, value, MAX_DISTANCE)
}

/// What a rule asks for, which may be nothing.
pub(super) fn rule(field: &str, value: Length) -> Check {
    zero_or_more(field, value, MAX_RULE)
}

/// The width of what a net class draws.
pub(super) fn rule_size(field: &str, value: Length) -> Check {
    positive(field, value, MAX_RULE)
}

pub(super) fn size(field: &str, value: Size) -> Check {
    length(field, value.width)?;
    length(field, value.height)
}

pub(super) fn page_size(field: &str, value: Size) -> Check {
    positive(field, value.width, MAX_PAGE)?;
    positive(field, value.height, MAX_PAGE)
}

pub(super) fn margin(field: &str, value: Length) -> Check {
    let limit = MAX_DISTANCE.mm();
    if value.nm().abs() <= MAX_DISTANCE.nm() {
        return Ok(());
    }
    Err(invalid(field, format!("must be from -{limit} to {limit} mm")))
}

pub(crate) fn net(field: &str, net: &NetName) -> Check {
    let name = net.as_str();
    ensure(!name.trim().is_empty(), field, "must not be empty")?;
    ensure(!name.chars().any(char::is_control), field, "must not contain control characters")?;
    if name.chars().count() > MAX_NET_CHARS {
        return Err(invalid(field, format!("must be at most {MAX_NET_CHARS} characters")));
    }
    Ok(())
}

fn corners(field: &str, points: &[Point], at_least: usize) -> Check {
    if points.len() < at_least {
        return Err(invalid(field, format!("needs at least {at_least} points")));
    }
    at_most("points in one shape", points.len(), MAX_CORNERS)?;
    points.iter().try_for_each(|point| place(field, *point))
}

pub(super) fn polygon(field: &str, points: &[Point]) -> Check {
    corners(field, points, 3)?;
    not_tangled(field, points)
}

pub(super) fn shape(shape: &Shape) -> Check {
    match shape {
        Shape::Lines { points } => corners("points", points, 2),
        Shape::Polygon { points } => polygon("points", points),
        Shape::Rectangle { from, to } => {
            place("from", *from)?;
            place("to", *to)
        }
        Shape::Circle { center, radius } => {
            place("center", *center)?;
            length("radius", *radius)
        }
        Shape::Arc { start, middle, end } => {
            place("start", *start)?;
            place("middle", *middle)?;
            place("end", *end)
        }
        Shape::Curve { points } => corners("points", points, 4),
    }
}

pub(super) fn text_place(text: &TextPlace) -> Check {
    place("at", text.at)?;
    text_style(&text.style).within("style")
}

pub(super) fn page_text_place(text: &TextPlace) -> Check {
    page_place("at", text.at)?;
    text_style(&text.style).within("style")
}

fn text_style(style: &TextStyle) -> Check {
    size("size", style.size)?;
    width("pen", style.pen)
}

pub(super) fn placed_text(words: &str, place: &TextPlace) -> Check {
    text("text", words)?;
    text_place(place).within("place")
}

/// Whether a polygon of these corners has a surface at all.
pub(super) fn has_surface(points: &[Point]) -> bool {
    let twice: i128 = Patch::polygon(points.to_vec())
        .core
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y))
        .sum();
    twice != 0
}
