//! Answers what is under a point, on the CPU, because reading back from the GPU cannot be synchronous on the web.

use std::collections::BTreeMap;

use glam::{DMat4, DVec2, DVec3};

use crate::{
    camera::Lens,
    scene::{Body, Scene},
    spatial::{Rest, SurfaceHit},
};

/// How close to an edge the cursor must be, in CSS pixels.
const EDGE_REACH: f64 = 5.0;

/// Nearby edges to test for visibility. Bounds the work when a whole assembly shrinks to a few pixels.
const MAX_EDGE_CANDIDATES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PickKind {
    Face,
    Edge,
    /// All faces together. Only for highlights: what is under a point is always a face or an edge.
    Body,
}

/// A face or edge of a body, or all of it. `index` counts within the body's mesh faces or edges.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Pick {
    pub body: String,
    pub kind: PickKind,
    pub index: u32,
}

struct EdgeCandidate<'a> {
    body: &'a str,
    edge: u32,
    /// CSS pixels from the cursor to `at`, the closest point of the edge on screen.
    distance: f64,
    at: DVec2,
    depth: f64,
}

/// An edge close to the cursor wins over the face there, unless a surface hides it.
pub(crate) fn pick(scene: &Scene, lens: &Lens, at: DVec2) -> Option<Pick> {
    let mut edges: Vec<EdgeCandidate> = scene.iter().flat_map(|(id, body)| nearby_edges(id, body, lens, at)).collect();
    edges.sort_by(|a, b| a.distance.total_cmp(&b.distance).then(a.depth.total_cmp(&b.depth)));
    let is_visible = |candidate: &&EdgeCandidate| {
        surface_at(scene, lens, candidate.at).is_none_or(|(_, hit)| !lens.hides(hit.depth, candidate.depth))
    };
    if let Some(edge) = edges.iter().take(MAX_EDGE_CANDIDATES).find(is_visible) {
        return Some(Pick { body: edge.body.to_owned(), kind: PickKind::Edge, index: edge.edge });
    }
    let (body, hit) = surface_at(scene, lens, at)?;
    Some(Pick { body: body.to_owned(), kind: PickKind::Face, index: hit.face? })
}

/// The first surface seen at a point. The face of a cut is one that belongs to no face of the body.
pub(crate) fn surface_at<'a>(scene: &'a Scene, lens: &Lens, at: DVec2) -> Option<(&'a str, SurfaceHit)> {
    let sight = lens.sight(at);
    let opened = lens.section.and_then(|section| section.opened(&sight));
    let mut crossed: Vec<_> = scene
        .iter()
        .filter_map(|(id, body)| {
            let sight = match body.rest(lens.section) {
                Rest::Whole => sight,
                Rest::Cut => opened?,
                Rest::Nothing => return None,
            };
            let local = sight.transformed(&body.to_local);
            local.enters(body.shape.bounds.min, body.shape.bounds.max).map(|depth| (depth, id, body, local))
        })
        .collect();
    crossed.sort_by(|(a, ..), (b, ..)| a.total_cmp(b));
    let mut nearest: Option<(&str, SurfaceHit)> = None;
    for (depth, id, body, local) in crossed {
        if nearest.is_some_and(|(_, hit)| hit.depth <= depth) {
            break;
        }
        let hit = body.shape.nearest_surface(&local).map(|hit| {
            // A line of sight that begins at the section and comes out of the body has begun inside it.
            let is_cut = hit.is_inside && local.near > sight.near;
            if is_cut { SurfaceHit { face: None, depth: local.near, ..hit } } else { hit }
        });
        if let Some(hit) = hit
            && nearest.is_none_or(|(_, known)| hit.depth < known.depth)
        {
            nearest = Some((id, hit));
        }
    }
    nearest
}

/// The closest point of each edge that passes near the cursor.
fn nearby_edges<'a>(id: &'a str, body: &Body, lens: &Lens, at: DVec2) -> Vec<EdgeCandidate<'a>> {
    if body.rest(lens.section) == Rest::Nothing {
        return Vec::new();
    }
    let section = lens.section.map(|section| section.seen_from(&body.to_world));
    let sight = lens.sight(at).transformed(&body.to_local);
    let to_view = lens.view * body.to_world;
    let local_reach = DVec3::from_array([0, 1, 2].map(|axis| body.to_local.row(axis).truncate().length())) * EDGE_REACH;
    let depth_row = -to_view.row(2);
    let touches = |min: DVec3, max: DVec3| {
        let (center, half) = ((min + max) / 2.0, (max - min) / 2.0);
        let deepest = depth_row.truncate().dot(center) + depth_row.w + depth_row.truncate().abs().dot(half);
        let reach = local_reach * lens.pixel_at(deepest.max(lens.near));
        sight.enters(min - reach, max + reach).is_some()
    };
    // In the order of the edges, so that of two equally close ones the same always wins.
    let mut nearest: BTreeMap<u32, EdgeCandidate> = BTreeMap::new();
    if touches(body.shape.bounds.min, body.shape.bounds.max) {
        body.shape.edges().each(touches, |segment| {
            let ends = [segment.start, segment.end].map(|end| end.as_dvec3());
            let shown = section.map_or(Some(ends), |section| section.trimmed(ends));
            let closest = shown.and_then(|ends| closest_point(ends, &to_view, lens, at));
            let Some((distance, at, depth)) = closest else { return };
            if nearest.get(&segment.edge).is_none_or(|known| distance < known.distance) {
                nearest.insert(segment.edge, EdgeCandidate { body: id, edge: segment.edge, distance, at, depth });
            }
        });
    }
    nearest.into_values().collect()
}

/// Screen distance, screen position and depth of the point closest to the cursor on a line between two ends.
fn closest_point(ends: [DVec3; 2], to_view: &DMat4, lens: &Lens, at: DVec2) -> Option<(f64, DVec2, f64)> {
    let [mut start, mut end] = ends.map(|end| to_view.transform_point3(end));
    if start.z > end.z {
        std::mem::swap(&mut start, &mut end);
    }
    let near = -lens.near;
    if start.z > near || end.z < -lens.far {
        return None;
    }
    if end.z > near {
        end = start.lerp(end, (near - start.z) / (end.z - start.z));
    }
    let (from, to) = (lens.screen(start), lens.screen(end));
    let along = to - from;
    let share =
        if along == DVec2::ZERO { 0.0 } else { ((at - from).dot(along) / along.length_squared()).clamp(0.0, 1.0) };
    let point = from + along * share;
    let distance = point.distance(at);
    let depth = if lens.is_perspective {
        // Equal steps on screen are equal steps in the inverse of the depth.
        -1.0 / ((1.0 - share) / start.z + share / end.z)
    } else {
        -(start.z + (end.z - start.z) * share)
    };
    (distance <= EDGE_REACH).then_some((distance, point, depth))
}
