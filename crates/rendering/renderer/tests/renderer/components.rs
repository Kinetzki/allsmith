use std::{
    collections::HashSet,
    sync::{Arc, Weak},
};

use allsmith_mesh_data::{ColorRun, IndexRange, Mesh, SceneBody, SceneShape, ShapeKey, decode_scene, encode_scene};
use allsmith_renderer::{Pick, PickKind, Projection, StandardView, ViewSpec, Viewport};

use crate::support::{
    Picture, assert_color, board_with_components, body, cuboid, linear, mountings, moved, over, plate, renderer,
    taken_apart,
};

const RED: [u8; 3] = [200, 52, 52];
const BLUE: [u8; 3] = [52, 52, 200];
/// What a level face of these colours looks like from above. Worked out by hand from the light in the shader.
const RED_FROM_ABOVE: [u8; 4] = [202, 58, 58, 255];
const BLUE_FROM_ABOVE: [u8; 4] = [58, 58, 202, 255];
const GREEN_FROM_ABOVE: [u8; 4] = [58, 162, 58, 255];
const COLORS: [[u8; 3]; 6] = [RED, [52, 160, 52], BLUE, [30, 30, 30], [120, 60, 140], [220, 200, 90]];
const SELECTED_FACE: [u8; 4] = [28, 126, 242, 153];
const HOVER_FACE: [u8; 4] = [255, 176, 46, 115];

fn showing(bodies: Vec<SceneBody>, from: StandardView) -> Viewport {
    let mut viewport = Viewport::default();
    viewport.resize(400.0, 400.0, 1.0);
    viewport.set_scene(bodies).unwrap();
    viewport.set_standard_view(from);
    viewport
}

fn photograph(viewport: &Viewport) -> Picture {
    Picture::decode(&renderer().render_viewport(viewport).expect("the viewport renders"))
}

fn colored(mut body: SceneBody, colors: &[[u8; 3]]) -> SceneBody {
    body.shape = Arc::new(SceneShape::with_face_colors(body.shape.mesh().clone(), colors));
    body
}

/// With colours that go through the triangles of the body, each for so many of them.
fn painted(mut body: SceneBody, colors: &[([u8; 3], u32)]) -> SceneBody {
    let colors = colors.iter().map(|&(color, triangles)| ColorRun { color, triangles }).collect();
    body.shape = Arc::new(SceneShape::new(body.shape.mesh().clone(), colors));
    body
}

/// Shifts `body` and gives it another name.
fn another(id: &str, body: &SceneBody, by: [f32; 3]) -> SceneBody {
    moved(SceneBody { id: id.to_owned(), ..body.clone() }, by)
}

#[test]
#[ignore = "slow"]
fn t_render_08_components_stand_in_their_places_with_the_colours_of_their_faces() {
    let board = board_with_components(2);
    let mut plain = vec![plate()];
    plain.extend(board[1..].iter().flat_map(taken_apart));
    let below = ViewSpec::Look {
        eye: [-150.0, -200.0, -180.0],
        target: [80.0, 55.0, 0.0],
        up: [0.0, 0.0, 1.0],
        projection: Projection::Perspective,
    };
    let fit = |from| ViewSpec::Fit { from, projection: Projection::Orthographic };
    for view in [fit(StandardView::Top), fit(StandardView::Bottom), fit(StandardView::Isometric), below] {
        let [shared, plain, bare] = [&board[..], &plain, &board[..1]]
            .map(|scene| Picture::decode(&renderer().render_png(scene, &view, 1600, 1100).unwrap()));
        let covered = shared.difference_beyond(2, &bare);
        assert!(covered > 0.03, "{view:?}: components cover only {covered}");
        // A sample at the rim of a triangle can fall to either side of it.
        let off = shared.difference_beyond(2, &plain);
        assert!(off < 0.0005, "{view:?}: {off} of the picture is different");
    }
}

#[test]
fn t_render_08_components_are_found_where_they_stand() {
    let mut viewport = showing(board_with_components(2), StandardView::Top);
    viewport.resize(1600.0, 1100.0, 1.0);
    for (from, is_below) in [(StandardView::Top, false), (StandardView::Bottom, true)] {
        viewport.set_standard_view(from);
        let matrix = viewport.view_projection().map(f64::from);
        for mounting in mountings().iter().filter(|mounting| mounting.is_below == is_below) {
            let [x, y] = mounting.at.map(f64::from);
            let clip = |row: usize| matrix[row] * x + matrix[4 + row] * y + matrix[12 + row];
            let pick = viewport.pick((clip(0) + 1.0) * 800.0, (1.0 - clip(1)) * 550.0);
            assert_eq!(pick.map(|pick| pick.body), Some(mounting.id.clone()), "{from:?}");
        }
    }
}

/// Every body comes with a copy of its own, as if each had been made for itself.
#[test]
fn t_render_08_a_shape_is_held_once_and_as_long_as_a_body_has_it() {
    let copied = |mut body: SceneBody| {
        body.shape = Arc::new(SceneShape::clone(&body.shape));
        body
    };
    let board: Vec<SceneBody> = board_with_components(2).into_iter().map(copied).collect();
    let mut shapes: Vec<Weak<SceneShape>> = board.iter().map(|body| Arc::downgrade(&body.shape)).collect();
    let mut keys: Vec<ShapeKey> = board.iter().map(|body| body.shape.key()).collect();
    let first = board[1].clone();
    let users: Vec<String> =
        board.iter().filter(|body| body.shape.key() == first.shape.key()).map(|body| body.id.clone()).collect();
    assert!(users.len() >= 7);
    let mut viewport = showing(board, StandardView::Top);
    keys.sort_by_key(|key| key.0);
    keys.dedup();
    assert_eq!(keys.len(), 41);

    let one_more = copied(another("component-0", &first, [1.0, 0.0, 0.0]));
    shapes.push(Arc::downgrade(&one_more.shape));
    drop(first);
    let held = |shapes: &[Weak<SceneShape>]| shapes.iter().filter(|shape| shape.strong_count() > 0).count();
    viewport.update_bodies(vec![one_more]).unwrap();
    assert_eq!(held(&shapes), 41);
    assert!(keys.iter().all(|key| viewport.shape(*key).is_some_and(|shape| shape.key() == *key)));

    for (index, id) in users.iter().enumerate() {
        assert_eq!(held(&shapes), 41, "{index} of {} are gone", users.len());
        viewport.remove_body(id);
    }
    assert_eq!(held(&shapes), 40);
    viewport.set_scene(Vec::new()).unwrap();
    assert_eq!(held(&shapes), 0);
    assert!(keys.iter().all(|key| viewport.shape(*key).is_none()));
}

#[test]
fn an_update_can_refer_to_the_shape_of_a_body_that_is_about_to_go() {
    let old = colored(body("old", cuboid([20.0; 3])), &COLORS);
    let update = encode_scene(&[another("new", &old, [100.0, 0.0, 0.0])], &HashSet::from([old.shape.key()]));
    let mut viewport = showing(vec![old], StandardView::Top);
    let bodies = decode_scene(&update, |key| viewport.shape(key)).unwrap();
    viewport.update_bodies(bodies).unwrap();
    viewport.remove_body("old");
    viewport.fit();
    assert_eq!(viewport.pick(200.0, 200.0), Some(Pick { body: "new".to_owned(), kind: PickKind::Face, index: 5 }));
    viewport.remove_body("new");
    assert!(decode_scene(&update, |key| viewport.shape(key)).is_err(), "nobody has the shape any more");
}

#[test]
fn t_render_32_a_shape_whose_colours_do_not_fit_its_triangles_is_refused_and_changes_nothing() {
    let good = colored(body("part", cuboid([20.0; 3])), &COLORS);
    let mut viewport = showing(vec![good.clone()], StandardView::Top);
    let before = photograph(&viewport);
    let too_many = u32::MAX;
    for colors in [&[(RED, 11)][..], &[(RED, 13)], &[(RED, 6), (BLUE, 5)], &[(RED, 0)], &[(RED, too_many), (BLUE, 13)]]
    {
        let bad = painted(good.clone(), colors);
        let unseen = moved(body("other", cuboid([5.0; 3])), [40.0, 0.0, 0.0]);
        let error = viewport.update_bodies(vec![unseen.clone(), bad.clone()]).unwrap_err().to_string();
        let colored: u64 = colors.iter().map(|(_, triangles)| u64::from(*triangles)).sum();
        assert_eq!(error, format!("mesh part is damaged: colors for {colored} triangles instead of 12"));
        assert_eq!(photograph(&viewport).difference(&before), 0.0);
        assert!([unseen, bad].iter().all(|body| viewport.shape(body.shape.key()).is_none()), "nothing is kept");
    }
}

#[test]
fn faces_that_share_vertices_keep_their_own_colours() {
    let mesh = Mesh {
        positions: vec![0.0, 0.0, 0.0, 20.0, 0.0, 0.0, 20.0, 20.0, 0.0, 0.0, 20.0, 0.0],
        normals: [0.0, 0.0, 1.0].repeat(4),
        indices: vec![0, 1, 2, 0, 2, 3],
        faces: vec![IndexRange { start: 0, count: 3 }, IndexRange { start: 3, count: 3 }],
        ..Mesh::default()
    };
    let square = colored(body("square", mesh), &[RED, BLUE]);
    let mut viewport = showing(vec![square], StandardView::Top);
    // The common side runs from the lower left corner to the upper right one.
    let (right_half, left_half) = ((260, 240), (140, 160));
    let picture = photograph(&viewport);
    assert_color(&picture, right_half, RED_FROM_ABOVE);
    assert_color(&picture, left_half, BLUE_FROM_ABOVE);
    assert_color(&picture, (205, 200), RED_FROM_ABOVE);
    assert_color(&picture, (194, 200), BLUE_FROM_ABOVE);

    let pick = |index| Pick { body: "square".to_owned(), kind: PickKind::Face, index };
    viewport.set_highlight(None, vec![pick(1)]);
    let selected = photograph(&viewport);
    assert_color(&selected, right_half, RED_FROM_ABOVE);
    assert_color(&selected, left_half, over(SELECTED_FACE, BLUE_FROM_ABOVE));
}

/// Like the front of a board, which has its paint on several levels.
#[test]
fn t_render_32_a_face_can_have_several_colours_and_stays_one_thing_to_click_and_to_light() {
    let square = |[left, bottom]: [f32; 2], [right, top]: [f32; 2], z: f32| {
        [[left, bottom, z], [right, bottom, z], [right, top, z], [left, top, z]]
    };
    let squares = [
        square([0.0, 0.0], [20.0, 20.0], -0.02),
        square([2.0, 2.0], [9.0, 18.0], -0.01),
        square([11.0, 2.0], [18.0, 18.0], 0.0),
    ];
    let mesh = Mesh {
        positions: squares.as_flattened().as_flattened().to_vec(),
        normals: [0.0, 0.0, 1.0].repeat(12),
        indices: [0, 4, 8].iter().flat_map(|first| [0, 1, 2, 0, 2, 3].map(|corner| first + corner)).collect(),
        faces: vec![IndexRange { start: 0, count: 18 }],
        ..Mesh::default()
    };
    let plain = body("face", mesh);
    // Where the green, the left and the right square can be seen from above.
    let places = [(200, 200), (120, 200), (280, 200)];
    let green = [52, 160, 52];
    let cases = [
        (
            painted(plain.clone(), &[(green, 2), (RED, 2), (BLUE, 2)]),
            [GREEN_FROM_ABOVE, RED_FROM_ABOVE, BLUE_FROM_ABOVE],
        ),
        (painted(plain, &[(RED, 6)]), [RED_FROM_ABOVE; 3]),
    ];
    for (face, expected) in cases {
        let mut viewport = showing(vec![face], StandardView::Top);
        let picture = photograph(&viewport);
        let pick = Pick { body: "face".to_owned(), kind: PickKind::Face, index: 0 };
        for (place, color) in places.into_iter().zip(expected) {
            assert_color(&picture, place, color);
            assert_eq!(viewport.pick(place.0.into(), place.1.into()), Some(pick.clone()), "{place:?}");
        }
        viewport.set_highlight(None, vec![pick]);
        let selected = photograph(&viewport);
        for (place, color) in places.into_iter().zip(expected) {
            assert_color(&selected, place, over(SELECTED_FACE, color));
        }
    }
}

/// Components of a board share their shape, and the window does not know how many faces they have.
#[test]
fn a_highlighted_body_looks_like_one_whose_faces_are_all_highlighted() {
    let named = colored(body("named", cuboid([20.0; 3])), &COLORS);
    let other = another("other", &named, [40.0, 0.0, 0.0]);
    let mut viewport = showing(vec![named, other], StandardView::Isometric);
    let plain = photograph(&viewport);
    let pick = |body: &str, kind, index| Pick { body: body.to_owned(), kind, index };
    for name in ["named", "other"] {
        viewport.set_highlight(None, (0..6).map(|index| pick(name, PickKind::Face, index)).collect());
        let one_by_one = photograph(&viewport);
        assert!(one_by_one.difference(&plain) > 0.05, "{name}");
        // The index of a whole body means nothing.
        for index in [0, 7] {
            viewport.set_highlight(None, vec![pick(name, PickKind::Body, index), pick("nobody", PickKind::Body, 0)]);
            assert_eq!(photograph(&viewport).difference(&one_by_one), 0.0, "{name}");
        }
        viewport.set_highlight(Some(pick(name, PickKind::Body, 0)), Vec::new());
        let hovered = photograph(&viewport);
        let mut seen = 0;
        for (x, y) in (0..400).step_by(10).flat_map(|x| (0..400).step_by(10).map(move |y| (x, y))) {
            let under = viewport.pick(x.into(), y.into());
            let expected = match under.filter(|pick| pick.kind == PickKind::Face) {
                Some(face) if face.body == name => over(HOVER_FACE, plain.at(x, y)),
                Some(_) => plain.at(x, y),
                None => continue,
            };
            seen += 1;
            assert_color(&hovered, (x, y), expected);
        }
        assert!(seen > 100, "only {seen} places are on faces");
    }
    viewport.set_highlight(Some(pick("nobody", PickKind::Body, 0)), Vec::new());
    assert_eq!(photograph(&viewport).difference(&plain), 0.0);
}

#[test]
fn a_shape_without_colours_of_its_own_takes_those_of_its_bodies() {
    let plain = body("left", cuboid([20.0; 3]));
    let own = colored(plain.clone(), &[BLUE; 6]);
    let mut bodies = [
        plain.clone(),
        another("middle", &plain, [40.0, 0.0, 0.0]),
        another("right", &own, [80.0, 0.0, 0.0]),
        another("far right", &own, [120.0, 0.0, 0.0]),
    ];
    for (body, color) in bodies.iter_mut().zip([RED, BLUE, RED, [0; 3]]) {
        body.color = linear(color, 1.0);
    }
    // From 0 to 140 mm the scene covers 86 % of the picture.
    let x = |millimetres: f64| (200.0 + (millimetres - 70.0) / 140.0 * 344.0) as u32;
    let picture = photograph(&showing(bodies.to_vec(), StandardView::Top));
    for (center, expected) in
        [(10.0, RED_FROM_ABOVE), (50.0, BLUE_FROM_ABOVE), (90.0, BLUE_FROM_ABOVE), (130.0, BLUE_FROM_ABOVE)]
    {
        assert_color(&picture, (x(center), 200), expected);
    }
}

/// Of a translucent body the near faces lie over the far ones, whatever their order in the mesh.
#[test]
#[ignore = "slow"]
fn t_render_08_the_alpha_of_a_body_counts_for_faces_with_colours() {
    let mut block = colored(body("block", cuboid([20.0; 3])), &COLORS);
    block.color = [1.0, 1.0, 1.0, 0.5];
    let mut mirrored = block.clone();
    mirrored.transform[0] = -1.0;
    for body in [block, mirrored] {
        for from in [StandardView::Top, StandardView::Bottom, StandardView::Isometric] {
            let shared = photograph(&showing(vec![body.clone()], from));
            let plain = photograph(&showing(taken_apart(&body), from));
            // None of these is close to an edge, because only the whole body has lines there.
            for (x, y) in [(120, 230), (280, 230), (190, 110), (150, 200), (260, 185)] {
                assert_color(&shared, (x, y), plain.at(x, y));
            }
        }
    }
}
