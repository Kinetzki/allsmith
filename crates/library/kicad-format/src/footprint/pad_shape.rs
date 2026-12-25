//! The outlines of pads.

use allsmith_electronics_model::{
    Angle, Bounds, Length, PadBase, PadDrawing, PadShape, Point, Size, limits::MAX_MARKS,
};

use super::{EDITOR, drawing::Drawn};
use crate::{
    KicadError,
    geometry::{Corner, closed, with_corners},
    left_out::LeftOuts,
    reader::{List, shortened},
};

/// Of the shorter side. KiCad takes these when a file names none.
const USUAL_ROUNDING: f64 = 0.25;
const USUAL_CHAMFER: f64 = 0.2;
/// What KiCad makes of a pad without a size.
const SMALLEST: Size = Size::square(Length::from_um(1));

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Circle,
    Oval,
    Rectangle,
    Rounded,
    Trapezoid,
    Custom,
}

/// What a pad says about its outline, spread over several lists.
pub(super) struct Outline {
    kind: Kind,
    size: Size,
    /// By how much a trapezoid leans, along x and along y.
    lean: Size,
    rounding: f64,
    chamfer: f64,
    /// Which corners are cut off, in the order of `with_corners`.
    is_cut: [bool; 4],
    base: PadBase,
    drawings: Vec<PadDrawing>,
}

impl Outline {
    /// From the word that names the kind of outline.
    pub fn read(list: &mut List<'_, '_>) -> Result<Self, KicadError> {
        let word = list.word()?;
        let kind = match word.raw() {
            "circle" => Kind::Circle,
            "oval" => Kind::Oval,
            "rect" => Kind::Rectangle,
            "roundrect" => Kind::Rounded,
            "trapezoid" => Kind::Trapezoid,
            "custom" => Kind::Custom,
            other => return Err(list.error_at(word, format!("`{}` is no shape of a pad", shortened(other)))),
        };
        Ok(Self {
            kind,
            size: Size::default(),
            lean: Size::default(),
            rounding: USUAL_ROUNDING,
            chamfer: USUAL_CHAMFER,
            is_cut: [false; 4],
            base: PadBase::Circle,
            drawings: Vec::new(),
        })
    }

    /// Whether the list is about the outline. If so, it is read.
    pub fn takes(&mut self, list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<bool, KicadError> {
        match list.name() {
            "size" => self.size = list.size(EDITOR)?,
            "rect_delta" => self.lean = list.size(EDITOR)?,
            "roundrect_rratio" => self.rounding = list.number()?.clamp(0.0, 0.5),
            "chamfer_ratio" => self.chamfer = list.number()?.clamp(0.0, 0.5),
            "chamfer" => self.read_cut_corners(list)?,
            "options" => self.read_options(list, left_out)?,
            "primitives" => self.read_drawings(list, left_out)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn read_cut_corners(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        while let Some(word) = list.next_word()? {
            let corner = match word.raw() {
                "bottom_left" => 0,
                "bottom_right" => 1,
                "top_right" => 2,
                "top_left" => 3,
                other => return Err(list.error_at(word, format!("`{}` is no corner", shortened(other)))),
            };
            self.is_cut[corner] = true;
        }
        Ok(())
    }

    fn read_options(&mut self, list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<(), KicadError> {
        while let Some(mut item) = list.next_list()? {
            match item.name() {
                "anchor" => {
                    self.base = if item.word()?.is("rect") { PadBase::Rectangle } else { PadBase::Circle };
                }
                "clearance" => {
                    if item.word()?.is("convexhull") {
                        left_out.add("areas that keep away from the hull of a pad", &item);
                    }
                }
                _ => left_out.add_unknown(&item),
            }
        }
        Ok(())
    }

    fn read_drawings(&mut self, list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<(), KicadError> {
        while let Some(mut item) = list.next_list()? {
            match item.name() {
                "gr_arc" | "gr_circle" | "gr_curve" | "gr_line" | "gr_poly" | "gr_rect" => {
                    self.drawings.extend(Drawn::read(&mut item, left_out)?.map(Drawn::on_pad));
                    item.at_most(MAX_MARKS, self.drawings.len(), "shapes in one pad")?;
                }
                "gr_bbox" | "gr_vector" => left_out.add("places for numbers and spokes of pads", &item),
                _ => left_out.add_unknown(&item),
            }
        }
        Ok(())
    }

    /// In KiCad, spokes meet round pads at 45 degrees and all others at right angles.
    pub fn usual_spoke_angle(&self) -> Angle {
        let is_round = self.kind == Kind::Circle || (self.kind == Kind::Custom && self.base == PadBase::Circle);
        Angle::from_degrees(if is_round { 45 } else { 90 })
    }

    pub fn shape(mut self, list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<PadShape, KicadError> {
        if self.size.smaller() <= Length::ZERO {
            left_out.add("pads without a size", list);
            self.size = SMALLEST;
        }
        let size = self.size;
        let part = |ratio: f64| (size.smaller().nm() as f64 * ratio).round() as i64;
        if self.is_cut.contains(&true) {
            let corner =
                |is_cut| if is_cut { Corner::Cut(part(self.chamfer)) } else { Corner::Round(part(self.rounding)) };
            let outline = with_corners(around_origin(size), self.is_cut.map(corner));
            list.makes(outline.len())?;
            return Ok(drawn(outline, size));
        }
        Ok(match self.kind {
            Kind::Circle => PadShape::Circle { diameter: size.width },
            Kind::Oval => PadShape::Oval { size },
            Kind::Rounded if part(self.rounding) > 0 => {
                PadShape::Rounded { size, radius: Length::from_nm(part(self.rounding)) }
            }
            Kind::Trapezoid if self.lean != Size::default() => drawn(trapezoid(size, self.lean), size),
            Kind::Rectangle | Kind::Rounded | Kind::Trapezoid => PadShape::Rectangle { size },
            Kind::Custom => PadShape::Custom { base: self.base, size, drawings: self.drawings },
        })
    }
}

fn around_origin(size: Size) -> Bounds {
    let corner = Point::nm(size.width.nm() / 2, size.height.nm() / 2);
    Bounds { min: -corner, max: corner }
}

/// The leaning sides move by half of `lean` at each end, one end out and the other in.
fn trapezoid(size: Size, lean: Size) -> Vec<Point> {
    let (x, y) = (size.width.nm() / 2, size.height.nm() / 2);
    let (dx, dy) = (lean.width.nm() / 2, lean.height.nm() / 2);
    vec![Point::nm(-x - dy, -y - dx), Point::nm(x + dy, -y + dx), Point::nm(x - dy, y - dx), Point::nm(-x + dy, y + dx)]
}

/// A convex outline that no other pad shape has, with the largest disc inside it as the base for tracks.
fn drawn(outline: Vec<Point>, size: Size) -> PadShape {
    let base = Length::from_nm(inner_radius(&outline).saturating_mul(2).clamp(1, size.smaller().nm()));
    let shape = closed(outline);
    let drawings = shape.map(|shape| PadDrawing { shape, width: Length::ZERO, filled: true });
    PadShape::Custom { base: PadBase::Circle, size: Size::square(base), drawings: drawings.into_iter().collect() }
}

/// How close the nearest side comes to the origin.
fn inner_radius(outline: &[Point]) -> i64 {
    let ends = outline.iter().cycle().skip(1);
    let distance = |(from, to): (&Point, &Point)| {
        let doubled_area = from.x as f64 * to.y as f64 - from.y as f64 * to.x as f64;
        doubled_area.abs() / from.distance(*to)
    };
    // Of a side without length the distance is no number, which `min` passes over.
    outline.iter().zip(ends).map(distance).fold(f64::INFINITY, f64::min) as i64
}
