//! Paints the outer sides of a board onto its plate.

pub mod colors;
mod pairs;
mod plate;
mod regions;

use std::{panic::resume_unwind, sync::Arc, thread};

use allsmith_electronics_model::Side;
use allsmith_electronics_state::BoardState;
use allsmith_flat_view::{OuterSide, outside};
use allsmith_mesh_data::{Mesh, SceneShape};
use thiserror::Error;

use crate::{
    plate::{Face, cover},
    regions::{KINDS, Outlines, Region},
};

/// That the outlines on one side consist of. With more, already the search for pairs that could cross takes long.
const MOST_LINES: usize = 2_000_000;
/// Of lines on one side that could cross. Real boards have less than a million. Two sides with so many can take 1.6 GB
/// of memory and, when hundreds of round ends lie on one place, 100 s.
const MOST_PAIRS: usize = 2_000_000;
/// For the whole plate.
const MOST_TRIANGLES: usize = 1_000_000;

#[derive(Debug, Error)]
enum Unpainted {
    #[error("the plate has no level face on each side")]
    NoFace,
    #[error("the outlines on one side consist of {0} lines")]
    TooManyLines(usize),
    #[error("more than {MOST_PAIRS} pairs of lines on one side could cross")]
    TooManyPairs,
    #[error("it would take {0} triangles")]
    TooManyTriangles(usize),
}

/// The plate with everything on it that is seen of a finished board. When that would take too long, it is the plate as
/// it was.
pub fn painted(plate: &Arc<SceneShape>, state: &BoardState) -> Arc<SceneShape> {
    match paint(plate, state) {
        Ok(painted) => Arc::new(painted),
        Err(reason) => {
            tracing::warn!(%reason, "a board is shown without paint");
            Arc::clone(plate)
        }
    }
}

fn paint(plate: &SceneShape, state: &BoardState) -> Result<SceneShape, Unpainted> {
    let mesh = plate.mesh();
    let sides = [Side::Front, Side::Back].into_iter().zip(outside(state));
    let sides = at_once(sides.map(|(side, outer)| move || PlateSide::new(mesh, side, &outer)));
    let sides = sides.into_iter().collect::<Result<Vec<_>, _>>()?;
    let pairs: usize = sides.iter().map(|side| side.pairs).sum();
    // Two sides with very many pairs would take 3 GB of memory at once.
    let sides_at_once = if pairs > MOST_PAIRS { 1 } else { 2 };
    let regions: Vec<_> = sides
        .chunks(sides_at_once)
        .flat_map(|sides| at_once(sides.iter().flat_map(|side| KINDS.map(|kind| move || side.outlines.region(kind)))))
        .collect();
    let triangles = mesh.indices.len() / 3 + regions.iter().map(Region::triangles).sum::<usize>();
    if triangles > MOST_TRIANGLES {
        return Err(Unpainted::TooManyTriangles(triangles));
    }
    let paint = at_once(regions.iter().map(|region| || region.filled()));
    let on_faces: Vec<_> = sides.iter().map(|side| &side.face).zip(paint.chunks(KINDS.len())).collect();
    Ok(cover(plate, &on_faces))
}

struct PlateSide {
    face: Face,
    outlines: Outlines,
    /// Of lines that could cross.
    pairs: usize,
}

impl PlateSide {
    fn new(mesh: &Mesh, side: Side, outer: &OuterSide) -> Result<Self, Unpainted> {
        let face = Face::of(mesh, side).ok_or(Unpainted::NoFace)?;
        let edge = face.outlines(mesh);
        let outlines = [&outer.copper, &outer.openings, &outer.printing, &outer.via_holes, &edge].into_iter().flatten();
        let lines = outlines.clone().map(Vec::len).sum();
        if lines > MOST_LINES {
            return Err(Unpainted::TooManyLines(lines));
        }
        let pairs = pairs::count(MOST_PAIRS + 1, outlines);
        if pairs > MOST_PAIRS {
            return Err(Unpainted::TooManyPairs);
        }
        Ok(Self { face, outlines: Outlines::new(outer, &edge), pairs })
    }
}

/// Does each piece of work on a thread of its own. The results keep the order.
fn at_once<R: Send>(work: impl IntoIterator<Item = impl FnOnce() -> R + Send>) -> Vec<R> {
    thread::scope(|scope| {
        let threads: Vec<_> = work.into_iter().map(|work| scope.spawn(work)).collect();
        let results = threads.into_iter().map(|thread| thread.join().unwrap_or_else(|panic| resume_unwind(panic)));
        results.collect()
    })
}
