//! Parts that lie on each other in a circle.

use allsmith_doc_model::Point3;

use crate::{
    assembly::{Joint, Z, ways_and_turns},
    cuboids::{Cuboid, deepest, part},
};

/// Each of the three lies on the next one: its first cuboid is below, its second one on the next part.
const THREE: [[[Point3; 2]; 2]; 3] = [
    [[[-5.0, -5.0, 0.0], [20.0, 5.0, 5.0]], [[15.0, -5.0, 5.0], [45.0, 5.0, 10.0]]],
    [[[35.0, -5.0, 0.0], [45.0, 20.0, 5.0]], [[35.0, 15.0, 5.0], [45.0, 45.0, 10.0]]],
    [[[-5.0, 35.0, 0.0], [45.0, 45.0, 5.0]], [[-5.0, -5.0, 5.0], [5.0, 45.0, 10.0]]],
];

/// Seen from the side, a C that reaches into another one.
const HOOKS: [[[Point3; 2]; 3]; 2] = [
    [
        [[0.0, 0.0, 0.0], [30.0, 10.0, 5.0]],
        [[0.0, 0.0, 5.0], [5.0, 10.0, 20.0]],
        [[5.0, 0.0, 15.0], [20.0, 10.0, 20.0]],
    ],
    [
        [[10.0, 0.0, 8.0], [30.0, 10.0, 12.0]],
        [[30.0, 0.0, 8.0], [35.0, 10.0, 30.0]],
        [[5.0, 0.0, 25.0], [30.0, 10.0, 30.0]],
    ],
];

fn cuboids(parts: &[impl AsRef<[[Point3; 2]]>], by: Point3) -> Vec<Vec<Cuboid>> {
    let cuboid = |[low, high]: &[Point3; 2]| Cuboid::new(*low, *high).moved(by);
    parts.iter().map(|part| part.as_ref().iter().map(cuboid).collect()).collect()
}

/// How often a part had to go to the other side, when none lies in another one at the end.
#[track_caller]
fn turned(case: &str, parts: &[Vec<Cuboid>], joints: &[Joint]) -> usize {
    let solids: Vec<_> = parts.iter().map(|cuboids| part(cuboids)).collect();
    let ways = ways_and_turns(&solids, joints);
    let moved = ways.of_items.iter().filter(|way| **way != [0.0; 3]).count();
    assert!(moved >= parts.len() / 2, "{case}: {:?}", ways.of_items);
    let deepest = deepest(parts, &ways.of_items);
    assert!(deepest < 0.005, "{case}: {:.1} % of a part lies in another one, {:.1?}", deepest * 100.0, ways.of_items);
    ways.turned
}

#[test]
fn t_explode_09_parts_that_lie_on_each_other_in_a_circle_still_come_apart() {
    let three = cuboids(&THREE, [0.0; 3]);
    assert_eq!(turned("without joints", &three, &[]), 1);
    assert_eq!(turned("with joints", &three, &[(0, 1, Z), (1, 2, Z)]), 1);
    assert_eq!(turned("two hooks", &cuboids(&HOOKS, [0.0; 3]), &[]), 0);
    let grid = (0..20).flat_map(|at| cuboids(&THREE, [f64::from(at % 5) * 60.0, f64::from(at / 5) * 60.0, 0.0]));
    assert_eq!(turned("twenty circles", &grid.collect::<Vec<_>>(), &[]), 20);
}
