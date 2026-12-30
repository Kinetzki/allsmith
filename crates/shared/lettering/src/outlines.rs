//! The outlines of letters, sorted into areas and the holes in them.

use ttf_parser::{Face, GlyphId, OutlineBuilder};

pub type Point2 = [f64; 2];

#[derive(Debug, Clone, PartialEq)]
pub struct Letter {
    pub character: char,
    /// None for a space. They may overlap, as a letter and its cedilla do.
    pub areas: Vec<Area>,
}

/// `edge` runs counter-clockwise, the holes clockwise.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub edge: Outline,
    pub holes: Vec<Outline>,
}

/// Each piece starts where the one before it ends, and the first one where the last one ends.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    pub pieces: Vec<Piece>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Piece {
    Line {
        to: Point2,
    },
    /// A part of a parabola: it leaves its start towards `over` and arrives at its end from there.
    Curve {
        over: Point2,
        to: Point2,
    },
}

impl Piece {
    pub fn to(&self) -> Point2 {
        match *self {
            Self::Line { to } | Self::Curve { to, .. } => to,
        }
    }
}

impl Area {
    /// The edge, and then the holes.
    pub fn outlines(&self) -> impl Iterator<Item = &Outline> {
        std::iter::once(&self.edge).chain(&self.holes)
    }
}

impl Outline {
    pub fn start(&self) -> Point2 {
        self.pieces.last().map_or([0.0; 2], Piece::to)
    }

    /// Every piece with the point from which it starts.
    pub fn drawn(&self) -> impl Iterator<Item = (Point2, Piece)> {
        let mut at = self.start();
        self.pieces.iter().map(move |piece| (std::mem::replace(&mut at, piece.to()), *piece))
    }

    /// Positive when it runs counter-clockwise.
    pub fn signed_area(&self) -> f64 {
        let area = |(from, piece): (Point2, Piece)| match piece {
            Piece::Line { to } => cross(from, to) / 2.0,
            // Between a parabola and its straight line lie two thirds of the triangle around it.
            Piece::Curve { over, to } => cross(from, to) / 2.0 + cross(way(from, over), way(from, to)) / 3.0,
        };
        self.drawn().map(area).sum()
    }

    fn reversed(&self) -> Self {
        let back = |(from, piece)| match piece {
            Piece::Line { .. } => Piece::Line { to: from },
            Piece::Curve { over, .. } => Piece::Curve { over, to: from },
        };
        let mut pieces: Vec<Piece> = self.drawn().map(back).collect();
        pieces.reverse();
        Self { pieces }
    }

    /// Whether a point lies inside. Exact enough to tell a hole from what lies beside it.
    fn contains(&self, [x, y]: Point2) -> bool {
        const STEPS: u32 = 8;
        let corners = self.drawn().flat_map(|(from, piece)| {
            let at = move |step: u32| match piece {
                Piece::Line { to } => to,
                Piece::Curve { over, to } => {
                    let share = f64::from(step) / f64::from(STEPS);
                    let [start, middle, end] = [(1.0 - share).powi(2), 2.0 * share * (1.0 - share), share.powi(2)];
                    [0, 1].map(|axis| from[axis] * start + over[axis] * middle + to[axis] * end)
                }
            };
            let steps = if matches!(piece, Piece::Line { .. }) { 1 } else { STEPS };
            (1..=steps).map(at)
        });
        let corners: Vec<Point2> = corners.collect();
        let next = corners.iter().cycle().skip(1);
        let is_crossed = |(from, to): (&Point2, &Point2)| {
            (from[1] > y) != (to[1] > y) && x < from[0] + (y - from[1]) / (to[1] - from[1]) * (to[0] - from[0])
        };
        corners.iter().zip(next).filter(|side| is_crossed(*side)).count() % 2 == 1
    }
}

/// The areas of a glyph, `scale` times as large and moved to the right by `start`.
pub fn areas(face: &Face, glyph: GlyphId, scale: f64, start: f64) -> Vec<Area> {
    let mut pen = Pen { scale, start, outlines: Vec::new() };
    face.outline_glyph(glyph, &mut pen);
    // Fonts of this kind draw areas clockwise and holes the other way.
    let turned = pen.outlines.iter().filter(|outline| !outline.pieces.is_empty()).map(Outline::reversed);
    let (mut edges, holes): (Vec<Outline>, Vec<Outline>) = turned.partition(|outline| outline.signed_area() > 0.0);
    // The smallest one around a hole is the one that has it.
    edges.sort_by(|a, b| a.signed_area().total_cmp(&b.signed_area()));
    let mut areas: Vec<Area> = edges.into_iter().map(|edge| Area { edge, holes: Vec::new() }).collect();
    for hole in holes {
        if let Some(area) = areas.iter_mut().find(|area| area.edge.contains(hole.start())) {
            area.holes.push(hole);
        }
    }
    areas
}

struct Pen {
    scale: f64,
    start: f64,
    outlines: Vec<Outline>,
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> Point2 {
        [f64::from(x) * self.scale + self.start, f64::from(y) * self.scale]
    }

    fn add(&mut self, piece: Piece) {
        if let Some(outline) = self.outlines.last_mut()
            && outline.pieces.last().is_none_or(|last| last.to() != piece.to())
        {
            outline.pieces.push(piece);
        }
    }
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        let to = self.at(x, y);
        // Kept until the outline is closed, to know where it began.
        self.outlines.push(Outline { pieces: vec![Piece::Line { to }] });
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = self.at(x, y);
        self.add(Piece::Line { to });
    }

    fn quad_to(&mut self, over_x: f32, over_y: f32, x: f32, y: f32) {
        let (over, to) = (self.at(over_x, over_y), self.at(x, y));
        self.add(Piece::Curve { over, to });
    }

    /// The built-in font has only curves of the second degree.
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
        self.line_to(x, y);
    }

    fn close(&mut self) {
        let Some(outline) = self.outlines.last_mut() else { return };
        let begin = outline.pieces.remove(0);
        if outline.pieces.last().is_some_and(|last| last.to() != begin.to()) {
            outline.pieces.push(begin);
        }
    }
}

fn way(from: Point2, to: Point2) -> Point2 {
    [to[0] - from[0], to[1] - from[1]]
}

fn cross(a: Point2, b: Point2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
