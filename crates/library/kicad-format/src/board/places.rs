//! Places on the sheet that a board is drawn on.

use allsmith_electronics_model::{Bounds, Length, Point, Shape, limits::MAX_CORNERS};

use crate::{
    KicadError,
    geometry::{Corner, closed, dot, with_corners},
    reader::List,
};

/// KiCad counts nanometres in 32 bits, and moves whatever is further away to this place.
const FARTHEST: f64 = (i32::MAX - 10) as f64;

impl List<'_, '_> {
    /// Unlike a length in a footprint, this one can be longer than the model allows: a board can lie anywhere on its
    /// sheet, and only its distance to our own origin counts.
    pub fn sheet_length(&mut self) -> Result<Length, KicadError> {
        let nm = self.number()? * 1e6;
        Ok(Length::from_nm(nm.clamp(-FARTHEST, FARTHEST).round() as i64))
    }

    /// With y pointing up.
    pub fn sheet_point(&mut self) -> Result<Point, KicadError> {
        let (x, y) = (self.sheet_length()?, self.sheet_length()?);
        Ok(Point::nm(x.nm(), -y.nm()))
    }
}

/// The places that a thing on the sheet names, in whatever order they come.
#[derive(Default)]
pub struct Places {
    start: Option<Point>,
    middle: Option<Point>,
    end: Option<Point>,
    center: Option<Point>,
    radius: Length,
    points: Vec<Point>,
}

impl Places {
    /// Whether the list is one of the places. If so, it is read.
    pub fn takes(&mut self, list: &mut List<'_, '_>) -> Result<bool, KicadError> {
        match list.name() {
            "start" => self.start = Some(list.sheet_point()?),
            "mid" => self.middle = Some(list.sheet_point()?),
            "end" => self.end = Some(list.sheet_point()?),
            "center" => self.center = Some(list.sheet_point()?),
            "radius" => self.radius = list.sheet_length()?,
            "pts" => self.points = read_outline(list)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Those of a box: two opposite corners of an upright one, or all corners of one that is turned.
    pub fn into_corners(self, drawn: &List<'_, '_>) -> Result<Vec<Point>, KicadError> {
        if !self.points.is_empty() {
            return Ok(self.points);
        }
        let (from, to) = self.ends(drawn)?;
        Ok(Shape::Rectangle { from, to }.path())
    }

    fn ends(&self, drawn: &List<'_, '_>) -> Result<(Point, Point), KicadError> {
        Ok((needed(self.start, "start", drawn)?, needed(self.end, "end", drawn)?))
    }

    pub fn line(&self, drawn: &List<'_, '_>) -> Result<Shape, KicadError> {
        let (start, end) = self.ends(drawn)?;
        Ok(Shape::Lines { points: vec![start, end] })
    }

    /// An arc that ends where it starts is a full circle, with its middle opposite.
    pub fn arc(&self, drawn: &List<'_, '_>) -> Result<Shape, KicadError> {
        let ((start, end), middle) = (self.ends(drawn)?, needed(self.middle, "mid", drawn)?);
        if start != end {
            return Ok(Shape::Arc { start, middle, end });
        }
        let center = Point::nm((start.x + middle.x) / 2, (start.y + middle.y) / 2);
        Ok(circle(center, start.distance(middle) / 2.0))
    }

    /// What `drawn` shows, which names its kind. None when there is nothing to see.
    pub fn shape(self, drawn: &mut List<'_, '_>) -> Result<Option<Shape>, KicadError> {
        Ok(match drawn.name() {
            "gr_line" => Some(self.line(drawn)?),
            "gr_arc" => Some(self.arc(drawn)?),
            "gr_circle" => {
                let center = needed(self.center, "center", drawn)?;
                Some(circle(center, center.distance(needed(self.end, "end", drawn)?)))
            }
            "gr_rect" => {
                let (from, to) = self.ends(drawn)?;
                Some(rectangle(from, to, self.radius.nm(), drawn)?)
            }
            "gr_poly" => closed(self.points),
            "gr_curve" => {
                let points = self.points.try_into().map_err(|_| drawn.error("a curve needs exactly four points"))?;
                Some(Shape::Curve { points })
            }
            kind => return Err(drawn.error(format!("`{kind}` is no shape"))),
        })
    }
}

fn needed(place: Option<Point>, name: &str, drawn: &List<'_, '_>) -> Result<Point, KicadError> {
    place.ok_or_else(|| drawn.error(format!("`{}` has no `{name}`", drawn.name())))
}

/// `(pts (xy x y) (arc (start x y) (mid x y) (end x y)) ...)`
pub fn read_outline(list: &mut List<'_, '_>) -> Result<Vec<Point>, KicadError> {
    let mut points = Vec::new();
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "xy" => points.push(item.sheet_point()?),
            "arc" => {
                let mut places = Places::default();
                while let Some(mut place) = item.next_list()? {
                    if !places.takes(&mut place)? {
                        return Err(place.error("an arc holds something other than its places"));
                    }
                }
                let path = places.arc(&item)?.path();
                item.makes(path.len())?;
                points.extend(path);
            }
            _ => return Err(item.error("an outline holds something other than points and arcs")),
        }
        list.at_most(MAX_CORNERS, points.len(), "points in one outline")?;
    }
    Ok(points)
}

fn circle(center: Point, radius: f64) -> Shape {
    let radius = Length::from_nm(radius.round() as i64);
    if radius > Length::ZERO { Shape::Circle { center, radius } } else { dot(center) }
}

/// The radius of its corners is at most half of the shorter side.
fn rectangle(from: Point, to: Point, radius: i64, drawn: &mut List<'_, '_>) -> Result<Shape, KicadError> {
    let sharp = Shape::Rectangle { from, to };
    let Some(bounds) = Bounds::of([from, to]).filter(|_| radius > 0) else { return Ok(sharp) };
    let radius = radius.min(bounds.width().min(bounds.height()) / 2);
    let points = with_corners(bounds, [Corner::Round(radius); 4]);
    drawn.makes(points.len())?;
    Ok(closed(points).unwrap_or(sharp))
}
