//! What a case has to know of a board, as plain values in millimetres. Places are those on the board.

use std::ops::Range;

use allsmith_doc_model::{EntityId, Point2};
use allsmith_sketch_outline::{
    Curve, Loop, Region, Segment,
    points::{SAME_POINT, distance, dot, moved, way},
    range,
};

/// Wider holes are openings, and narrower ones are for wires.
const FOR_SCREWS: Range<f64> = 1.51..9.0;
/// Whatever is thinner than this on a board is print or solder.
const THINNEST: f64 = 0.01;

#[derive(Debug, Clone, PartialEq)]
pub struct BoardShape {
    /// Without what is cut out of the board.
    pub outline: Loop,
    pub thickness: f64,
    pub holes: Vec<MountingHole>,
    pub components: Vec<BoardComponent>,
}

/// A round hole that a screw can go through.
#[derive(Debug, Clone, PartialEq)]
pub struct MountingHole {
    pub name: String,
    pub at: Point2,
    pub diameter: f64,
}

/// Something that stands on the board.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardComponent {
    pub name: String,
    pub at: Point2,
    /// In degrees, counter-clockwise.
    pub angle: f64,
    /// What there is of it above the board. That can be pins of something below.
    pub above: Option<Bulk>,
    pub below: Option<Bulk>,
    /// Nobody has said how high it is.
    pub is_guess: bool,
}

/// A box around something, seen from the place of its component and turned like that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bulk {
    pub low: Point2,
    pub high: Point2,
    /// Away from the surface of the board.
    pub height: f64,
}

impl MountingHole {
    /// `None` if it is no hole for a screw.
    pub fn new(name: &str, at: Point2, diameter: f64) -> Option<Self> {
        FOR_SCREWS.contains(&diameter).then(|| Self { name: name.to_owned(), at, diameter })
    }

    /// A cut-out that is a circle, whatever pieces it consists of.
    fn cut_out(cutout: &Loop) -> Option<Self> {
        let first = cutout.segments().next()?;
        let is_around_the_same = |segment: &Segment| {
            segment.radius > 0.0
                && (segment.radius - first.radius).abs() < SAME_POINT
                && distance(segment.center, first.center) < SAME_POINT
        };
        // Without the sign of a zero.
        let [x, y] = first.center.map(|at| (at * 100.0).round() / 100.0 + 0.0);
        let is_round = cutout.segments().all(is_around_the_same);
        is_round.then(|| Self::new(&format!("Hole at ({x}, {y})"), first.center, 2.0 * first.radius))?
    }
}

impl Bulk {
    /// Around what of these triangles is above z = 0.
    pub fn above(triangles: impl IntoIterator<Item = [[f64; 3]; 3]>) -> Option<Self> {
        let mut all = Self { low: [f64::INFINITY; 2], high: [f64::NEG_INFINITY; 2], height: 0.0 };
        for corners in triangles {
            for (start, end) in [(0, 1), (1, 2), (2, 0)] {
                let ([x, y, z], end) = (corners[start], corners[end]);
                if z >= 0.0 {
                    all.include([x, y], z);
                }
                if (z < 0.0) != (end[2] < 0.0) {
                    let share = z / (z - end[2]);
                    all.include([x + share * (end[0] - x), y + share * (end[1] - y)], 0.0);
                }
            }
        }
        (all.height > THINNEST).then_some(all)
    }

    fn include(&mut self, at: Point2, height: f64) {
        for (axis, at) in at.into_iter().enumerate() {
            self.low[axis] = self.low[axis].min(at);
            self.high[axis] = self.high[axis].max(at);
        }
        self.height = self.height.max(height);
    }
}

impl BoardShape {
    /// With the holes that are cut out of the board, and nothing on it.
    pub fn new(edge: &Region, thickness: f64) -> Self {
        let holes = edge.cutouts.iter().filter_map(MountingHole::cut_out).collect();
        Self { outline: edge.edge.clone(), thickness, holes, components: Vec::new() }
    }

    pub(super) fn highest(&self) -> Option<(&BoardComponent, f64)> {
        self.tallest(|component| component.above)
    }

    pub(super) fn lowest(&self) -> Option<(&BoardComponent, f64)> {
        self.tallest(|component| component.below)
    }

    fn tallest(&self, bulk: impl Fn(&BoardComponent) -> Option<Bulk>) -> Option<(&BoardComponent, f64)> {
        let heights = self.components.iter().filter_map(|component| Some((component, bulk(component)?.height)));
        heights.max_by(|(_, one), (_, other)| one.total_cmp(other))
    }

    /// An upright rectangle around it.
    pub(super) fn around(&self) -> Loop {
        let [x, y] = [0, 1].map(|axis| range(self.outline.segments(), |place| place[axis]));
        let corners = [[x.0, y.0], [x.1, y.0], [x.1, y.1], [x.0, y.1]];
        let side = |index: usize| Curve {
            entity: EntityId::new(),
            segment: Segment::line(corners[index], corners[(index + 1) % corners.len()]),
        };
        Loop { curves: (0..corners.len()).map(side).collect() }
    }

    pub(super) fn is_rectangle(&self) -> bool {
        let area = |outline: &Loop| Region::new(outline, &[]).area();
        (area(&self.around()) - area(&self.outline)).abs() < 1e-3
    }
}

impl BoardComponent {
    /// For the name of a step.
    pub(super) fn short_name(&self) -> String {
        self.name.chars().take(60).collect()
    }

    /// The four ways out of it. The first one is that in which the openings of plugs point in KiCad's footprints.
    pub(super) fn ways(&self) -> [Point2; 4] {
        let (y, x) = self.angle.to_radians().sin_cos();
        [[y, -x], [-y, x], [-x, -y], [x, y]]
    }

    /// The corners of a box that is larger by `more` on all sides, counter-clockwise.
    pub(super) fn corners(&self, Bulk { low, high, .. }: &Bulk, more: f64) -> [Point2; 4] {
        let ([left, bottom], [right, top]) = (low.map(|at| at - more), high.map(|at| at + more));
        let [_, up, _, along] = self.ways();
        let place = |[x, y]: Point2| moved(moved(self.at, along, x), up, y);
        [[left, bottom], [right, bottom], [right, top], [left, top]].map(place)
    }

    /// How far a place is away from the box. 0 inside.
    pub(super) fn distance(&self, Bulk { low, high, .. }: &Bulk, place: Point2) -> f64 {
        let [_, up, _, along] = self.ways();
        let seen = [along, up].map(|axis| dot(way(self.at, place), axis));
        let [x, y] = [0, 1].map(|axis| (low[axis] - seen[axis]).max(seen[axis] - high[axis]).max(0.0));
        x.hypot(y)
    }
}
