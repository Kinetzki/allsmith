//! Shapes of components: STEP files with colours, and bodies that keep their triangles.

#[allow(dead_code)]
mod shapes;

use allsmith_occt_bridge::{
    BodyPair, Meshed, PlacedShape, Shape, bounds, near_bodies, read_colored_step, read_meshed, stored_mesh,
    transformed, write_meshed, write_step,
};
use shapes::{IDENTITY, assert_volume, block, volume};

const AS_IT_IS: [f64; 3] = [1.0; 3];

fn meshed(shape: &Shape) -> Meshed {
    Meshed::new(shape, 0.05, 30.0).unwrap()
}

fn moved(by: [f64; 3]) -> [f64; 12] {
    let [x, y, z] = by;
    [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, y, 0.0, 0.0, 1.0, z]
}

/// A plain congruential sequence: random enough, and the same in every run.
fn noise() -> Vec<u8> {
    (0..100_000_u64).map(|i| (i.wrapping_mul(6_364_136_223_846_793_005) >> 56) as u8).collect()
}

fn step_of(shapes: &[(&Shape, [f64; 3])]) -> Vec<u8> {
    let placed = |(shape, at): &(&Shape, [f64; 3])| PlacedShape {
        shape: (*shape).clone(),
        name: "part".into(),
        matrix: moved(*at),
    };
    write_step(&shapes.iter().map(placed).collect::<Vec<_>>()).unwrap()
}

#[test]
fn t_occt_03_bytes_that_are_no_shape_are_an_error_and_the_process_lives_on() {
    for (name, bytes) in [("empty", vec![]), ("random", noise())] {
        let colored = read_colored_step(&bytes, AS_IT_IS).err().unwrap_or_else(|| panic!("{name} read as STEP"));
        let stored = read_meshed(&bytes).err().unwrap_or_else(|| panic!("{name} read as stored bodies"));
        assert!(!colored.to_string().is_empty() && !stored.to_string().is_empty());
    }
    assert_volume(&block(1.0, 2.0, 3.0).shape, 6.0);
}

#[test]
fn t_occt_03_stored_bodies_that_are_cut_off_are_an_error() {
    let whole = write_meshed(&[meshed(&block(1.0, 2.0, 3.0).shape)]).unwrap();
    for tenth in 1..10 {
        assert!(read_meshed(&whole[..whole.len() * tenth / 10]).is_err(), "cut off after {tenth}0 %");
    }
    assert_eq!(read_meshed(&whole).unwrap().len(), 1);
}

#[test]
fn what_has_no_colour_is_grey_and_a_scale_stretches_everything_about_the_origin() {
    let block = block(1.0, 2.0, 3.0).shape;
    let step = step_of(&[(&block, [0.0; 3]), (&block, [10.0, 0.0, 0.0])]);
    for (scale, corner) in
        [(AS_IT_IS, [11.0, 2.0, 3.0]), ([2.0; 3], [22.0, 4.0, 6.0]), ([2.0, 3.0, 0.5], [22.0, 6.0, 1.5])]
    {
        let content = read_colored_step(&step, scale).unwrap();
        assert_eq!((content.solids.len(), content.left_out), (2, 0));
        assert_eq!(content.colors, [[153; 3]; 12]);
        for solid in &content.solids {
            assert_volume(solid, 6.0 * scale.iter().product::<f64>());
        }
        let ends = content.solids.iter().map(|solid| solid.measure().unwrap().bounds_max);
        let furthest = ends.fold([f64::MIN; 3], |most, end| [0, 1, 2].map(|i| end[i].max(most[i])));
        assert!((0..3).all(|i| (furthest[i] - corner[i]).abs() < 1e-6), "{scale:?}: {furthest:?}");
    }
}

#[test]
fn a_mirrored_component_keeps_a_volume_above_nothing() {
    let block = block(1.0, 2.0, 3.0).shape;
    let step = step_of(&[(&block, [10.0, 0.0, 0.0])]);
    for scale in [[-1.0; 3], [-1.0, 1.0, 1.0]] {
        let content = read_colored_step(&step, scale).unwrap();
        assert_volume(&content.solids[0], 6.0);
        let measures = content.solids[0].measure().unwrap();
        assert!((measures.bounds_min[0] + 11.0).abs() < 1e-6, "{measures:?}");
    }
}

#[test]
fn triangles_are_kept_in_a_copy() {
    let block = block(1.0, 2.0, 3.0).shape;
    let before = block.tessellate(0.1, 15.0).unwrap();
    let body = meshed(&block);
    let mesh = stored_mesh(&[body.clone(), body.clone()]).unwrap();
    assert_eq!((mesh.faces.len(), mesh.indices.len()), (12, 2 * 12 * 3));
    assert!(mesh.edges.is_empty() && mesh.edge_positions.is_empty());
    assert_eq!(block.tessellate(0.1, 15.0).unwrap(), before);
    assert_eq!(stored_mesh(&[body.clone(), body.clone()]).unwrap(), mesh);

    let plain = body.plain().unwrap();
    assert_eq!((plain.face_count(), volume(&plain)), (6, volume(&block)));
    plain.tessellate(0.1, 15.0).unwrap();
    assert_eq!(stored_mesh(&[body.clone(), body]).unwrap(), mesh);
}

#[test]
fn stored_bodies_come_back_with_their_triangles_and_places() {
    let block = block(1.0, 2.0, 3.0).shape;
    let beside = transformed(&block, &moved([5.0, 0.0, 0.0])).unwrap().shape;
    let bodies = [meshed(&block), meshed(&beside)];
    let back = read_meshed(&write_meshed(&bodies).unwrap()).unwrap();
    assert_eq!(back.len(), 2);
    assert_eq!(stored_mesh(&back).unwrap(), stored_mesh(&bodies).unwrap());
    let bounds = back[1].plain().unwrap().measure().unwrap().bounds_min;
    assert!((0..3).all(|i| (bounds[i] - [5.0, 0.0, 0.0][i]).abs() < 1e-9), "{bounds:?}");
}

#[test]
fn a_box_holds_all_bodies() {
    let block = block(1.0, 2.0, 3.0).shape;
    let beside = transformed(&block, &moved([5.0, 0.0, 0.0])).unwrap().shape;
    let around = bounds(&[meshed(&block), meshed(&beside)]).unwrap();
    for (axis, end) in [6.0, 2.0, 3.0].into_iter().enumerate() {
        assert!((-0.11..=0.0).contains(&around.min[axis]), "{around:?}");
        assert!((end..=end + 0.11).contains(&around.max[axis]), "{around:?}");
    }
    assert!(bounds(&[]).is_err());
}

/// The first part is a block of 10 x 10 x 10 mm and one of 1 x 1 x 1 mm at x = 20.
#[test]
fn near_and_contained_bodies_are_found() {
    let small = block(1.0, 1.0, 1.0).shape;
    let first =
        [meshed(&block(10.0, 10.0, 10.0).shape), meshed(&transformed(&small, &moved([20.0, 0.0, 0.0])).unwrap().shape)];
    let second = [meshed(&small)];
    for (name, at, expected) in [
        ("apart", [50.0, 0.0, 0.0], vec![]),
        ("just beyond the tolerance", [10.3, 0.0, 0.0], vec![]),
        ("within the tolerance", [10.1, 0.0, 0.0], vec![0]),
        ("touching", [10.0, 0.0, 0.0], vec![0]),
        ("inside", [5.0, 5.0, 5.0], vec![0]),
        ("at the other body", [20.5, 0.0, 0.0], vec![1]),
    ] {
        let found = near_bodies(&first, &second, &moved(at), 0.2).unwrap();
        let there: Vec<BodyPair> = expected.iter().map(|body| BodyPair { first: *body, second: 0 }).collect();
        assert_eq!(found, there, "{name}");
        let back = near_bodies(&second, &first, &moved(at.map(|x| -x)), 0.2).unwrap();
        let there: Vec<BodyPair> = expected.iter().map(|body| BodyPair { first: 0, second: *body }).collect();
        assert_eq!(back, there, "{name}, the other way round");
    }
    assert_eq!(near_bodies(&first, &[], &IDENTITY, 0.2).unwrap(), []);
}
