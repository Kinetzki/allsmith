use std::sync::Arc;

use allsmith_doc_model::{EntityId, FeatureId, Transform};
use allsmith_kernel_proto::StateId;
use allsmith_mesh_data::SceneShape;
use allsmith_sketch_outline::{Curve, Loop, Region, Segment};

use crate::{
    ids::id_from,
    place::Place,
    prism::{Extrusion, Prism},
    shapes::ShapeKey,
};

/// Something solid on a board. Bodies that look the same share one.
#[derive(Debug)]
pub struct Solid {
    /// What requests to the kernel call it. The kernel gets to know it by `BoardSolid::restore`.
    pub state: StateId,
    pub shape: Arc<SceneShape>,
    pub(crate) origin: Origin,
}

/// How the kernel comes by a solid.
#[derive(Debug)]
pub(crate) enum Origin {
    Extruded(Box<Extrusion>),
    Loaded(ShapeKey),
}

/// A solid where it stands, in the space of its board.
#[derive(Debug, Clone)]
pub struct Body {
    pub solid: Arc<Solid>,
    pub transform: Transform,
}

impl Body {
    pub(crate) fn new(solid: Arc<Solid>, place: Place) -> Self {
        Self { solid, transform: place.into() }
    }
}

/// Width, depth and height in nanometres.
pub(crate) type BoxSize = [i64; 3];

impl Solid {
    /// `colors` as for `Prism::look`.
    pub(crate) fn extruded(prism: Prism<'_>, feature: FeatureId, colors: &[[u8; 3]]) -> Self {
        let extrusion = Extrusion::new(prism, feature);
        let shape = Arc::new(prism.look(colors));
        Self { state: extrusion.state(), shape, origin: Origin::Extruded(Box::new(extrusion)) }
    }

    /// The middle of its underside is the origin.
    pub(crate) fn cuboid([width, depth, height]: BoxSize) -> Self {
        let millimetres = |length: i64| length as f64 / 1e6;
        let (x, y) = (millimetres(width) / 2.0, millimetres(depth) / 2.0);
        let corners = [[-x, -y], [x, -y], [x, y], [-x, y]];
        let side = |index: usize| Curve {
            entity: EntityId(id_from(&format!("side {index} of a box"))),
            segment: Segment::line(corners[index], corners[(index + 1) % corners.len()]),
        };
        let area = Region { edge: Loop { curves: (0..corners.len()).map(side).collect() }, cutouts: Vec::new() };
        let feature = FeatureId(id_from(&format!("box of {width} x {depth} x {height} nm")));
        Self::extruded(Prism { area: &area, height: millimetres(height) }, feature, &[])
    }
}
