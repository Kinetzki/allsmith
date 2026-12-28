//! Parts as they look along a direction.

use std::cell::OnceCell;

use allsmith_mesh_data::Mesh;
use glam::{DMat3, DQuat, DVec3, Vec3};

use crate::{
    Item, Part, PlacedMesh,
    lines::{Crossings, Raster},
    scale::Scale,
    space::{Bounds, Frame},
};

pub type Triangle = [[f32; 3]; 3];

/// A part in the space of a direction.
pub struct Seen {
    pub triangles: Vec<Triangle>,
    /// From where to where each triangle reaches in X and in Y. Kept apart, because most triangles are passed over.
    pub outlines: Vec<[[f32; 2]; 2]>,
    pub bounds: Bounds,
    fine: OnceCell<Relief>,
    coarse: OnceCell<Relief>,
}

/// What lines through all of a part meet of it.
pub struct Relief {
    pub raster: Raster,
    pub crossings: Crossings,
}

impl Seen {
    /// `None` when nothing of the item can be seen.
    pub fn new(item: &Item<'_>, frame: &Frame) -> Option<Self> {
        let triangles: Vec<Triangle> = item.bodies.iter().flat_map(|body| triangles(body, frame)).collect();
        let bounds = triangles.iter().map(around).reduce(Bounds::and)?;
        let outlines = triangles.iter().map(|triangle| [span(triangle, 0), span(triangle, 1)]).collect();
        Some(Self { triangles, outlines, bounds, fine: OnceCell::new(), coarse: OnceCell::new() })
    }

    /// Close enough to compare it with others. The scale has to be the same every time.
    pub fn fine(&self, scale: Scale) -> &Relief {
        self.fine.get_or_init(|| self.relief(Raster::fine(&self.bounds, scale)))
    }

    /// Close enough to find its walls.
    pub fn coarse(&self, scale: Scale) -> &Relief {
        self.coarse.get_or_init(|| self.relief(Raster::coarse(&self.bounds, scale)))
    }

    fn relief(&self, raster: Raster) -> Relief {
        Relief { crossings: Crossings::of(self, DVec3::ZERO, &raster), raster }
    }
}

/// Parts along a direction of its own. Each one is looked at when it is needed for the first time.
pub struct View<'a> {
    pub frame: Frame,
    parts: &'a [Part<'a>],
    seen: Vec<OnceCell<Option<Seen>>>,
}

impl<'a> View<'a> {
    pub fn along(direction: DVec3, parts: &'a [Part<'a>]) -> Self {
        Self { frame: Frame::along(direction), parts, seen: parts.iter().map(|_| OnceCell::new()).collect() }
    }

    pub fn part(&self, at: usize) -> Option<&Seen> {
        self.seen[at].get_or_init(|| Seen::new(self.parts[at].item, &self.frame)).as_ref()
    }
}

/// Views along the directions that were used last. No more than a few are kept, because each one can hold the triangles
/// of the whole assembly once more.
pub struct LastViews<'a> {
    parts: &'a [Part<'a>],
    /// The one that was used last comes last.
    views: Vec<View<'a>>,
}

impl<'a> LastViews<'a> {
    const MOST: usize = 4;

    pub fn new(parts: &'a [Part<'a>]) -> Self {
        Self { parts, views: Vec::new() }
    }

    pub fn along(&mut self, direction: DVec3) -> &View<'a> {
        let known = self.views.iter().position(|view| view.frame.direction() == direction);
        let view = known.map_or_else(|| View::along(direction, self.parts), |at| self.views.remove(at));
        if self.views.len() == Self::MOST {
            self.views.remove(0);
        }
        self.views.push(view);
        &self.views[self.views.len() - 1]
    }
}

/// Leaves out what has no area or is not finite.
fn triangles(body: &PlacedMesh<'_>, frame: &Frame) -> impl Iterator<Item = Triangle> {
    let turn = frame.turn(DMat3::from_quat(DQuat::from_array(body.place.rotation).normalize()));
    let shift = frame.turned(DVec3::from_array(body.place.translation));
    let Mesh { positions, indices, .. } = body.mesh;
    let placed = |at: &[f32; 3]| (turn * DVec3::from_array(at.map(f64::from)) + shift).as_vec3();
    let vertices: Vec<Vec3> = positions.as_chunks().0.iter().map(placed).collect();
    indices.as_chunks::<3>().0.iter().filter_map(move |corners| {
        let [a, b, c] = corners.map(|corner| vertices.get(corner as usize).copied());
        let (a, b, c) = (a?, b?, c?);
        let area = (b - a).cross(c - a).length();
        (area > 0.0 && area.is_finite()).then(|| [a.to_array(), b.to_array(), c.to_array()])
    })
}

fn around(triangle: &Triangle) -> Bounds {
    let [a, b, c] = triangle.map(|corner| DVec3::from_array(corner.map(f64::from)));
    Bounds { low: a.min(b).min(c), high: a.max(b).max(c) }
}

/// From and to.
fn span(triangle: &Triangle, axis: usize) -> [f32; 2] {
    let [a, b, c] = triangle.map(|corner| corner[axis]);
    [a.min(b).min(c), a.max(b).max(c)]
}
