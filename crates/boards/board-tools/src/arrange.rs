//! Sets components in lines, grids and circles.

use std::f64::consts::PI;

use allsmith_electronics_model::{Angle, Bounds, Length, Point};
use allsmith_electronics_state::BoardState;

use crate::{
    AlignTo, Along, Outcome, ToolError,
    part::{Part, parts},
    standing::{Stand, moved},
};

/// That is left between two courtyards when nobody asks for more, in nanometres (A780).
const AIR: i64 = 500_000;

/// The outermost component gives the line, or a locked one (A778). For middles it runs half-way between the two outermost.
pub fn align(state: &BoardState, names: &[String], to: AlignTo) -> Result<Outcome, ToolError> {
    let parts = parts(state, names, 2)?;
    let locked: Vec<_> = parts.iter().filter(|part| part.placed.is_locked).collect();
    let givers = if locked.is_empty() { parts.iter().collect() } else { locked };
    let given = || givers.iter().map(|part| to.place_of(part));
    let (least, most) = (given().min().unwrap_or_default(), given().max().unwrap_or_default());
    let line = match to {
        AlignTo::Left | AlignTo::Bottom => least,
        AlignTo::Right | AlignTo::Top => most,
        AlignTo::Column | AlignTo::Row => (least + most) / 2,
    };
    let wanted = parts.into_iter().map(|part| {
        let by = line - to.place_of(&part);
        let by = if to.is_upright() { Point::nm(by, 0) } else { Point::nm(0, by) };
        shifted(part, by)
    });
    Ok(moved(state, wanted))
}

impl AlignTo {
    /// Whether the line runs up and down.
    fn is_upright(self) -> bool {
        matches!(self, Self::Left | Self::Right | Self::Column)
    }

    /// Of what is to lie on the line, across it.
    fn place_of(self, part: &Part) -> i64 {
        match self {
            Self::Left => part.bounds().min.x,
            Self::Right => part.bounds().max.x,
            Self::Bottom => part.bounds().min.y,
            Self::Top => part.bounds().max.y,
            Self::Column => part.middle().x,
            Self::Row => part.middle().y,
        }
    }
}

/// A component on the way along which it is spread, in nanometres.
struct Span<'a> {
    part: Part<'a>,
    from: i64,
    width: i64,
}

/// Locked components stay, and the others are spread between them (A779).
pub fn spread(state: &BoardState, names: &[String], along: Along, gap: Option<Length>) -> Result<Outcome, ToolError> {
    if gap.is_some_and(|gap| gap < Length::ZERO) {
        return Err(ToolError::Invalid { field: "gap", reason: "has to be 0 or more" });
    }
    let parts = parts(state, names, if gap.is_some() { 2 } else { 3 })?;
    let mut spans: Vec<Span> = parts.into_iter().map(|part| Span::of(part, along)).collect();
    spans.sort_by_key(|span| 2 * span.from + span.width);
    let places = match gap {
        Some(gap) => one_after_the_other(&spans, gap.nm()),
        None => evenly(&spans),
    };
    let wanted = spans.into_iter().zip(places).map(|(span, place)| {
        let by = place - span.from;
        // From the top down, a way that gets longer leads to a lower place.
        let by = if along == Along::X { Point::nm(by, 0) } else { Point::nm(0, -by) };
        shifted(span.part, by)
    });
    Ok(moved(state, wanted))
}

impl<'a> Span<'a> {
    fn of(part: Part<'a>, along: Along) -> Self {
        let Bounds { min, max } = part.bounds();
        match along {
            Along::X => Self { part, from: min.x, width: max.x - min.x },
            Along::Y => Self { part, from: -max.y, width: max.y - min.y },
        }
    }

    fn to(&self) -> i64 {
        self.from + self.width
    }

    fn is_locked(&self) -> bool {
        self.part.placed.is_locked
    }
}

/// Where each of them begins when the gaps between two that stay are equal. The first and the last one stay.
fn evenly(spans: &[Span]) -> Vec<i64> {
    let mut places: Vec<i64> = spans.iter().map(|span| span.from).collect();
    let last = spans.len().saturating_sub(1);
    let staying: Vec<usize> =
        (0..spans.len()).filter(|index| [0, last].contains(index) || spans[*index].is_locked()).collect();
    for pair in staying.windows(2) {
        let (before, after) = (pair[0], pair[1]);
        let between = before + 1..after;
        let used: i64 = spans[between.clone()].iter().map(|span| span.width).sum();
        let (free, gaps) = (spans[after].from - spans[before].to() - used, between.len() as i64 + 1);
        let mut place = spans[before].to();
        for (index, number) in between.zip(1..) {
            places[index] = place + (free * number).div_euclid(gaps);
            place += spans[index].width;
        }
    }
    places
}

/// Where each of them begins when all gaps are this wide. The first one stays, or the first one that is locked.
fn one_after_the_other(spans: &[Span], gap: i64) -> Vec<i64> {
    let mut places: Vec<i64> = spans.iter().map(|span| span.from).collect();
    let staying = spans.iter().position(Span::is_locked).unwrap_or(0);
    for index in (0..staying).rev() {
        places[index] = places[index + 1] - gap - spans[index].width;
    }
    for index in staying + 1..spans.len() {
        if !spans[index].is_locked() {
            places[index] = places[index - 1] + spans[index - 1].width + gap;
        }
    }
    places
}

pub struct Grid {
    pub columns: u32,
    pub across: Option<Length>,
    pub down: Option<Length>,
    pub at: Option<Point>,
}

/// A locked component keeps its place in the order, so that the others stand as if it had come along.
pub fn grid(state: &BoardState, names: &[String], grid: &Grid) -> Result<Outcome, ToolError> {
    let parts = parts(state, names, 2)?;
    if grid.columns == 0 {
        return Err(ToolError::Invalid { field: "columns", reason: "has to be 1 or more" });
    }
    let step = |field, wanted: Option<Length>, side| match wanted {
        Some(step) if step <= Length::ZERO => Err(ToolError::Invalid { field, reason: "has to be more than 0" }),
        Some(step) => Ok(step.nm()),
        None => Ok(closest(&parts, side)),
    };
    let across = step("across", grid.across, Bounds::width)?;
    let down = step("down", grid.down, Bounds::height)?;
    let first = grid.at.unwrap_or_else(|| parts[0].middle());
    let wanted = parts.into_iter().zip(0..).map(|(part, index)| {
        let (row, column) = (index / i64::from(grid.columns), index % i64::from(grid.columns));
        let middle = first + Point::nm(column * across, -row * down);
        let angle = part.placed.angle;
        with_middle_at(part, middle, angle)
    });
    Ok(moved(state, wanted))
}

/// The largest courtyard, and some air (A780).
fn closest(parts: &[Part], side: fn(&Bounds) -> i64) -> i64 {
    parts.iter().map(|part| side(&part.bounds())).max().unwrap_or_default() + AIR
}

pub struct Circle {
    pub center: Option<Point>,
    pub radius: Option<Length>,
    pub start: Angle,
    pub clockwise: bool,
}

/// The first one keeps its angle, and with `turns` the others stand to the centre as it does. As in a grid, a locked
/// component keeps its place in the order.
pub fn circle(state: &BoardState, names: &[String], circle: &Circle, turns: bool) -> Result<Outcome, ToolError> {
    let parts = parts(state, names, 2)?;
    let radius = circle.radius.unwrap_or_else(|| smallest_radius(&parts));
    if radius <= Length::ZERO {
        return Err(ToolError::Invalid { field: "radius", reason: "has to be more than 0" });
    }
    let center = circle.center.unwrap_or_else(|| middle_of_all(&parts));
    let (count, first) = (parts.len() as f64, parts[0].placed.angle);
    let wanted = parts.into_iter().zip(0..).map(|(part, index)| {
        let way = Angle::try_from(360.0 * f64::from(index) / count).unwrap_or_default();
        let way = if circle.clockwise { -way } else { way };
        let [x, y] = (circle.start + way).direction().map(|along| (along * radius.nm() as f64).round() as i64);
        let angle = if turns { first + way } else { part.placed.angle };
        with_middle_at(part, center + Point::nm(x, y), angle)
    });
    Ok(moved(state, wanted))
}

/// However they turn, no two that stand beside each other come nearer than that (A907).
fn smallest_radius(parts: &[Part]) -> Length {
    let diagonal = |part: &Part| {
        let Bounds { min, max } = part.own_bounds();
        min.distance(max)
    };
    let largest = parts.iter().map(diagonal).fold(0.0, f64::max) + AIR as f64;
    Length::from_nm((largest / (2.0 * (PI / parts.len() as f64).sin())).ceil() as i64)
}

/// Of components that stand on a circle already it is the centre of that.
fn middle_of_all(parts: &[Part]) -> Point {
    let count = parts.len() as f64;
    let mean = |along: fn(Point) -> i64| {
        let sum: f64 = parts.iter().map(|part| along(part.middle()) as f64).sum();
        (sum / count).round() as i64
    };
    Point::nm(mean(|point| point.x), mean(|point| point.y))
}

fn shifted(part: Part, by: Point) -> (Part, Stand) {
    let stand = Stand { at: part.placed.at + by, angle: part.placed.angle };
    (part, stand)
}

fn with_middle_at(part: Part, middle: Point, angle: Angle) -> (Part, Stand) {
    let stand = Stand { at: part.with_middle_at(middle, angle), angle };
    (part, stand)
}
