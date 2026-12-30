//! Walks around what is drawn of a part.

mod lines;

use allsmith_doc_model::{EntityId, Point2};
use allsmith_electronics_model::{Bounds, Footprint, Layer, Pad, Patch, Point, Shape, Side};
use allsmith_sketch_outline::{Curve, Loop, Region, Segment, SegmentKind, range};
use lines::Line;
use uuid::Uuid;

/// Nobody draws a part with more lines than this.
const MAX_LINES: usize = 2_000;
/// What goes around at least this part of a drawing is the outline of the body.
const MOST: f64 = 0.5;
/// So is what goes around at least this part, if nothing but leads is drawn beside it.
const LEAST: f64 = 0.1;
/// Leads are narrower than this part of their body.
const LEAD: f64 = 0.5;
/// In nanometres. What has less width or depth than this is a line and not the outline of a part.
const NARROWEST: i64 = 10_000;
/// For a part of which nothing at all is drawn.
const NOTHING_DRAWN: Bounds = Bounds { min: Point::um(-500, -500), max: Point::um(500, 500) };
/// What differs by less than this lies in the same place, in millimetres.
const SAME: f64 = 1e-4;
/// How much the two legs of a corner that is cut off at 45° can differ, in millimetres.
const EVEN: f64 = 0.01;

/// The outline that is drawn for its body, otherwise that of its courtyard. Without either it is the rectangle around
/// what is drawn, or around its pads (A137).
pub fn of_part(footprint: &Footprint) -> Vec<Segment> {
    let drawings = [Layer::Body(Side::Front), Layer::Courtyard(Side::Front)].map(|layer| {
        let on_layer = footprint.drawings.iter().filter(|drawing| drawing.layer == layer);
        Drawing::of(on_layer.map(|drawing| &drawing.shape))
    });
    drawings.iter().find_map(Drawing::outline).unwrap_or_else(|| {
        let pads = || Bounds::around(&footprint.pads.iter().flat_map(Pad::patches).collect::<Vec<Patch>>());
        let around = drawings.iter().find_map(|drawing| drawing.bounds);
        rectangle(around.or_else(|| pads().filter(is_area)).unwrap_or(NOTHING_DRAWN))
    })
}

/// KiCad marks the first pin by cutting off a corner of the body at 45°. This is the outline with that corner, and where it
/// is. `None` if no corner is cut like that, or if another side is slanted as well.
pub fn without_mark(outline: &[Segment]) -> Option<(Vec<Segment>, Point2)> {
    let way = |line: &Segment| [0, 1].map(|axis| line.end[axis] - line.start[axis]);
    let is_slanted = |line: &Segment| line.kind == SegmentKind::Line && way(line).iter().all(|way| way.abs() > SAME);
    let is_upright = |line: &Segment| line.kind == SegmentKind::Line && !is_slanted(line);
    let turns_left = |(line, next)| {
        let ([x, y], [next_x, next_y]) = (way(line), way(next));
        x * next_y > y * next_x
    };
    let place = outline.iter().position(is_slanted)?;
    let lines = [&outline[place..], &outline[..place]].concat();
    let [cut, after, others @ .., before] = &lines[..] else { return None };
    let [across, up] = way(cut).map(f64::abs);
    let is_mark = (across - up).abs() < EVEN
        && is_upright(before)
        && is_upright(after)
        && [(before, cut), (cut, after), (before, after)].into_iter().all(turns_left)
        && !others.iter().any(is_slanted);
    let along = usize::from(way(before)[0].abs() <= SAME);
    let mut corner = before.end;
    corner[along] = after.start[along];
    let whole = [Segment::line(before.start, corner), Segment::line(corner, after.end)];
    is_mark.then(|| ([&whole, others].concat(), corner))
}

/// The lowest and the highest corner of the rectangle around an outline.
pub fn extent(outline: &[Segment]) -> [Point2; 2] {
    let [(left, right), (front, back)] = [0, 1].map(|axis| range(outline, |at| at[axis]));
    [[left, front], [right, back]]
}

/// Straight lines from corner to corner.
pub fn polygon(corners: &[Point2]) -> Vec<Segment> {
    corners.iter().zip(corners.iter().cycle().skip(1)).map(|(from, to)| Segment::line(*from, *to)).collect()
}

/// To be measured. Nobody gets to see its ids.
pub fn closed(outline: &[Segment]) -> Loop {
    let curve = |segment: &Segment| Curve { entity: EntityId(Uuid::nil()), segment: *segment };
    Loop { curves: outline.iter().map(curve).collect() }
}

fn rectangle(bounds: Bounds) -> Vec<Segment> {
    polygon(&bounds.corners().map(Point::mm))
}

fn is_area(bounds: &Bounds) -> bool {
    bounds.width().min(bounds.height()) >= NARROWEST
}

/// What is drawn on one layer.
struct Drawing {
    lines: Vec<Line>,
    /// Around the lines themselves, not around what the pen adds to them. `None` if they enclose nothing.
    bounds: Option<Bounds>,
}

impl Drawing {
    fn of<'a>(shapes: impl Iterator<Item = &'a Shape>) -> Self {
        let (mut lines, mut bounds) = (Vec::new(), None);
        for shape in shapes {
            let points = match shape {
                Shape::Circle { center, radius } => {
                    lines.extend(Line::around(*center, *radius));
                    Patch::disc(*center, radius.nm()).bounds()
                }
                Shape::Arc { start, middle, end } => {
                    lines.push(Line { from: *start, over: Some(*middle), to: *end });
                    Bounds::of(shape.path())
                }
                _ => {
                    let mut path: Vec<Point> = shape.path();
                    if shape.is_closed() {
                        path.extend(path.first().copied());
                    }
                    lines.extend(path.windows(2).map(|ends| Line { from: ends[0], over: None, to: ends[1] }));
                    Bounds::of(path)
                }
            };
            bounds = bounds.into_iter().chain(points).reduce(Bounds::and);
        }
        Self { lines, bounds: bounds.filter(is_area) }
    }

    /// `None` if nothing closed is drawn that can be the body. A rectangle stands for an outline that crosses itself or
    /// has too many lines.
    fn outline(&self) -> Option<Vec<Segment>> {
        let bounds = self.bounds?;
        if self.lines.len() > MAX_LINES {
            return Some(rectangle(bounds));
        }
        let Piece { edge, low, high } = self.body(bounds)?;
        Some(match edge.crosses_itself() {
            Some(_) => polygon(&[low, [high[0], low[1]], high, [low[0], high[1]]]),
            None => edge.segments().copied().collect(),
        })
    }

    fn body(&self, bounds: Bounds) -> Option<Piece> {
        let whole = Piece::of(&rectangle(bounds));
        let part = |piece: &Piece| piece.width() * piece.length() / (whole.width() * whole.length());
        let lines = lines::joined(&self.lines);
        let drawn = pieces(&lines);
        if drawn.first().is_some_and(|body| part(body) >= MOST) {
            return drawn.into_iter().next();
        }
        // Leads end on the sides of a body, and so do its other parts.
        let split = pieces(&lines::split(&lines));
        let is_body = |body: &&Piece| {
            let is_lead = |other: &Piece| other.width() < LEAD * body.width();
            let has_only_leads = || drawn.iter().chain(&split).all(|other| !other.is_beside(body) || is_lead(other));
            part(body) >= MOST || part(body) >= LEAST && has_only_leads()
        };
        [&drawn, &split].into_iter().filter_map(|pieces| pieces.first()).find(is_body).cloned()
    }
}

/// A closed outline, with the lowest and the highest corner of the rectangle around it.
#[derive(Clone)]
struct Piece {
    edge: Loop,
    low: Point2,
    high: Point2,
}

/// The largest first.
fn pieces(lines: &[Line]) -> Vec<Piece> {
    let regions = lines::rings(lines).into_iter().map(|ring| Region::new(&closed(&ring), &[]));
    let mut regions: Vec<(f64, Region)> = regions.map(|region| (region.area(), region)).collect();
    regions.retain(|(area, _)| *area > 0.0);
    regions.sort_by(|(one, _), (other, _)| other.total_cmp(one));
    regions.iter().map(|(_, region)| Piece::of(&region.edge.segments().copied().collect::<Vec<_>>())).collect()
}

impl Piece {
    fn of(outline: &[Segment]) -> Self {
        let [low, high] = extent(outline);
        Self { edge: closed(outline), low, high }
    }

    fn sides(&self) -> Point2 {
        [0, 1].map(|axis| self.high[axis] - self.low[axis])
    }

    /// Of the narrower side.
    fn width(&self) -> f64 {
        let [x, y] = self.sides();
        x.min(y)
    }

    fn length(&self) -> f64 {
        let [x, y] = self.sides();
        x.max(y)
    }

    fn is_beside(&self, other: &Self) -> bool {
        (0..2).any(|axis| self.low[axis] >= other.high[axis] - SAME || self.high[axis] <= other.low[axis] + SAME)
    }
}
