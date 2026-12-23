//! Where faces come from decides their names, so every operation must explain its faces.

#[allow(dead_code)]
mod shapes;

use std::collections::{BTreeMap, BTreeSet};

use allsmith_occt_bridge::{
    Built, Frame, Loop, Region, Relation, Segment, SegmentKind, extrude, loft, path, profile, revolve, shell, sweep,
};
use shapes::{GROUND, arc, assert_volume, block, line, polygon, rectangle};

type Explained = BTreeMap<u32, Vec<(Relation, u32, u32, Vec<u32>)>>;

/// The origins by face. Fails unless every face has at least one.
fn explained(built: &Built) -> Explained {
    let mut faces: Explained = BTreeMap::new();
    for o in &built.origins {
        faces.entry(o.face).or_default().push((o.relation, o.operand, o.source, o.around.clone()));
    }
    assert_eq!(faces.len(), built.shape.faces().unwrap().len(), "{faces:?}");
    faces
}

fn count(built: &Built, relation: Relation) -> usize {
    explained(built).values().filter(|origins| origins.iter().any(|origin| origin.0 == relation)).count()
}

#[test]
fn extruded_faces_are_explained() {
    let made = block(10.0, 20.0, 30.0);
    assert_eq!([Relation::FromEdge, Relation::Start, Relation::End].map(|r| count(&made, r)), [4, 1, 1]);
}

#[test]
fn a_profile_touching_the_axis_revolves_into_a_disc() {
    let half = profile(&GROUND, &[rectangle(5.0, 2.0)]).unwrap();
    let disc = revolve(&half.shape, [0.0; 3], [0.0, 1.0, 0.0], 360.0).unwrap();
    assert_volume(&disc.shape, std::f64::consts::PI * 25.0 * 2.0);
    assert_eq!(disc.shape.faces().unwrap().len(), 3);
    assert_eq!(count(&disc, Relation::FromEdge), 3);

    let quarter = revolve(&half.shape, [0.0; 3], [0.0, 1.0, 0.0], 90.0).unwrap();
    assert_volume(&quarter.shape, std::f64::consts::PI * 25.0 * 2.0 / 4.0);
    assert_eq!([Relation::FromEdge, Relation::Start, Relation::End].map(|r| count(&quarter, r)), [3, 1, 1]);
}

#[test]
fn swept_faces_tell_which_path_curve_they_follow() {
    let side = Frame { origin: [0.0; 3], x_direction: [1.0, 0.0, 0.0], normal: [0.0, -1.0, 0.0] };
    let start = polygon(&[[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]);
    let start = profile(&GROUND, &[start]).unwrap().shape;
    // Up 10, a quarter turn of radius 5 towards +X, then 10 further.
    let mut turn = arc([5.0, 10.0], 5.0, [0.0, 10.0], [5.0, 15.0]);
    turn.clockwise = true;
    let spine = path(&side, &[line([0.0, 0.0], [0.0, 10.0]), turn, line([5.0, 15.0], [15.0, 15.0])]).unwrap();
    let made = sweep(&start, &spine).unwrap();
    assert_volume(&made.shape, 4.0 * (20.0 + 5.0 * std::f64::consts::FRAC_PI_2));

    let faces = made.shape.faces().unwrap();
    assert_eq!(faces.len(), 4 * 3 + 2);
    let mut seen = Vec::new();
    for (face, origins) in explained(&made) {
        for (relation, _, source, along) in origins.iter().filter(|origin| origin.0 == Relation::FromEdge) {
            let [segment] = along[..] else { panic!("{relation:?} of {source} has no single path curve: {along:?}") };
            seen.push((*source, segment));
            let [x, _, z] = faces[face as usize].origin;
            // The turn's round sides have their axis at x = 5, z = 10.
            let expected = if z < 9.0 {
                0
            } else if x > 6.0 {
                2
            } else {
                1
            };
            assert_eq!(segment, expected, "at {x} {z}");
        }
    }
    seen.sort_unstable();
    let all: Vec<(u32, u32)> = (0..4).flat_map(|source| (0..3).map(move |segment| (source, segment))).collect();
    assert_eq!(seen, all);
}

#[test]
fn a_closed_path_sweeps_a_ring() {
    let circle = |radius: f64| Segment {
        kind: SegmentKind::Circle,
        start: [radius, 0.0],
        end: [radius, 0.0],
        center: [0.0; 2],
        radius,
        clockwise: false,
    };
    let across = Frame { origin: [10.0, 0.0, 0.0], x_direction: [1.0, 0.0, 0.0], normal: [0.0, 1.0, 0.0] };
    let dot = profile(&across, &[Region { loops: vec![Loop { segments: vec![circle(2.0)] }] }]).unwrap();
    let ring = sweep(&dot.shape, &path(&GROUND, &[circle(10.0)]).unwrap()).unwrap();
    assert_volume(&ring.shape, 2.0 * std::f64::consts::PI.powi(2) * 10.0 * 4.0);
    assert_eq!(count(&ring, Relation::FromEdge), ring.shape.faces().unwrap().len());
}

#[test]
fn lofted_faces_come_from_an_edge_of_a_profile() {
    let above = Frame { origin: [0.0, 0.0, 10.0], ..GROUND };
    let square = |half: f64| polygon(&[[-half, -half], [half, -half], [half, half], [-half, half]]);
    let sections = [profile(&GROUND, &[square(5.0)]).unwrap().shape, profile(&above, &[square(3.0)]).unwrap().shape];
    let made = loft(&sections, true).unwrap();
    // A frustum: h/3 (A + B + sqrt(A B)).
    assert_volume(&made.shape, 10.0 / 3.0 * (100.0 + 36.0 + 60.0));
    assert_eq!([Relation::FromEdge, Relation::Start, Relation::End].map(|r| count(&made, r)), [4, 1, 1]);
}

#[test]
fn each_side_of_a_ruled_loft_comes_from_the_two_profiles_beside_it() {
    let sections = [(0.0, 5.0), (10.0, 3.0), (20.0, 5.0)].map(|(z, half)| {
        let square = polygon(&[[-half, -half], [half, -half], [half, half], [-half, half]]);
        profile(&Frame { origin: [0.0, 0.0, z], ..GROUND }, &[square]).unwrap().shape
    });
    let made = loft(&sections, true).unwrap();
    assert_volume(&made.shape, 2.0 * 10.0 / 3.0 * (100.0 + 36.0 + 60.0));
    let faces = made.shape.faces().unwrap();
    assert_eq!(faces.len(), 2 * 4 + 2);
    for (face, origins) in explained(&made) {
        let sides = origins.iter().filter(|origin| origin.0 == Relation::FromEdge);
        let profiles: BTreeSet<u32> = sides.map(|origin| origin.1).collect();
        let height = faces[face as usize].origin[2];
        let expected = match height {
            1.0..9.0 => vec![0, 1],
            11.0..19.0 => vec![1, 2],
            _ => vec![],
        };
        assert_eq!(profiles.into_iter().collect::<Vec<u32>>(), expected, "at height {height}");
    }
}

#[test]
fn a_shell_explains_inner_walls_and_rims() {
    let block = block(10.0, 20.0, 30.0).shape;
    let top = block.faces().unwrap().iter().position(|face| face.direction[2] > 0.5).unwrap() as u32;
    let made = shell(&block, &[top], 1.0).unwrap();
    assert_volume(&made.shape, 6000.0 - 8.0 * 18.0 * 29.0);
    let faces = explained(&made);
    let inner = faces.values().flatten().filter(|origin| origin.0 == Relation::FromFace).count();
    assert_eq!((faces.len(), inner), (5 + 5 + 1, 5), "{faces:?}");
}

#[test]
fn a_block_can_be_extruded_downwards() {
    let outline = profile(&GROUND, &[rectangle(2.0, 3.0)]).unwrap().shape;
    let made = extrude(&outline, [0.0, 0.0, -4.0]).unwrap();
    assert_volume(&made.shape, 24.0);
    let measures = made.shape.measure().unwrap();
    assert!((measures.bounds_min[2] + 4.0).abs() < 1e-9 && measures.bounds_max[2].abs() < 1e-9);
}
