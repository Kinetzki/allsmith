use std::sync::Arc;

use allsmith_doc_model::FeatureId;
use allsmith_electronics_model::{BoardId, Length};
use allsmith_kernel_proto::Topology;
use allsmith_sketch_outline::{Loop, Region};
use thiserror::Error;

use crate::{prism::Prism, solid::Solid};

/// Each line and arc becomes a face of the plate, and the kernel needs time for each.
const MAX_SIDES: usize = 20_000;

/// The bare board, in its own space: x and y as on the board, z from 0 at the underside to its thickness.
#[derive(Debug)]
pub struct Plate {
    pub solid: Arc<Solid>,
    /// One body with the names that the kernel gives the solid, such as `<board>/cap/end` and `<board>/side/<curve>`.
    /// Its faces and edges are in the order of the solid's shape.
    pub topology: Arc<Topology>,
    /// How many holes are missing because they do not lie wholly inside the plate, or touch its edge, a cut-out or
    /// another hole.
    pub left_out: usize,
    made_from: Drawing,
}

/// What a plate is made from.
#[derive(Debug, PartialEq)]
pub(crate) struct Drawing {
    pub board: BoardId,
    pub outline: Region,
    pub thickness: Length,
    pub holes: Vec<Loop>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BoardSolidError {
    #[error("the edge of the board and its holes have more than {MAX_SIDES} lines and arcs")]
    TooManySides,
}

impl Plate {
    pub(crate) fn new(drawing: Drawing) -> Result<Self, BoardSolidError> {
        let Drawing { board, outline, thickness, holes } = &drawing;
        if outline.loops().chain(holes).map(|line| line.curves.len()).sum::<usize>() > MAX_SIDES {
            return Err(BoardSolidError::TooManySides);
        }
        let (area, left_out) = outline.cut(holes);
        let prism = Prism { area: &area, height: thickness.mm() };
        let feature = FeatureId(board.0);
        Ok(Self {
            solid: Arc::new(Solid::extruded(prism, feature)),
            topology: Arc::new(prism.topology(feature)),
            left_out: left_out.len(),
            made_from: drawing,
        })
    }

    pub(crate) fn is_made_from(&self, drawing: &Drawing) -> bool {
        self.made_from == *drawing
    }
}
