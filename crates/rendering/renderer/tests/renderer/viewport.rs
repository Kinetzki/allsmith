use std::{
    f32::consts::TAU,
    time::{Duration, Instant},
};

use allsmith_mesh_data::{IndexRange, Mesh, SceneBody};
use allsmith_renderer::{Pick, PickKind, Projection, StandardView, Viewport};

use crate::support::{body, cuboid, enclosure, moved, reshaped, ribs};

const SIZE: f64 = 400.0;
const PROJECTIONS: [Projection; 2] = [Projection::Orthographic, Projection::Perspective];

fn showing(bodies: Vec<SceneBody>, view: StandardView, projection: Projection) -> Viewport {
    let mut viewport = Viewport::default();
    viewport.resize(SIZE, SIZE, 1.0);
    viewport.set_scene(bodies).unwrap();
    viewport.set_projection(projection);
    viewport.set_standard_view(view);
    viewport
}

fn cube() -> SceneBody {
    body("cube", cuboid([20.0; 3]))
}

/// Projects a model point the way an overlay does: screen x, screen y and depth.
fn project(viewport: &Viewport, point: [f64; 3]) -> [f64; 3] {
    let matrix = viewport.view_projection().map(f64::from);
    let row = |row: usize| (0..3).map(|axis| matrix[axis * 4 + row] * point[axis]).sum::<f64>() + matrix[12 + row];
    let w = row(3);
    [(row(0) / w + 1.0) / 2.0 * SIZE, (1.0 - row(1) / w) / 2.0 * SIZE, row(2) / w]
}

fn near(a: [f64; 3], b: [f64; 2], tolerance: f64) -> bool {
    (a[0] - b[0]).abs() < tolerance && (a[1] - b[1]).abs() < tolerance
}

fn face(body: &str, index: u32) -> Option<Pick> {
    Some(Pick { body: body.to_owned(), kind: PickKind::Face, index })
}

fn edge(body: &str, index: u32) -> Option<Pick> {
    Some(Pick { body: body.to_owned(), kind: PickKind::Edge, index })
}

#[test]
fn t_render_02_the_face_under_the_cursor_is_picked() {
    let views = [
        (StandardView::Front, 0),
        (StandardView::Right, 1),
        (StandardView::Back, 2),
        (StandardView::Left, 3),
        (StandardView::Bottom, 4),
        (StandardView::Top, 5),
    ];
    for projection in PROJECTIONS {
        for (view, expected) in views {
            let viewport = showing(vec![cube()], view, projection);
            assert_eq!(viewport.pick(200.0, 200.0), face("cube", expected), "{view:?}, {projection:?}");
            assert_eq!(viewport.pick(5.0, 5.0), None, "{view:?}, {projection:?}");
        }
    }
}

#[test]
fn t_render_02_an_edge_wins_within_reach_and_the_nearer_of_two() {
    let viewport = showing(vec![cube()], StandardView::Front, Projection::Orthographic);
    // The cube covers 86 % of the picture: 28 to 372. Edge 8 is its front left upright, exactly in front of edge 11.
    for (x, expected) in [(28.0, edge("cube", 8)), (32.0, edge("cube", 8)), (24.0, edge("cube", 8))] {
        assert_eq!(viewport.pick(x, 200.0), expected, "x = {x}");
    }
    assert_eq!(viewport.pick(35.0, 200.0), face("cube", 0));
    assert_eq!(viewport.pick(21.0, 200.0), None);
    assert_eq!(viewport.pick(200.0, 28.0), edge("cube", 4), "the front top edge");
}

#[test]
fn t_render_02_hidden_edges_are_not_picked() {
    for projection in PROJECTIONS {
        let viewport = showing(vec![cube()], StandardView::Isometric, projection);
        // The middle of the back left upright lies behind the top face.
        let [x, y, _] = project(&viewport, [0.0, 20.0, 10.0]);
        assert_eq!(viewport.pick(x, y), face("cube", 5), "{projection:?}");
        let [x, y, _] = project(&viewport, [20.0, 0.0, 10.0]);
        assert_eq!(viewport.pick(x, y), edge("cube", 9), "{projection:?}");
    }
}

#[test]
fn t_render_02_edges_behind_a_thin_wall_are_not_picked() {
    let views = [
        StandardView::Front,
        StandardView::Back,
        StandardView::Left,
        StandardView::Right,
        StandardView::Top,
        StandardView::Bottom,
        StandardView::Isometric,
    ];
    let (size, wall) = ([400.0, 300.0, 600.0], 1.5);
    for (view, projection) in views.iter().flat_map(|view| PROJECTIONS.map(|projection| (*view, projection))) {
        let viewport = showing([enclosure(size, wall), ribs(size, wall)].concat(), view, projection);
        for (x, y) in (0..40).flat_map(|column| (0..40).map(move |row| (column, row))) {
            let pick = viewport.pick(f64::from(x) * 10.0 + 4.0, f64::from(y) * 10.0 + 4.0);
            assert!(pick.as_ref().is_none_or(|pick| !pick.body.contains("rib")), "{view:?}, {projection:?}: {pick:?}");
        }
    }
}

#[test]
fn t_render_31_a_camera_that_is_set_again_shows_the_same_picture() {
    for projection in PROJECTIONS {
        let mut view = showing(vec![cube()], StandardView::Front, projection);
        view.orbit(37.0, -12.0);
        view.pan(20.0, 45.0);
        view.zoom(1.7, 120.0, 260.0);
        let mut other = showing(vec![cube()], StandardView::Top, Projection::Orthographic);
        assert_ne!(other.view_projection(), view.view_projection());
        other.set_camera(&view.camera()).unwrap();
        assert_eq!(other.view_projection(), view.view_projection(), "{projection:?}");
        for view in [&mut view, &mut other] {
            view.orbit(-5.0, 9.0);
            view.zoom(0.8, 10.0, 10.0);
        }
        assert_eq!(other.view_projection(), view.view_projection(), "{projection:?}, after it went on from there");
    }
}

#[test]
fn t_render_31_numbers_that_are_no_camera_change_nothing() {
    let mut viewport = showing(vec![cube()], StandardView::Isometric, Projection::Perspective);
    let (camera, before) = (viewport.camera(), viewport.view_projection());
    let with = |index: usize, number: f64| {
        let mut numbers = camera;
        numbers[index] = number;
        numbers.to_vec()
    };
    let [turn, height, projection] = [3, 7, 8];
    let refused = [
        ("nothing", vec![]),
        ("one too few", camera[1..].to_vec()),
        ("one too many", [&camera[..], &[1.0]].concat()),
        ("a place that is not a number", with(0, f64::NAN)),
        ("a turn that is not finite", with(turn, f64::INFINITY)),
        ("no turn", with(turn, 5.0)),
        ("a height of 0", with(height, 0.0)),
        ("a height below 0", with(height, -1.0)),
        ("a height without an end", with(height, f64::INFINITY)),
        ("no projection", with(projection, 0.5)),
    ];
    for (name, numbers) in refused {
        assert!(viewport.set_camera(&numbers).is_err(), "{name}");
        assert_eq!(viewport.view_projection(), before, "{name}");
    }
}

/// A plate with rows of small rings drawn on it, 200 in each, and every ring an edge of its own.
fn plate_with_rings(count: u32) -> Mesh {
    const PIECES: u32 = 16;
    let mut mesh = cuboid([100.0, 100.0, 2.0]);
    for ring in 0..count {
        let (x, y) = ((ring % 200) as f32 * 0.5 + 0.25, (ring / 200) as f32 + 0.5);
        mesh.edges.push(IndexRange { start: (mesh.edge_positions.len() / 3) as u32, count: PIECES + 1 });
        for piece in 0..=PIECES {
            let (sin, cos) = ((piece % PIECES) as f32 / PIECES as f32 * TAU).sin_cos();
            mesh.edge_positions.extend([x + 0.2 * cos, y + 0.2 * sin, 2.0]);
        }
    }
    mesh
}

#[test]
fn picking_stays_quick_when_a_detailed_body_is_a_few_pixels_large() {
    let plate = body("plate", plate_with_rings(20_000));
    let mut viewport = showing(vec![plate], StandardView::Isometric, Projection::Orthographic);
    viewport.zoom(0.02, 200.0, 200.0);
    let start = Instant::now();
    assert!(viewport.pick(200.0, 200.0).is_some());
    let spent = start.elapsed();
    assert!(spent < Duration::from_secs(2), "{spent:?}");
}

#[test]
fn t_render_02_the_nearest_of_several_placed_bodies_is_picked() {
    let mut turned = moved(cube(), [100.0, 0.0, 0.0]);
    turned.id = "turned".to_owned();
    // A quarter turn around Z: the local right face (+X) now looks along +Y, the local front face (-Y) along +X.
    turned.transform[..8].copy_from_slice(&[0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0]);
    let mut behind = moved(cube(), [0.0, 50.0, 0.0]);
    behind.id = "behind".to_owned();
    let bodies = || vec![behind.clone(), cube(), turned.clone()];
    for projection in PROJECTIONS {
        let front = showing(bodies(), StandardView::Front, projection);
        let at = |viewport: &Viewport, point| {
            let [x, y, _] = project(viewport, point);
            viewport.pick(x, y)
        };
        assert_eq!(at(&front, [10.0, 0.0, 10.0]), face("cube", 0));
        assert_eq!(at(&front, [90.0, 0.0, 10.0]), face("turned", 3));
        let back = showing(bodies(), StandardView::Back, projection);
        assert_eq!(at(&back, [10.0, 70.0, 10.0]), face("behind", 2));
        assert_eq!(at(&back, [90.0, 20.0, 10.0]), face("turned", 1));
    }
}

#[test]
fn t_render_02_removed_and_replaced_bodies_are_picked_as_they_are_now() {
    let mut viewport = showing(vec![cube()], StandardView::Front, Projection::Orthographic);
    viewport.update_bodies(vec![moved(body("lid", cuboid([20.0, 1.0, 20.0])), [0.0, -5.0, 0.0])]).unwrap();
    assert_eq!(viewport.pick(200.0, 200.0), face("lid", 0));
    viewport.remove_body("lid");
    assert_eq!(viewport.pick(200.0, 200.0), face("cube", 0));
    viewport.remove_body("cube");
    assert_eq!(viewport.pick(200.0, 200.0), None);
}

#[test]
fn t_render_04_a_damaged_body_leaves_the_shown_scene_alone() {
    let mut viewport = showing(vec![cube()], StandardView::Front, Projection::Orthographic);
    let bad = reshaped(cube(), |mesh| mesh.indices[3] = 1000);
    assert!(viewport.set_scene(vec![bad.clone()]).is_err());
    assert!(viewport.update_bodies(vec![body("new", cuboid([1.0; 3])), bad]).is_err());
    assert_eq!(viewport.pick(200.0, 200.0), face("cube", 0));
    viewport.remove_body("cube");
    assert_eq!(viewport.pick(200.0, 200.0), None, "nothing of the failed update was added");
}

#[test]
fn standard_views_show_the_axes_the_usual_way() {
    // Screen directions of +X, +Y and +Z, with y pointing down.
    let cases = [
        (StandardView::Front, [[1, 0], [0, 0], [0, -1]]),
        (StandardView::Back, [[-1, 0], [0, 0], [0, -1]]),
        (StandardView::Left, [[0, 0], [-1, 0], [0, -1]]),
        (StandardView::Right, [[0, 0], [1, 0], [0, -1]]),
        (StandardView::Top, [[1, 0], [0, -1], [0, 0]]),
        (StandardView::Bottom, [[1, 0], [0, 1], [0, 0]]),
    ];
    for (view, expected) in cases {
        let viewport = showing(vec![cube()], view, Projection::Orthographic);
        let origin = project(&viewport, [0.0; 3]);
        for (axis, expected) in expected.into_iter().enumerate() {
            let mut point = [0.0; 3];
            point[axis] = 1.0;
            let [x, y, _] = project(&viewport, point);
            let direction = [x - origin[0], y - origin[1]].map(|v| if v.abs() < 1e-3 { 0 } else { v.signum() as i32 });
            assert_eq!(direction, expected, "{view:?}, axis {axis}");
        }
    }
}

#[test]
fn fitting_shows_every_corner_between_the_clip_planes() {
    for size in [1.0_f32, 200.0, 10_000.0] {
        for projection in PROJECTIONS {
            let part = moved(body("part", cuboid([size, size * 0.1, size * 0.5])), [size * 3.0, 0.0, -size]);
            let viewport = showing(vec![part], StandardView::Isometric, projection);
            let (mut left, mut right) = (SIZE, 0.0_f64);
            for corner in 0..8 {
                let pick = |bit: usize, extent: f64| if corner >> bit & 1 == 0 { 0.0 } else { extent };
                let size = f64::from(size);
                let point = [size * 3.0 + pick(0, size), pick(1, size * 0.1), pick(2, size * 0.5) - size];
                let [x, y, depth] = project(&viewport, point);
                assert!((25.0..=375.0).contains(&x) && (25.0..=375.0).contains(&y), "{size} mm: {x}, {y}");
                assert!((0.0..=1.0).contains(&depth), "{size} mm: depth {depth}");
                (left, right) = (left.min(x), right.max(x));
            }
            assert!(right - left > 300.0, "{size} mm, {projection:?}: only {left} to {right} is used");
        }
    }
}

#[test]
fn zooming_keeps_the_point_under_the_cursor() {
    for projection in PROJECTIONS {
        let mut viewport = showing(vec![cube()], StandardView::Isometric, projection);
        // Seen isometrically, both points are equally far away, side by side.
        let (corner, neighbour) = ([20.0, 0.0, 20.0], [21.0, 1.0, 20.0]);
        let [x, y, _] = project(&viewport, corner);
        let distance = |viewport: &Viewport| project(viewport, neighbour)[0] - x;
        let before = distance(&viewport);
        viewport.zoom(4.0, x, y);
        assert!(near(project(&viewport, corner), [x, y], 0.05), "{projection:?}");
        assert!((distance(&viewport) - before * 4.0).abs() < 0.05, "{projection:?}");
        viewport.zoom(0.25, x, y);
        assert!(near(project(&viewport, corner), [x, y], 0.05), "{projection:?}");
        assert!((distance(&viewport) - before).abs() < 0.05, "{projection:?}");
    }
}

#[test]
fn panning_moves_the_model_with_the_cursor() {
    for projection in PROJECTIONS {
        let mut viewport = showing(vec![cube()], StandardView::Isometric, projection);
        let center = [10.0; 3];
        let [x, y, _] = project(&viewport, center);
        viewport.pan(30.0, -12.0);
        assert!(near(project(&viewport, center), [x + 30.0, y - 12.0], 0.05), "{projection:?}");
    }
}

#[test]
fn orbiting_keeps_z_upright_and_stops_at_the_poles() {
    let mut viewport = showing(vec![cube()], StandardView::Front, Projection::Orthographic);
    let z_on_screen = |viewport: &Viewport| {
        let (low, high) = (project(viewport, [10.0, 10.0, 0.0]), project(viewport, [10.0, 10.0, 20.0]));
        [high[0] - low[0], high[1] - low[1]]
    };
    viewport.orbit(50.0, 0.0);
    let [x, y, _] = project(&viewport, [10.0, 0.0, 10.0]);
    assert!(x > 201.0 && (y - 200.0).abs() < 0.01, "dragging right turns the front to the right: {x}, {y}");
    for step in 0..40 {
        viewport.orbit(37.0, f64::from(step % 7) * 20.0 - 50.0);
        let [x, y] = z_on_screen(&viewport);
        assert!(x.abs() < 0.01 && y < 0.01, "step {step}: Z leans to {x}, {y}");
    }
    viewport.orbit(0.0, 10_000.0);
    assert!(matches!(viewport.pick(200.0, 200.0), Some(Pick { index: 5, .. })), "dragging down ends above the top");
    viewport.orbit(0.0, -10_000.0);
    assert!(matches!(viewport.pick(200.0, 200.0), Some(Pick { index: 4, .. })), "dragging up ends below the bottom");
}

#[test]
fn looking_at_a_plane_puts_its_origin_in_the_middle_and_its_up_axis_up() {
    for projection in PROJECTIONS {
        let mut viewport = showing(vec![cube()], StandardView::Isometric, projection);
        viewport.look_at_plane([20.0, 5.0, 5.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert!(near(project(&viewport, [20.0, 5.0, 5.0]), [200.0, 200.0], 0.01));
        let [x, y, _] = project(&viewport, [20.0, 6.0, 5.0]);
        assert!((x - 200.0).abs() < 0.01 && y < 199.0, "up is at {x}, {y}");
        assert_eq!(viewport.pick(200.0, 190.0), face("cube", 1));
    }
}

#[test]
fn useless_input_changes_nothing() {
    let mut viewport = showing(vec![cube()], StandardView::Isometric, Projection::Perspective);
    let before = viewport.view_projection();
    viewport.zoom(0.0, 10.0, 10.0);
    viewport.zoom(f64::NAN, 10.0, 10.0);
    viewport.zoom(2.0, f64::INFINITY, 10.0);
    viewport.orbit(f64::NAN, 0.0);
    viewport.pan(0.0, f64::INFINITY);
    viewport.look_at_plane([f32::NAN; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]);
    viewport.look_at_plane([0.0; 3], [0.0; 3], [0.0, 1.0, 0.0]);
    assert_eq!(viewport.view_projection(), before);
    assert_eq!(viewport.pick(f64::NAN, 0.0), None);
    viewport.resize(0.0, f64::NAN, -1.0);
    assert!(viewport.view_projection().iter().all(|value| value.is_finite()));
}
