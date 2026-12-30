//! Solids cut along a plane.

use allsmith_doc_model::{BodyId, FeatureId, KeptHalves};
use allsmith_occt_bridge::{BooleanKind, Frame, boolean, extrude, profile};
use glam::DVec3;

use crate::{
    error::{Attempt, Rejection, Result, rejected},
    named::NamedShape,
    placement::{in_plane, on_plane},
    sketch::polygon,
    state::{Body, PartState},
};

/// How far a block that cuts something off reaches over it on all sides, in millimetres.
pub const MARGIN: f64 = 1.0;

/// What lies on one side of a plane: a block over the `area` there, which reaches `along` from the plane.
pub struct Beyond {
    pub plane: Frame,
    /// From the lowest to the highest place in each of the plane's directions.
    pub area: [(f64, f64); 2],
    pub along: DVec3,
}

impl Beyond {
    /// The rest of the solid, whose new faces are called `cut`. Nothing if all of it lies there.
    pub fn removed_from(
        &self,
        solid: &NamedShape,
        feature: FeatureId,
        cut: String,
        what: &str,
    ) -> Result<Option<NamedShape>> {
        let [(x0, x1), (y0, y1)] = self.area.map(|(low, high)| (low - MARGIN, high + MARGIN));
        let base = polygon(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]]);
        let base = profile(&self.plane, &[base]).map_err(Rejection::from)?;
        let block = extrude(&base.shape, self.along.to_array()).attempt(what)?.shape;
        let names = vec![cut; block.face_count()].into();
        let block = NamedShape { shape: block, names };
        let built = boolean(&solid.shape, std::slice::from_ref(&block.shape), BooleanKind::Cut).attempt(what)?;
        let rest = built.map(|built| NamedShape::carried(built, &feature.to_string(), &[solid, &block]));
        Ok(rest.transpose().map_err(Rejection::from)?)
    }
}

/// The half in front of the plane keeps the body's id and the names of its faces. If the other one is kept as well, it
/// is a body of the feature, and its faces are called after it.
pub fn split(state: &mut PartState, feature: FeatureId, body: BodyId, plane: Frame, keep: KeptHalves) -> Result<()> {
    let position = state.body(body)?;
    let whole = state.bodies[position].solid.clone();
    let measures = whole.shape.measure().map_err(Rejection::from)?;
    let ends = [measures.bounds_min, measures.bounds_max];
    let corners = (0..8).map(|corner| [0, 1, 2].map(|axis| ends[corner >> axis & 1][axis]));
    let corners: Vec<[f64; 3]> = corners.collect();
    let range = |place: &dyn Fn([f64; 3]) -> f64| {
        let places = corners.iter().map(|corner| place(*corner));
        places.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| (low.min(at), high.max(at)))
    };
    let area = [0, 1].map(|axis| range(&|corner| in_plane(&plane, corner)[axis]));
    let normal = DVec3::from_array(plane.normal);
    let (low, high) = range(&|corner| (DVec3::from_array(corner) - on_plane(&plane, [0.0; 2])).dot(normal));

    let half = |cut: &str, beyond: f64| {
        let beyond = Beyond { plane, area, along: normal * beyond };
        beyond.removed_from(&whole, feature, format!("{feature}/cut/{cut}"), "the body could not be split")
    };
    let front = half("front", low.min(0.0) - MARGIN)?;
    let back = half("back", high.max(0.0) + MARGIN)?;
    let (Some(front), Some(back)) = (front, back) else {
        return Err(rejected("the plane does not go through the body"));
    };
    state.bodies[position].solid = if keep == KeptHalves::Back { back.clone() } else { front };
    if keep == KeptHalves::Both {
        let cut = format!("{feature}/cut/back");
        let name = |name: &String| if *name == cut { cut.clone() } else { format!("{feature}/back/{name}") };
        let solid = NamedShape { names: back.names.iter().map(name).collect(), shape: back.shape };
        state.bodies.push(Body { id: BodyId { feature, index: 0 }, solid });
    }
    Ok(())
}
