//! How boxes lie to each other, and their faces and edges, which are flat boxes here.

use allsmith_doc_model::{Point3, ShapeKind, ShapeRef, Transform};
use glam::DVec3;

use super::fake_block::Block;
use crate::{Datum, DatumDistance, KernelError, Measurement};

/// What is measured, where it stands: whole boxes, or a single face or edge.
pub(super) struct Thing {
    blocks: Vec<Block>,
    datum: Option<Datum>,
}

impl Thing {
    pub fn new(blocks: &[Block], transform: &Transform, shape: Option<&ShapeRef>) -> Result<Self, KernelError> {
        let Some(reference) = shape else {
            return Ok(Self { blocks: blocks.iter().map(|block| block.placed(transform)).collect(), datum: None });
        };
        let flat = blocks.iter().find_map(|block| block.shape(reference));
        let flat = flat.ok_or_else(|| KernelError::RefLost { reference: reference.clone() })?;
        let datum = match reference.kind {
            ShapeKind::Face => Datum::Plane,
            ShapeKind::Edge => Datum::Line,
        };
        Ok(Self { blocks: vec![flat.placed(transform)], datum: Some(datum) })
    }
}

pub(super) fn measure(first: &Thing, second: &Thing) -> Result<Measurement, KernelError> {
    let no_body = || KernelError::Rejected { reason: "there is no body to measure".to_owned() };
    let (distance, points) = nearest(&first.blocks, &second.blocks).ok_or_else(no_body)?;
    let apart = Measurement { distance, points: Some(points), shares_space: false, angle: None, between: Vec::new() };
    Ok(match (first.datum, second.datum) {
        (Some(from), Some(to)) => {
            let to_the_side = parallel_distance(&first.blocks[0], &second.blocks[0]);
            Measurement {
                angle: Some(if to_the_side.is_some() { 0.0 } else { 90.0 }),
                between: to_the_side.into_iter().map(|distance| DatumDistance { from, to, distance }).collect(),
                ..apart
            }
        }
        (None, None) if shared_volume(&first.blocks, &second.blocks) > 0.0 => {
            Measurement { points: None, shares_space: true, ..apart }
        }
        _ => apart,
    })
}

pub(super) fn shared_volume(first: &[Block], second: &[Block]) -> f64 {
    pairs(first, second).map(|(a, b)| a.shared_volume(b)).sum()
}

/// The smallest distance and where it is, in the middle of what faces each other. Nothing without boxes.
pub(super) fn nearest(first: &[Block], second: &[Block]) -> Option<(f64, [Point3; 2])> {
    let apart = pairs(first, second).map(|(a, b)| {
        let (low, high) = (a.min.max(b.min), a.max.min(b.max));
        let points =
            [a, b].map(|block| DVec3::select(low.cmple(high), (low + high) / 2.0, low.clamp(block.min, block.max)));
        (points[0].distance(points[1]), points.map(|point| point.to_array()))
    });
    apart.min_by(|(a, _), (b, _)| a.total_cmp(b))
}

/// How far the planes or lines of two flat boxes are apart, if they are parallel.
fn parallel_distance(first: &Block, second: &Block) -> Option<f64> {
    // Turning a box leaves traces of rounding.
    let [one, other] = [first, second].map(|flat| flat.size().cmplt(DVec3::splat(1e-9)));
    let both = one & other;
    let is_parallel = both.any() && (both == one || both == other);
    is_parallel.then(|| DVec3::select(both, first.min - second.min, DVec3::ZERO).length())
}

fn pairs<'a>(first: &'a [Block], second: &'a [Block]) -> impl Iterator<Item = (&'a Block, &'a Block)> {
    first.iter().flat_map(move |a| second.iter().map(move |b| (a, b)))
}
