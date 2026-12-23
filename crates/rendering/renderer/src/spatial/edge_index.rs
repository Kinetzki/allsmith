use allsmith_mesh_data::Mesh;
use glam::{DVec3, Vec3};

use super::hierarchy::Hierarchy;

/// Finds the edge segments near a line of sight.
pub(crate) struct EdgeIndex {
    segments: Vec<Segment>,
    tree: Hierarchy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Segment {
    pub edge: u32,
    pub start: Vec3,
    pub end: Vec3,
}

impl EdgeIndex {
    pub fn new(mesh: &Mesh) -> Self {
        let segments: Vec<Segment> = segments(mesh).collect();
        let boxes: Vec<[Vec3; 2]> =
            segments.iter().map(|segment| [segment.start.min(segment.end), segment.start.max(segment.end)]).collect();
        Self { segments, tree: Hierarchy::new(&boxes) }
    }

    pub fn each(&self, touches: impl Fn(DVec3, DVec3) -> bool, mut visit: impl FnMut(&Segment)) {
        self.tree.each(touches, |segment| visit(&self.segments[segment as usize]));
    }
}

/// The straight pieces of every edge, in edge order.
pub(crate) fn segments(mesh: &Mesh) -> impl Iterator<Item = Segment> {
    mesh.edges.iter().enumerate().flat_map(|(edge, range)| {
        let points = &mesh.edge_positions[range.start as usize * 3..][..range.count as usize * 3];
        let point = |index: usize| Vec3::from_slice(&points[index * 3..]);
        (1..range.count as usize).map(move |end| Segment { edge: edge as u32, start: point(end - 1), end: point(end) })
    })
}
