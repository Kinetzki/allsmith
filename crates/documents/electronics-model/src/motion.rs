//! Things on a board at another place: moved, turned, or turned over to the other side.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    Angle, Area, BoardDrawing, BoardText, CopperLayer, Frame, LayerDrawing, LayerText, LooseFootprint, Placement,
    Point, Shape, Side, TextPlace, TextStyle, Track, Via,
};

const HALF_TURN: Angle = Angle::from_degrees(180);

/// How several things move as if they were one: turned counterclockwise around a point, then turned over left to
/// right at the vertical line through it, then moved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export)]
pub struct Motion {
    pub around: Point,
    pub turn: Angle,
    /// Whatever lies on one side of the board comes to lie on the other.
    pub flipped: bool,
    pub by: Point,
}

impl Motion {
    pub fn changes_nothing(&self) -> bool {
        *self == Self { around: self.around, ..Self::default() }
    }

    pub fn point(&self, point: Point) -> Point {
        let at = self.around + self.by;
        let frame = if self.flipped {
            // Mirrored left to right is the same as mirrored top to bottom and then turned by half.
            Frame::on_board(at, HALF_TURN - self.turn, Side::Back)
        } else {
            Frame::new(at, self.turn)
        };
        frame.point(point - self.around)
    }

    pub fn placement(&self, placement: &Placement) -> Placement {
        let (at, angle, side) = self.footprint(placement.at, placement.angle, placement.side);
        Placement { at, angle, side, ..placement.clone() }
    }

    pub fn loose(&self, loose: &LooseFootprint) -> LooseFootprint {
        let (at, angle, side) = self.footprint(loose.at, loose.angle, loose.side);
        LooseFootprint { at, angle, side, ..loose.clone() }
    }

    fn footprint(&self, at: Point, angle: Angle, side: Side) -> (Point, Angle, Side) {
        let (at, angle) = (self.point(at), angle + self.turn);
        if self.flipped { (at, HALF_TURN - angle, side.other()) } else { (at, angle, side) }
    }

    /// `copper_layers` of the board decides which inner layers change places.
    pub fn track(&self, track: &Track, copper_layers: u8) -> Track {
        Track {
            layer: self.copper(track.layer, copper_layers),
            from: self.point(track.from),
            to: self.point(track.to),
            ..track.clone()
        }
    }

    pub fn via(&self, via: &Via, copper_layers: u8) -> Via {
        // Its layers change places, so that it still leads from the front to the back.
        let (from, to) = if self.flipped { (via.to, via.from) } else { (via.from, via.to) };
        Via {
            at: self.point(via.at),
            from: self.copper(from, copper_layers),
            to: self.copper(to, copper_layers),
            ..via.clone()
        }
    }

    fn copper(&self, layer: CopperLayer, copper_layers: u8) -> CopperLayer {
        if self.flipped { layer.flipped(copper_layers) } else { layer }
    }

    pub fn area(&self, area: &Area, copper_layers: u8) -> Area {
        Area {
            layers: if self.flipped { area.layers.flipped(copper_layers) } else { area.layers },
            outline: self.points(&area.outline),
            cutouts: area.cutouts.iter().map(|cutout| self.points(cutout)).collect(),
            ..area.clone()
        }
    }

    pub fn drawing(&self, drawn: &BoardDrawing, copper_layers: u8) -> BoardDrawing {
        let LayerDrawing { layer, shape, .. } = &drawn.drawing;
        let layer = if self.flipped { layer.flipped(copper_layers) } else { *layer };
        BoardDrawing {
            drawing: LayerDrawing { layer, shape: self.shape(shape), ..drawn.drawing.clone() },
            ..drawn.clone()
        }
    }

    /// A text of a footprint that stays where it is. Both places are as seen from the footprint, and `angle` is that of
    /// the footprint. Such a text cannot change its side.
    pub fn caption(&self, own: TextPlace, footprint: &Frame, angle: Angle) -> TextPlace {
        let shown = own.on_board(footprint, angle);
        let moved = TextPlace { at: self.point(shown.at), angle: shown.angle + self.turn, ..shown };
        moved.off_board(footprint, angle)
    }

    pub fn text(&self, written: &BoardText, copper_layers: u8) -> BoardText {
        let LayerText { layer, place, .. } = &written.text;
        let angle = place.angle + self.turn;
        let mut place = TextPlace { at: self.point(place.at), angle, ..*place };
        let mut layer = *layer;
        if self.flipped {
            place.angle = -angle;
            // One that reads the same from both sides does not become its own mirror image, but covers its surface.
            if layer.side().is_none() {
                let style = place.style;
                place.style = TextStyle { horizontal: style.horizontal.opposite(), ..style };
            }
            layer = layer.flipped(copper_layers);
        }
        BoardText { text: LayerText { layer, place, ..written.text.clone() }, ..written.clone() }
    }

    fn shape(&self, shape: &Shape) -> Shape {
        match shape {
            Shape::Lines { points } => Shape::Lines { points: self.points(points) },
            Shape::Polygon { points } => Shape::Polygon { points: self.points(points) },
            Shape::Rectangle { from, to } if self.turn.quarters().is_some() => {
                Shape::Rectangle { from: self.point(*from), to: self.point(*to) }
            }
            Shape::Rectangle { .. } => Shape::Polygon { points: self.points(&shape.path()) },
            Shape::Circle { center, radius } => Shape::Circle { center: self.point(*center), radius: *radius },
            Shape::Arc { start, middle, end } => {
                Shape::Arc { start: self.point(*start), middle: self.point(*middle), end: self.point(*end) }
            }
            Shape::Curve { points } => Shape::Curve { points: points.map(|point| self.point(point)) },
        }
    }

    fn points(&self, points: &[Point]) -> Vec<Point> {
        points.iter().map(|point| self.point(*point)).collect()
    }
}
