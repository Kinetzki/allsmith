//! The shapes that symbols, footprints and pads are drawn with.

use std::f64::consts::FRAC_1_SQRT_2;

use allsmith_electronics_model::{Bounds, Length, Point, Shape, limits::MAX_CORNERS};

use crate::{KicadError, measures::Editor, reader::List};

/// The places that a drawn thing names, in whatever order they come.
#[derive(Default)]
pub(crate) struct Places {
    start: Option<Point>,
    middle: Option<Point>,
    end: Option<Point>,
    center: Option<Point>,
    radius: Option<Length>,
    points: Vec<Point>,
}

impl Places {
    /// Whether the list is one of the places. If so, it is read.
    pub fn takes(&mut self, list: &mut List<'_, '_>, editor: Editor) -> Result<bool, KicadError> {
        match list.name() {
            "start" => self.start = Some(list.point(editor)?),
            "mid" => self.middle = Some(list.point(editor)?),
            "end" => self.end = Some(list.point(editor)?),
            "center" => self.center = Some(list.point(editor)?),
            "radius" => self.radius = Some(list.length(editor)?),
            "pts" => self.points = outline(list, editor)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn into_points(self) -> Vec<Point> {
        self.points
    }

    /// Those of a box: two opposite corners of an upright one, or all corners of one that is turned.
    pub fn into_corners(self, drawn: &List<'_, '_>) -> Result<Vec<Point>, KicadError> {
        if !self.points.is_empty() {
            return Ok(self.points);
        }
        let (from, to) = (needed(self.start, "start", drawn)?, needed(self.end, "end", drawn)?);
        Ok(Shape::Rectangle { from, to }.path())
    }

    /// What `drawn` shows, which names its kind. None when there is nothing to see, as with a line of one point.
    pub fn shape(self, drawn: &mut List<'_, '_>) -> Result<Option<Shape>, KicadError> {
        let needed = |place: Option<Point>, name: &str| needed(place, name, drawn);
        let kind = drawn.name();
        Ok(match kind.strip_prefix("fp_").or(kind.strip_prefix("gr_")).unwrap_or(kind) {
            "line" => Some(Shape::Lines { points: vec![needed(self.start, "start")?, needed(self.end, "end")?] }),
            "arc" => Some(arc(needed(self.start, "start")?, needed(self.middle, "mid")?, needed(self.end, "end")?)),
            "circle" => {
                let center = needed(self.center, "center")?;
                let radius = match self.radius {
                    Some(radius) => radius.nm().abs(),
                    None => center.distance(needed(self.end, "end")?).round() as i64,
                };
                Some(circle(center, radius))
            }
            "rect" | "rectangle" => {
                let (from, to) = (needed(self.start, "start")?, needed(self.end, "end")?);
                match self.radius {
                    Some(radius) if radius > Length::ZERO => Some(rounded_rectangle(from, to, radius.nm(), drawn)?),
                    _ => Some(Shape::Rectangle { from, to }),
                }
            }
            "poly" => closed(self.points),
            "polyline" => polyline(self.points),
            "curve" | "bezier" => {
                let points = self.points.try_into().map_err(|_| drawn.error("a curve needs exactly four points"))?;
                Some(Shape::Curve { points })
            }
            _ => return Err(drawn.error(format!("`{kind}` is no shape"))),
        })
    }
}

fn needed(place: Option<Point>, name: &str, drawn: &List<'_, '_>) -> Result<Point, KicadError> {
    place.ok_or_else(|| drawn.error(format!("`{}` has no `{name}`", drawn.name())))
}

/// `(pts (xy x y) ...)`. Boards can also have arcs between the points.
fn outline(list: &mut List<'_, '_>, editor: Editor) -> Result<Vec<Point>, KicadError> {
    let mut points = Vec::new();
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "xy" => points.push(item.point(editor)?),
            "arc" => {
                let mut places = Places::default();
                while let Some(mut place) = item.next_list()? {
                    if !places.takes(&mut place, editor)? {
                        return Err(place.error("an arc holds something other than its places"));
                    }
                }
                let path = places.shape(&mut item)?.map(|arc| arc.path()).unwrap_or_default();
                item.makes(path.len())?;
                points.extend(path);
            }
            _ => return Err(item.error("an outline holds something other than points and arcs")),
        }
        list.at_most(MAX_CORNERS, points.len(), "points in one outline")?;
    }
    Ok(points)
}

pub(crate) fn dot(at: Point) -> Shape {
    Shape::Lines { points: vec![at, at] }
}

fn circle(center: Point, radius: i64) -> Shape {
    if radius > 0 { Shape::Circle { center, radius: Length::from_nm(radius) } } else { dot(center) }
}

/// An arc that ends where it starts is a full circle, with its middle opposite.
fn arc(start: Point, middle: Point, end: Point) -> Shape {
    if start != end {
        return Shape::Arc { start, middle, end };
    }
    let center = Point::nm((start.x + middle.x) / 2, (start.y + middle.y) / 2);
    circle(center, (start.distance(middle) / 2.0).round() as i64)
}

fn polyline(points: Vec<Point>) -> Option<Shape> {
    match points.as_slice() {
        [] | [_] => None,
        [first, _, _, .., last] if first == last => closed(points),
        _ => Some(Shape::Lines { points }),
    }
}

/// The polygon through these points, or what is left of it when they are too few.
pub(crate) fn closed(mut points: Vec<Point>) -> Option<Shape> {
    points.dedup();
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    match points.as_slice() {
        [] => None,
        [only] => Some(dot(*only)),
        [_, _] => Some(Shape::Lines { points }),
        _ => Some(Shape::Polygon { points }),
    }
}

/// How a rectangle ends where two of its sides would meet, in nanometres.
#[derive(Clone, Copy)]
pub(crate) enum Corner {
    /// With this radius. At 0 it stays sharp.
    Round(i64),
    /// Cut off in a straight line, this far from where the sides would meet.
    Cut(i64),
}

/// The corners in the order bottom left, bottom right, top right, top left, y up.
pub(crate) fn with_corners(bounds: Bounds, corners: [Corner; 4]) -> Vec<Point> {
    let inwards = [(1, 1), (-1, 1), (-1, -1), (1, -1)];
    let mut points = Vec::new();
    for (index, ((corner, at), (x, y))) in corners.into_iter().zip(bounds.corners()).zip(inwards).enumerate() {
        let along_x = |by: i64| at + Point::nm(x * by, 0);
        let along_y = |by: i64| at + Point::nm(0, y * by);
        // Going around counterclockwise, every second corner is entered along x.
        let ends = |by: i64| if index % 2 == 0 { (along_y(by), along_x(by)) } else { (along_x(by), along_y(by)) };
        match corner {
            Corner::Round(radius) if radius > 0 => {
                let ((start, end), across) = (ends(radius), (radius as f64 * (1.0 - FRAC_1_SQRT_2)).round() as i64);
                let middle = at + Point::nm(x * across, y * across);
                points.extend(Shape::Arc { start, middle, end }.path());
            }
            Corner::Round(_) => points.push(at),
            Corner::Cut(length) => {
                let (start, end) = ends(length);
                points.extend([start, end]);
            }
        }
    }
    points
}

/// The radius is at most half of the shorter side.
fn rounded_rectangle(from: Point, to: Point, radius: i64, drawn: &mut List<'_, '_>) -> Result<Shape, KicadError> {
    let whole = Shape::Rectangle { from, to };
    let Some(bounds) = Bounds::of([from, to]) else { return Ok(whole) };
    let radius = radius.min(bounds.width().min(bounds.height()) / 2);
    let points = with_corners(bounds, [Corner::Round(radius); 4]);
    drawn.makes(points.len())?;
    Ok(closed(points).unwrap_or(whole))
}
