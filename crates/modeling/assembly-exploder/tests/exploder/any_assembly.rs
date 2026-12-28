//! What holds for every assembly: its form, broken meshes, chance and size.

use std::time::{Duration, Instant};

use allsmith_assembly_exploder::Item;
use allsmith_doc_model::{PartId, Point3, Transform};
use allsmith_mesh_data::Mesh;

use crate::{
    assembly::{Joint, X, Z, assert_ways, up, ways},
    chance::Dice,
    cuboids::{area_between, deepest, extent, part},
    solids::{Part, base, block, cylinder, ring, screw, tray},
};

const Y: Option<Point3> = Some([0.0, 1.0, 0.0]);

#[test]
fn t_explode_13_the_form_of_an_assembly_does_not_change_its_order() {
    let gear = ring(14.0, 5.05, [10.0, 18.0]).lying();
    let bolt = screw(8.0);
    let parts = [
        tray().at(up(-30.0)).grounded(),
        cylinder(5.0, [-44.0, 44.0]).lying(),
        gear,
        tray().upside_down().at(up(30.0)),
        bolt.at([-30.0, 0.0, 30.0]),
        bolt.at([30.0, 0.0, 30.0]),
    ];
    let joints = [(0, 1, X), (1, 2, X), (0, 3, Z), (3, 4, Z), (3, 5, Z)];
    let expected = ways(&parts, &joints);
    assert_eq!(moved(&expected), 5, "{expected:?}");
    assert_eq!(ways(&parts, &joints), expected, "once more");
    let finer = parts.each_ref().map(Part::finer);
    assert_ways("four times the triangles", &ways(&finer, &joints), &expected);
    for by in [100.0, 0.01] {
        let found = ways(&parts.each_ref().map(|part| part.scaled(by)), &joints);
        let found: Vec<Point3> = found.into_iter().map(|way| way.map(|along| along / by)).collect();
        assert_ways(&format!("{by} times as large"), &found, &expected);
    }
    let last = parts.len() - 1;
    let backwards: Vec<Part> = parts.iter().rev().cloned().collect();
    let backwards = ways(&backwards, &joints.map(|(parent, child, axis)| (last - parent, last - child, axis)));
    assert_ways("in another order", &backwards.into_iter().rev().collect::<Vec<_>>(), &expected);
}

#[test]
fn t_explode_14_what_is_empty_or_broken_has_no_way_and_disturbs_nobody() {
    let mesh = |positions: &[f32], indices: &[u32]| Mesh {
        positions: positions.to_vec(),
        indices: indices.to_vec(),
        ..Mesh::default()
    };
    let corners = |x: f32| [x, 0.0, 12.0, 50.0, 0.0, 12.0, 0.0, 50.0, 12.0];
    let broken = [
        ("an empty mesh", mesh(&[], &[])),
        ("no triangles", mesh(&corners(0.0), &[])),
        ("a triangle without area", mesh(&corners(0.0), &[0, 1, 1])),
        ("a corner that does not exist", mesh(&corners(0.0), &[0, 1, 7])),
        ("NaN", mesh(&corners(f32::NAN), &[0, 1, 2])),
        ("infinity", mesh(&corners(f32::INFINITY), &[0, 1, 2])),
        ("a number that is too large to go on with", mesh(&corners(f32::MAX), &[0, 1, 2])),
    ];
    let lid = block([100.0, 60.0], [10.0, 14.0]);
    let joints = [(0, 2, Z), (1, 2, Z), (2, 1, X), (1, 1, X), (2, 2, X), (0, 9, X), (9, 2, X)];
    let check = |case: &str, broken: Part| {
        let found = ways(&[base(), broken, lid.clone()], &joints);
        assert_ways(case, &found, &[0.0, 0.0, 5.0].map(up));
    };
    for (case, mesh) in broken {
        check(case, Part { mesh, ..lid.like() });
    }
    for number in [f64::NAN, f64::INFINITY] {
        let nowhere = Transform { translation: [number, 0.0, 0.0], ..Transform::IDENTITY };
        check("no place", Part { place: nowhere, ..lid.like() });
        let no_turn = Transform { rotation: [number, 0.0, 0.0, 1.0], ..Transform::IDENTITY };
        check("no rotation", Part { place: no_turn, ..lid.like() });
    }

    let next = lid.mesh.positions.len() as u32 / 3;
    let mut with_broken_triangle = lid.clone();
    with_broken_triangle.mesh.positions.extend(corners(f32::NAN));
    with_broken_triangle.mesh.indices.extend([next, next + 1, next + 2]);
    assert_ways("one broken triangle", &ways(&[base(), with_broken_triangle], &[]), &[0.0, 5.0].map(up));

    assert!(ways(&[], &[]).is_empty());
    assert!(ways(&[], &[(0, 1, Z)]).is_empty());
    assert_eq!(ways(&[lid], &[(0, 0, Z)]), [[0.0; 3]]);
    let without_bodies = Item { member: PartId::new().into(), bodies: vec![], is_grounded: true };
    assert_eq!(allsmith_assembly_exploder::ways(&[without_bodies], &[]).of_items, [[0.0; 3]]);
}

fn moved(ways: &[Point3]) -> usize {
    ways.iter().filter(|way| **way != [0.0; 3]).count()
}

/// Parts that lay on each other and leave along Z have to be clear of each other by the gap of A463. An edge that lies in
/// another part by less than the distance between two lines is not seen.
#[test]
#[ignore = "slow"]
fn t_explode_15_in_no_random_stack_does_a_part_end_up_in_another_one() {
    const BETWEEN_LINES: f64 = 1.0 / 40.0;
    let kinds: [(&str, &[Option<Point3>]); 3] = [("no axis", &[None]), ("along Z", &[Z]), ("any axis", &[Z, Z, X, Y])];
    for seed in 0..600 {
        let mut dice = Dice(seed);
        let stack = if seed < 300 { dice.blocks() } else { dice.angles() };
        let (axis, axes) = kinds[seed as usize % kinds.len()];
        let joints = dice.joints(stack.len(), axes);
        let mut solids: Vec<Part> = stack.iter().map(|cuboids| part(cuboids)).collect();
        solids[0].is_grounded = true;
        let ways = ways(&solids, &joints);

        let deepest = deepest(&stack, &ways);
        assert!(
            deepest < BETWEEN_LINES,
            "stack {seed}, {axis}: {:.1} % of a part lies in another one",
            deepest * 100.0
        );
        if axes.contains(&X) {
            continue;
        }
        let gap = extent(&stack) / 20.0;
        let along_z: Vec<usize> = (0..stack.len()).filter(|part| ways[*part][..2] == [0.0; 2]).collect();
        for (low, high) in along_z.iter().flat_map(|low| along_z.iter().map(move |high| (*low, *high))) {
            if low != high && area_between(&stack[low], &stack[high]) > gap * gap {
                let apart = ways[high][2] - ways[low][2];
                assert!(
                    apart > gap * 0.99,
                    "stack {seed}, {axis}: {high} is {apart:.1} mm clear of {low}, not {gap:.1}"
                );
            }
        }
    }
}

#[test]
fn t_explode_16_a_large_assembly_takes_two_seconds_at_most() {
    let finer = |part: Part| part.finer().finer();
    let plate = |from: f64| finer(block([300.0, 160.0], [from, from + 2.0]));
    let layer = |from: f64| {
        let post = finer(ring(9.0, 4.0, [from, from + 1.0]).and(&ring(6.0, 4.0, [from + 1.0, from + 6.0])));
        (0..98)
            .map(move |at| post.like().at([f64::from(at % 14) * 21.0 - 136.5, f64::from(at / 14) * 21.0 - 63.0, 0.0]))
    };
    let mut parts = vec![plate(0.0).grounded(), plate(8.0), plate(16.0), plate(18.0)];
    parts.extend(layer(2.0).chain(layer(10.0)));
    let joints: Vec<Joint> = (1..parts.len()).map(|child| (usize::from(child >= 102), child, Z)).collect();
    let triangles: usize = parts.iter().map(|part| part.mesh.indices.len() / 3).sum();
    assert_eq!((parts.len(), triangles), (200, 2_433_024));

    let started = Instant::now();
    let found = ways(&parts, &joints);
    let duration = started.elapsed();
    assert_eq!(moved(&found), 199);
    assert!(duration < Duration::from_secs(2), "{duration:?}");
}
