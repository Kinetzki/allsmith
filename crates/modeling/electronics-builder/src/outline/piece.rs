use allsmith_electronics_model::{Frame, Point, Shape};
use allsmith_electronics_state::FootprintOwner;
use allsmith_sketch_outline::{Curve, Segment};

use super::names::Names;

/// A shape on the edge layer, in straight pieces and in exact curves.
#[derive(Debug, Clone)]
pub struct Piece {
    pub path: Vec<Point>,
    pub curves: Vec<Curve>,
    pub is_closed: bool,
}

impl Piece {
    /// `frame` leads from where the shape is drawn to the board.
    pub fn new(shape: &Shape, frame: &Frame, owner: Option<FootprintOwner>, names: &mut Names) -> Self {
        let drawn = shape.path();
        let on_board = |point: Point| frame.point(point).mm();
        let curves = match shape {
            Shape::Circle { center, radius } => {
                let entity = names.of(owner, "circle", &[*center, Point::nm(center.x + radius.nm(), center.y)]);
                vec![Curve { entity, segment: Segment::circle(on_board(*center), radius.mm()) }]
            }
            Shape::Arc { start, middle, end } => {
                let entity = names.of(owner, "arc", &[*start, *middle, *end]);
                let segment = Segment::through(on_board(*start), on_board(*middle), on_board(*end));
                vec![Curve { entity, segment }]
            }
            _ => {
                let last = drawn.last().zip(drawn.first()).filter(|_| shape.is_closed());
                let sides = drawn.iter().zip(drawn.iter().skip(1)).chain(last).filter(|(from, to)| from != to);
                let line = |(from, to): (&Point, &Point)| Curve {
                    entity: names.of(owner, "line", &[*from, *to]),
                    segment: Segment::line(on_board(*from), on_board(*to)),
                };
                sides.map(line).collect()
            }
        };
        Self { path: drawn.into_iter().map(|point| frame.point(point)).collect(), curves, is_closed: shape.is_closed() }
    }

    pub fn start(&self) -> Point {
        self.path[0]
    }

    pub fn end(&self) -> Point {
        self.path[self.path.len() - 1]
    }

    pub fn reversed(mut self) -> Self {
        self.path.reverse();
        self.curves = self.curves.iter().rev().map(Curve::reversed).collect();
        self
    }
}
