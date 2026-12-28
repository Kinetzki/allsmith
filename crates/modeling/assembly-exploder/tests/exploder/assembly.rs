//! Parts that are joined, and where they go.

use allsmith_assembly_exploder::{Item, Link, PlacedMesh, Ways};
use allsmith_doc_model::Point3;

use crate::solids::Part;

pub const X: Option<Point3> = Some([1.0, 0.0, 0.0]);
pub const Z: Option<Point3> = Some([0.0, 0.0, 1.0]);

/// A parent, a child and the axis between them.
pub type Joint = (usize, usize, Option<Point3>);

pub fn up(height: f64) -> Point3 {
    [0.0, 0.0, height]
}

pub fn ways(parts: &[Part], joints: &[Joint]) -> Vec<Point3> {
    ways_and_turns(parts, joints).of_items
}

pub fn ways_and_turns(parts: &[Part], joints: &[Joint]) -> Ways {
    let items = parts.iter().map(|part| {
        let bodies = vec![PlacedMesh { mesh: &part.mesh, place: part.place }];
        Item { member: part.member, bodies, is_grounded: part.is_grounded }
    });
    let links = joints.iter().map(|(parent, child, axis)| Link { parent: *parent, child: *child, axis: *axis });
    allsmith_assembly_exploder::ways(&items.collect::<Vec<_>>(), &links.collect::<Vec<_>>())
}

/// To within 0.2 mm, which is 0.2 % of the size of most assemblies here.
#[track_caller]
pub fn assert_ways(case: &str, found: &[Point3], expected: &[Point3]) {
    assert_eq!(found.len(), expected.len(), "{case}");
    let is_near = |a: &Point3, b: &Point3| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.2);
    assert!(found.iter().zip(expected).all(|(a, b)| is_near(a, b)), "{case}: {found:.1?} instead of {expected:?}");
}
