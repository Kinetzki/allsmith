//! Drawn shapes, in the pieces that KiCad can draw.

use allsmith_electronics_model::{LayerDrawing, Length, Point, Shape};

use super::list::Lists;

/// Of an arc in nanometres. The middle of a flatter one can lie further away than KiCad can count.
const LARGEST_RADIUS: f64 = 1e9;
/// What the files of boards say about a line that is not dashed.
const SOLID: &str = "solid";
/// The same in schematics.
pub(super) const USUAL_LINE: &str = "default";

/// One thing for KiCad: a line has two ends, and only what is closed is filled.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Piece {
    pub shape: Shape,
    pub width: Length,
    pub is_filled: bool,
}

/// None when nothing of it is to be seen. KiCad would draw it with a pen of its own choice.
pub(super) fn pieces(shape: &Shape, width: Length, is_filled: bool) -> Vec<Piece> {
    let has_pen = width > Length::ZERO;
    if shape.is_closed() {
        let whole = Piece { shape: shape.clone(), width, is_filled };
        return (has_pen || is_filled).then_some(whole).into_iter().collect();
    }
    let mut pieces = Vec::new();
    if is_filled {
        let points = shape.path();
        if points.len() > 2 {
            pieces.push(Piece { shape: Shape::Polygon { points }, width: Length::ZERO, is_filled });
        }
    }
    let line = |points: &[Point]| Piece { shape: Shape::Lines { points: points.to_vec() }, width, is_filled: false };
    match shape {
        _ if !has_pen => {}
        Shape::Lines { points } => pieces.extend(points.windows(2).map(line)),
        Shape::Arc { .. } if is_nearly_straight(shape) => pieces.extend(shape.path().windows(2).map(line)),
        _ => pieces.push(Piece { shape: shape.clone(), width, is_filled: false }),
    }
    pieces
}

/// Whether it is an arc whose middle KiCad cannot count.
pub(super) fn is_nearly_straight(shape: &Shape) -> bool {
    matches!(shape, Shape::Arc { start, middle, end } if radius([*start, *middle, *end]) > LARGEST_RADIUS)
}

/// Of the circle through three points. Infinite when they lie on one line.
fn radius([a, b, c]: [Point; 3]) -> f64 {
    let (to_b, to_c) = (b - a, c - a);
    let doubled_area = (to_b.x as f64 * to_c.y as f64 - to_b.y as f64 * to_c.x as f64).abs();
    if doubled_area == 0.0 {
        return f64::INFINITY;
    }
    a.distance(b) * b.distance(c) * a.distance(c) / (2.0 * doubled_area)
}

/// Whose drawing it is. KiCad has other names for those of footprints.
#[derive(Debug, Clone, Copy)]
pub(super) enum Owner {
    /// Also for the drawings that a pad consists of.
    Board,
    Footprint,
}

impl Owner {
    fn name(self, shape: &Shape) -> &'static str {
        match (self, shape) {
            (Self::Board, Shape::Lines { .. }) => "gr_line",
            (Self::Board, Shape::Polygon { .. }) => "gr_poly",
            (Self::Board, Shape::Rectangle { .. }) => "gr_rect",
            (Self::Board, Shape::Circle { .. }) => "gr_circle",
            (Self::Board, Shape::Arc { .. }) => "gr_arc",
            (Self::Board, Shape::Curve { .. }) => "gr_curve",
            (Self::Footprint, Shape::Lines { .. }) => "fp_line",
            (Self::Footprint, Shape::Polygon { .. }) => "fp_poly",
            (Self::Footprint, Shape::Rectangle { .. }) => "fp_rect",
            (Self::Footprint, Shape::Circle { .. }) => "fp_circle",
            (Self::Footprint, Shape::Arc { .. }) => "fp_arc",
            (Self::Footprint, Shape::Curve { .. }) => "fp_curve",
        }
    }
}

impl Lists {
    /// `id` gets the number of the piece, counted from 0.
    pub fn drawing(&mut self, owner: Owner, drawing: &LayerDrawing, net: Option<&str>, id: impl Fn(usize) -> String) {
        let pieces = pieces(&drawing.shape, drawing.width, drawing.filled);
        if pieces.is_empty() {
            self.leave_out("drawings without a line and without a filling");
        }
        for (index, piece) in pieces.iter().enumerate() {
            self.list(owner.name(&piece.shape), |lists| {
                lists.places(&piece.shape);
                lists.stroke(piece.width, SOLID);
                lists.filling(piece);
                lists.layer(drawing.layer);
                if let Some(net) = net {
                    lists.named("net", net);
                }
                lists.id(&id(index));
            });
        }
    }

    pub fn stroke(&mut self, width: Length, kind: &'static str) {
        self.list("stroke", |lists| {
            lists.measured("width", width);
            lists.list("type", |lists| lists.word(kind));
        });
    }

    /// One of the drawings that a pad consists of. They are copper, so an invisible one is none.
    pub fn pad_drawing(&mut self, piece: &Piece) {
        self.list(Owner::Board.name(&piece.shape), |lists| {
            lists.places(&piece.shape);
            lists.measured("width", piece.width);
            lists.filling(piece);
        });
    }

    fn filling(&mut self, piece: &Piece) {
        if piece.shape.is_closed() {
            self.flag("fill", piece.is_filled);
        }
    }

    fn places(&mut self, shape: &Shape) {
        match shape {
            Shape::Lines { points } => {
                let ends = points.first().zip(points.last());
                if let Some((start, end)) = ends {
                    self.placed("start", *start);
                    self.placed("end", *end);
                }
            }
            Shape::Polygon { points } => self.points(points),
            Shape::Rectangle { from, to } => {
                self.placed("start", *from);
                self.placed("end", *to);
            }
            Shape::Circle { center, radius } => {
                self.placed("center", *center);
                self.placed("end", *center + Point::nm(radius.nm(), 0));
            }
            Shape::Arc { start, middle, end } => {
                self.placed("start", *start);
                self.placed("mid", *middle);
                self.placed("end", *end);
            }
            Shape::Curve { points } => self.points(points),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PEN: Length = Length::from_um(100);

    fn line(from: Point, to: Point) -> Piece {
        Piece { shape: Shape::Lines { points: vec![from, to] }, width: PEN, is_filled: false }
    }

    #[test]
    fn a_shape_becomes_what_kicad_can_draw() {
        let corners = [Point::ORIGIN, Point::um(1_000, 0), Point::um(1_000, 1_000)];
        let lines = Shape::Lines { points: corners.to_vec() };
        let filling =
            Piece { shape: Shape::Polygon { points: corners.to_vec() }, width: Length::ZERO, is_filled: true };
        let sides = [line(corners[0], corners[1]), line(corners[1], corners[2])];
        assert_eq!(pieces(&lines, PEN, false), sides);
        assert_eq!(pieces(&lines, Length::ZERO, true), std::slice::from_ref(&filling));
        assert_eq!(pieces(&lines, PEN, true), [vec![filling], sides.to_vec()].concat());
        assert_eq!(pieces(&lines, Length::ZERO, false), []);

        let circle = Shape::Circle { center: Point::ORIGIN, radius: PEN };
        assert_eq!(pieces(&circle, Length::ZERO, false), []);
        let whole = Piece { shape: circle.clone(), width: Length::ZERO, is_filled: true };
        assert_eq!(pieces(&circle, Length::ZERO, true), [whole]);
    }

    #[test]
    fn an_arc_that_is_nearly_straight_becomes_lines() {
        let [start, end] = [Point::ORIGIN, Point::um(10_000, 0)];
        let arc = |middle: Point| Shape::Arc { start, middle, end };
        let round = arc(Point::um(5_000, 5_000));
        assert_eq!(pieces(&round, PEN, false), [Piece { shape: round.clone(), width: PEN, is_filled: false }]);
        let middle = Point::nm(5_000_000, 0);
        assert_eq!(pieces(&arc(middle), PEN, false), [line(start, middle), line(middle, end)]);
    }
}
