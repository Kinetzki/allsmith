use std::sync::Arc;

use allsmith_copper_filler::{Ground, fill};
use allsmith_copper_geometry::{
    Copper, RegionMap, distance,
    testing::{Scene, long},
};
use allsmith_electronics_model::{Area, AreaFill, AreaKind, Patch, Point};
use allsmith_electronics_state::FilledArea;

/// Curves stray by 5 µm, the margin is half of one, and the rest is rounding.
pub const TOLERANCE: f64 = 6_000.0;

pub fn filled(scene: &Scene) -> Vec<Arc<FilledArea>> {
    filled_again(scene, &[])
}

pub fn filled_again(scene: &Scene, known: &[Arc<FilledArea>]) -> Vec<Arc<FilledArea>> {
    let copper: &Copper = &scene.copper();
    let ground = Ground { board: &scene.board, outline: &scene.outline, footprints: &scene.footprints, copper };
    fill(&ground, known, &|| true).expect("the result is wanted")
}

pub fn values(area: &mut Area) -> &mut AreaFill {
    let AreaKind::Copper { fill, .. } = &mut area.kind else { panic!("it is no copper area") };
    fill
}

pub fn rank(area: &mut Area, wanted: u32) {
    let AreaKind::Copper { priority, .. } = &mut area.kind else { panic!("it is no copper area") };
    *priority = wanted;
}

pub fn is_copper(filled: &FilledArea, at: Point) -> bool {
    RegionMap::new(&filled.pieces).at(at).is_some()
}

/// In nanometres.
pub fn gap(filled: &FilledArea, patch: &Patch) -> f64 {
    if !RegionMap::new(&filled.pieces).touched_by(&patch.core, patch.radius).is_empty() {
        return 0.0;
    }
    let rings = filled.pieces.iter().flat_map(|piece| piece.rings());
    let edges = rings.flat_map(|ring| ring.iter().zip(ring.iter().cycle().skip(1)));
    edges.map(|(from, to)| distance(&Patch::line(*from, *to, 0), patch)).fold(f64::INFINITY, f64::min)
}

/// Whether all areas come as near to the patch as they may, and no nearer.
pub fn check_gap(name: &str, scene: &Scene, patch: &Patch, millimetres: f64) {
    for area in filled(scene) {
        let (found, wanted) = (gap(&area, patch), long(millimetres).nm() as f64);
        let layer = area.layer;
        assert!(found >= wanted, "{name} on {layer}: {found} nm is nearer than {wanted}");
        assert!(found <= wanted + TOLERANCE, "{name} on {layer}: {found} nm is further away than {wanted}");
    }
}

/// In square millimetres.
pub fn surface(filled: &FilledArea) -> f64 {
    filled.pieces.iter().map(|piece| piece.area()).sum()
}
