//! The holes that pads go through.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use allsmith_doc_model::{EntityId, Point2};
use allsmith_electronics_model::{Frame, Pad, PadKind, Point};
use allsmith_electronics_state::{FootprintOwner, PlacedFootprint};
use allsmith_sketch_outline::{Curve, Loop, Segment, SegmentKind};

use crate::ids::id_from;

/// In nanometres. Nothing is drilled this small, and the kernel takes curves that are much shorter for none.
const SMALLEST: i64 = 1_000;

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Holes {
    pub outlines: Vec<Loop>,
    /// The curves of those with copper on their wall.
    pub plated: HashSet<EntityId>,
}

/// The holes of all pads of the footprints that have a place, plated or not, fitted or not. None for vias (A139).
///
/// Holes of the same size in the same place are one. It is plated when one of them is.
pub(crate) fn holes(footprints: &[Arc<PlacedFootprint>]) -> Holes {
    let mut known = HashMap::new();
    let mut holes = Holes::default();
    for placed in footprints.iter().filter(|placed| placed.is_placed) {
        let frame = placed.frame();
        for pad in &placed.footprint.pads {
            let Some(hole) = Hole::new(placed.owner, pad, &frame) else { continue };
            let place = (hole.from.min(hole.to), hole.from.max(hole.to), hole.radius);
            let index = *known.entry(place).or_insert(holes.outlines.len());
            if index == holes.outlines.len() {
                holes.outlines.push(hole.outline());
            }
            if pad.kind == PadKind::Through {
                holes.plated.extend(holes.outlines[index].curves.iter().map(|curve| curve.entity));
            }
        }
    }
    holes
}

/// A round hole, or a slot between two places. The rest of the pad says which hole it is.
struct Hole<'a> {
    owner: FootprintOwner,
    pad: &'a Pad,
    from: Point,
    to: Point,
    radius: i64,
    is_mirrored: bool,
}

impl<'a> Hole<'a> {
    fn new(owner: FootprintOwner, pad: &'a Pad, frame: &Frame) -> Option<Self> {
        let patch = pad.hole_patch()?.placed(frame);
        let (from, to) = (*patch.core.first()?, *patch.core.last()?);
        let to = if from.distance(to) < SMALLEST as f64 { from } else { to };
        Some(Self { owner, pad, from, to, radius: patch.radius.max(SMALLEST / 2), is_mirrored: frame.is_mirrored() })
    }

    /// Counter-clockwise.
    fn outline(&self) -> Loop {
        let radius = self.radius as f64 / 1e6;
        let (from, to) = (self.from.mm(), self.to.mm());
        if self.from == self.to {
            return Loop { curves: vec![self.curve("round", Segment::circle(from, radius))] };
        }
        let [x, y] = Segment::line(from, to).direction();
        let on_right = |[at_x, at_y]: Point2| [at_x + y * radius, at_y - x * radius];
        let on_left = |[at_x, at_y]: Point2| [at_x - y * radius, at_y + x * radius];
        let arc = |center, start, end| Segment { kind: SegmentKind::Arc, start, end, center, radius, clockwise: false };
        // Seen from the footprint, the sides of a slot on the back are the other way round.
        let (right, left) = if self.is_mirrored { ("left", "right") } else { ("right", "left") };
        let curves = vec![
            self.curve(right, Segment::line(on_right(from), on_right(to))),
            self.curve("end", arc(to, on_right(to), on_left(to))),
            self.curve(left, Segment::line(on_left(to), on_left(from))),
            self.curve("start", arc(from, on_left(from), on_right(from))),
        ];
        Loop { curves }
    }

    /// Joints are saved with this name, so it says which hole this is: whose, of which pad, and where and how large it
    /// is on the footprint. It stays the same when the footprint moves, and another hole never gets it.
    fn curve(&self, part: &str, segment: Segment) -> Curve {
        let Pad { number, at, angle, hole, .. } = self.pad;
        let [width, height] = hole.map_or([0; 2], |size| [size.width.nm(), size.height.nm()]);
        // The angle of a round hole means nothing. Only the last part can contain a slash.
        let degrees = if width == height { 0.0 } else { angle.degrees() };
        let owner = self.owner;
        let name = format!("{owner}/hole/{part}/{},{}/{width},{height}/{degrees}/{number}", at.x, at.y);
        Curve { entity: EntityId(id_from(&name)), segment }
    }
}
