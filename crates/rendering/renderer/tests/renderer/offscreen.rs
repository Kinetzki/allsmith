use std::sync::{Arc, OnceLock};

use allsmith_mesh_data::{ColorRun, IndexRange, Mesh, SceneBody, SceneShape};
use allsmith_renderer::{OffscreenRenderer, Pick, PickKind, Projection, RenderError, StandardView, ViewSpec, Viewport};

use crate::support::{Picture, body, cuboid, cuboid_with_hole, enclosure, moved, reshaped, ribs};

const PROJECTIONS: [Projection; 2] = [Projection::Orthographic, Projection::Perspective];
const VIEWS: [StandardView; 7] = [
    StandardView::Front,
    StandardView::Back,
    StandardView::Left,
    StandardView::Right,
    StandardView::Top,
    StandardView::Bottom,
    StandardView::Isometric,
];

fn renderer() -> &'static OffscreenRenderer {
    static RENDERER: OnceLock<OffscreenRenderer> = OnceLock::new();
    RENDERER.get_or_init(|| OffscreenRenderer::new().expect("a hardware or software adapter exists"))
}

fn fit(from: StandardView) -> ViewSpec {
    ViewSpec::Fit { from, projection: Projection::Orthographic }
}

fn render(scene: &[SceneBody], view: &ViewSpec) -> Picture {
    Picture::decode(&renderer().render_png(scene, view, 400, 400).expect("the scene renders"))
}

#[test]
fn t_render_01_bodies_cover_the_expected_part_of_the_picture() {
    let cube = [body("cube", cuboid([20.0; 3]))];
    // A fitted scene fills 86 % of the height. Seen isometrically, a cube with side a is a hexagon
    // of height a * sqrt(8 / 3) and area a² * sqrt(3).
    let iso_side = 0.86 / (8.0_f64 / 3.0).sqrt();
    let cases = [(StandardView::Front, 0.86 * 0.86), (StandardView::Isometric, iso_side * iso_side * 3.0_f64.sqrt())];
    for (from, expected) in cases {
        let picture = render(&cube, &fit(from));
        assert_eq!((picture.width, picture.height), (400, 400));
        // Edge lines reach under a pixel past the silhouette.
        let covered = picture.difference(&render(&[], &fit(from)));
        assert!((covered - expected).abs() < 0.01, "{from:?} covers {covered}, not {expected}");
    }
}

#[test]
fn t_render_01_an_empty_scene_is_a_plain_background() {
    let picture = render(&[], &fit(StandardView::Isometric));
    let (top, bottom) = (picture.at(200, 0), picture.at(200, 399));
    assert_eq!([top[3], bottom[3]], [255, 255]);
    assert!(top.iter().zip(&bottom).take(3).all(|(top, bottom)| top > bottom), "{top:?} to {bottom:?}");
    assert_eq!(picture.at(0, 100), picture.at(399, 100));
}

#[test]
fn t_render_01_a_wide_picture_has_the_requested_size() {
    let png = renderer().render_png(&[], &fit(StandardView::Top), 333, 77).unwrap();
    let picture = Picture::decode(&png);
    assert_eq!((picture.width, picture.height), (333, 77));
}

#[test]
fn t_render_01_nearer_bodies_hide_farther_ones() {
    let mut near = body("near", cuboid([20.0; 3]));
    near.color = [0.8, 0.0, 0.0, 1.0];
    let mut far = moved(body("far", cuboid([20.0; 3])), [0.0, 100.0, 0.0]);
    far.color = [0.0, 0.0, 0.8, 1.0];
    for projection in [Projection::Orthographic, Projection::Perspective] {
        let from = |from| ViewSpec::Fit { from, projection };
        let [red, _, blue, _] = render(&[far.clone(), near.clone()], &from(StandardView::Front)).at(200, 210);
        assert!(red > 150 && blue < 80, "front, {projection:?}: red {red}, blue {blue}");
        let [red, _, blue, _] = render(&[far.clone(), near.clone()], &from(StandardView::Back)).at(200, 210);
        assert!(red < 80 && blue > 150, "back, {projection:?}: red {red}, blue {blue}");
    }
}

#[test]
fn t_render_01_a_hole_shows_the_background() {
    let block = [body("block", cuboid_with_hole([40.0, 40.0, 10.0], 10.0, 64))];
    let (picture, empty) = (render(&block, &fit(StandardView::Top)), render(&[], &fit(StandardView::Top)));
    assert_eq!(picture.at(200, 200), empty.at(200, 200));
    assert_ne!(picture.at(100, 100), empty.at(100, 100));
}

#[test]
fn edge_lines_are_dark_thin_and_unbroken_at_every_scale() {
    for size in [1.0, 100.0, 10_000.0] {
        for projection in [Projection::Orthographic, Projection::Perspective] {
            let view = ViewSpec::Fit { from: StandardView::Isometric, projection };
            let picture = render(&[body("cube", cuboid([size; 3]))], &view);
            // The upright edge nearest the viewer runs down from the middle of the picture.
            for y in 210..330 {
                let dark = (190..210).filter(|x| picture.at(*x, y)[1] < 100).count();
                assert!((1..=3).contains(&dark), "{size} mm, {projection:?}, row {y}: {dark} dark pixels");
            }
        }
    }
}

#[test]
fn every_edge_that_can_be_picked_is_drawn_as_a_solid_line() {
    const SIZE: f64 = 400.0;
    const LINE_GREEN: f64 = 36.0;
    // The block stands on the plate, so that some lines run along the foot of a surface that rises toward the viewer.
    let block = moved(body("block", cuboid([40.0; 3])), [30.0, 30.0, 10.0]);
    let bodies = [body("plate", cuboid([100.0, 100.0, 10.0])), block];
    let without_edges = bodies.clone().map(|body| reshaped(body, |mesh| mesh.edges.clear()));
    let mut viewports = [&bodies, &without_edges].map(|scene| {
        let mut viewport = Viewport::default();
        viewport.resize(SIZE, SIZE, 1.0);
        viewport.set_scene(scene.to_vec()).unwrap();
        viewport
    });
    for (from, projection) in VIEWS.iter().flat_map(|from| PROJECTIONS.map(|projection| (*from, projection))) {
        let [picture, bare] = viewports.each_mut().map(|viewport| {
            viewport.set_projection(projection);
            viewport.set_standard_view(from);
            Picture::decode(&renderer().render_viewport(viewport).unwrap())
        });
        // How much of a line's 1.5 pixels shows, measured across it.
        let visible_width = |x: f64, y: f64, is_level: bool| -> f64 {
            let share = |step: i32| {
                let (x, y) = if is_level { (x, y + f64::from(step)) } else { (x + f64::from(step), y) };
                let [line, surface] = [&picture, &bare].map(|picture| f64::from(picture.at(x as u32, y as u32)[1]));
                (surface - line) / (surface - LINE_GREEN)
            };
            (-2..=2).map(share).sum()
        };
        let viewport = &viewports[0];
        let matrix = viewport.view_projection().map(f64::from);
        let on_screen = |point: [f64; 3]| {
            let row = |row: usize| (0..3).map(|i| matrix[i * 4 + row] * point[i]).sum::<f64>() + matrix[12 + row];
            [(1.0 + row(0) / row(3)) / 2.0 * SIZE, (1.0 - row(1) / row(3)) / 2.0 * SIZE]
        };
        let mut seen = 0;
        for body in &bodies {
            for (index, ends) in body.shape.mesh().edge_positions.as_chunks::<6>().0.iter().enumerate() {
                let end =
                    |first: usize| [0, 1, 2].map(|axis| f64::from(ends[first + axis] + body.transform[12 + axis]));
                let ([ax, ay], [bx, by]) = (on_screen(end(0)), on_screen(end(3)));
                // Seen from its end, an edge is only a dot.
                if (bx - ax).hypot(by - ay) < 10.0 {
                    continue;
                }
                let edge = Some(Pick { body: body.id.clone(), kind: PickKind::Edge, index: index as u32 });
                for share in (1..40).map(|step| f64::from(step) / 40.0) {
                    let (x, y) = (ax + (bx - ax) * share, ay + (by - ay) * share);
                    if viewport.pick(x, y) == edge {
                        seen += 1;
                        let width = visible_width(x, y, (bx - ax).abs() > (by - ay).abs());
                        assert!(width > 0.9, "{from:?}, {projection:?}, {} edge {index} at {x}, {y}: {width}", body.id);
                    }
                }
            }
        }
        assert!(seen > 150, "{from:?}, {projection:?}: only {seen} points were visible");
    }
}

#[test]
#[ignore = "slow"]
fn edges_behind_a_thin_wall_are_not_drawn() {
    for (size, wall, pixels) in [([400.0, 300.0, 600.0], 1.5, 800), ([80.0, 60.0, 100.0], 2.0, 125)] {
        let closed = enclosure(size, wall);
        let ribbed = [closed.clone(), ribs(size, wall)].concat();
        for (from, projection) in VIEWS.iter().flat_map(|from| PROJECTIONS.map(|projection| (*from, projection))) {
            let view = ViewSpec::Fit { from, projection };
            let [closed, ribbed] = [&closed, &ribbed]
                .map(|scene| Picture::decode(&renderer().render_png(scene, &view, pixels, pixels).unwrap()));
            let shown = ribbed.difference(&closed);
            // A line reaches half its width past its ends, which a wall seen at an angle does not always cover.
            let allowed = if from == StandardView::Isometric { 0.001 } else { 0.0 };
            assert!(shown <= allowed, "{size:?} mm from {from:?}, {projection:?}: {shown}");
        }
    }
}

#[test]
fn edge_lines_stay_solid_when_a_detail_of_a_large_part_fills_the_picture() {
    // Seen from the front, the seam between both halves lies in a plane that faces the viewer.
    let half = |id: &str| body(id, cuboid([500.0, 1000.0, 1000.0]));
    let mut viewport = Viewport::default();
    viewport.resize(400.0, 400.0, 1.0);
    viewport.set_scene(vec![half("left"), moved(half("right"), [500.0, 0.0, 0.0])]).unwrap();
    for (from, projection) in [StandardView::Front, StandardView::Top]
        .iter()
        .flat_map(|from| PROJECTIONS.map(|projection| (from, projection)))
    {
        viewport.set_projection(projection);
        viewport.set_standard_view(*from);
        // From about 1200 mm to 1 mm.
        viewport.zoom(1200.0, 200.0, 150.0);
        let picture = Picture::decode(&renderer().render_viewport(&viewport).unwrap());
        for y in 0..400 {
            let dark = (180..220).filter(|x| picture.at(*x, y)[1] < 100).count();
            assert!((1..=3).contains(&dark), "{from:?}, {projection:?}, row {y}: {dark} dark pixels");
        }
    }
}

#[test]
fn edge_lines_keep_their_width_on_dense_displays() {
    let mut viewport = Viewport::default();
    viewport.resize(200.0, 200.0, 2.0);
    viewport.set_scene(vec![body("cube", cuboid([20.0; 3]))]).unwrap();
    viewport.set_standard_view(StandardView::Isometric);
    let picture = Picture::decode(&renderer().render_viewport(&viewport).unwrap());
    assert_eq!((picture.width, picture.height), (400, 400));
    let dark = (190..210).filter(|x| picture.at(*x, 270)[1] < 100).count();
    assert!((3..=4).contains(&dark), "1.5 CSS pixels are 3 device pixels, not {dark}");
}

#[test]
fn a_mirrored_body_is_lit_from_the_same_side() {
    let plain = body("cube", cuboid([20.0; 3]));
    let mut mirrored = plain.clone();
    mirrored.transform[0] = -1.0;
    let front = |body| render(&[body], &fit(StandardView::Front)).at(200, 200);
    assert_eq!(front(mirrored), front(plain));
}

#[test]
fn a_translucent_body_lets_the_one_behind_it_show() {
    let behind = |color| {
        let mut plate = moved(body("behind", cuboid([20.0, 1.0, 20.0])), [0.0, 50.0, 0.0]);
        plate.color = color;
        let mut glass = body("glass", cuboid([20.0; 3]));
        glass.color[3] = 0.5;
        render(&[glass, plate], &fit(StandardView::Front)).at(200, 200)
    };
    let (red, blue) = (behind([0.8, 0.0, 0.0, 1.0]), behind([0.0, 0.0, 0.8, 1.0]));
    assert!(red[0] > blue[0] + 30 && blue[2] > red[2] + 30, "{red:?} and {blue:?}");
}

#[test]
fn highlights_colour_only_the_chosen_shapes() {
    let mut viewport = Viewport::default();
    viewport.resize(400.0, 400.0, 1.0);
    viewport.set_scene(vec![body("cube", cuboid([20.0; 3]))]).unwrap();
    viewport.set_standard_view(StandardView::Isometric);
    let pick = |kind, index| Pick { body: "cube".to_owned(), kind, index };
    // Below the middle: the front face on the left, the right face on the right, edge 9 between them.
    let show = |viewport: &Viewport| {
        let picture = Picture::decode(&renderer().render_viewport(viewport).unwrap());
        [picture.at(120, 230), picture.at(280, 230), picture.at(200, 270)]
    };
    let [plain_front, plain_right, plain_edge] = show(&viewport);

    viewport.set_highlight(None, vec![pick(PickKind::Face, 0), pick(PickKind::Face, 77)]);
    let [front, right, edge] = show(&viewport);
    assert!(front[2] > front[0] + 80, "a selected face is blue: {front:?}");
    assert_eq!((right, edge), (plain_right, plain_edge));

    viewport.set_highlight(Some(pick(PickKind::Edge, 9)), Vec::new());
    let [front, right, edge] = show(&viewport);
    assert!(edge[0] > edge[2] + 80, "a hovered edge is orange: {edge:?}");
    assert_eq!((front, right), (plain_front, plain_right));

    viewport.update_bodies(vec![body("cube", cuboid([20.0; 3]))]).unwrap();
    assert_eq!(show(&viewport), [plain_front, plain_right, plain_edge], "a replaced body loses its highlight");
}

#[test]
fn t_render_04_bad_meshes_are_rejected_by_name() {
    type MeshDamage = fn(&mut Mesh);
    type BodyDamage = fn(&mut SceneBody);
    let block = || body("damaged", cuboid([20.0; 3]));
    let meshes: [(&str, MeshDamage); 11] = [
        ("index out of range", |mesh| mesh.indices[0] = 24),
        ("NaN position", |mesh| mesh.positions[0] = f32::NAN),
        ("infinite normal", |mesh| mesh.normals[5] = f32::INFINITY),
        ("NaN edge point", |mesh| mesh.edge_positions[2] = f32::NAN),
        ("empty", |mesh| *mesh = Mesh::default()),
        ("half a vertex", |mesh| mesh.positions.truncate(70)),
        ("missing normals", |mesh| mesh.normals.truncate(9)),
        ("half a triangle", |mesh| mesh.indices.truncate(35)),
        ("face past the end", |mesh| mesh.faces[0] = IndexRange { start: 33, count: 6 }),
        ("face overflow", |mesh| mesh.faces[0] = IndexRange { start: u32::MAX, count: u32::MAX }),
        ("edge past the end", |mesh| mesh.edges[0] = IndexRange { start: 23, count: 2 }),
    ];
    let bodies: [(&str, BodyDamage); 4] = [
        ("NaN transform", |body| body.transform[12] = f32::NAN),
        ("flattening transform", |body| body.transform[10] = 0.0),
        ("NaN colour", |body| body.color[0] = f32::NAN),
        ("a colour for two of twelve triangles", |body| {
            let colors = vec![ColorRun { color: [200, 52, 52], triangles: 2 }];
            body.shape = Arc::new(SceneShape::new(body.shape.mesh().clone(), colors));
        }),
    ];
    let damaged_body = |damage: BodyDamage| {
        let mut body = block();
        damage(&mut body);
        body
    };
    let cases = meshes.map(|(name, damage)| (name, reshaped(block(), damage))).into_iter();
    for (name, bad) in cases.chain(bodies.map(|(name, damage)| (name, damaged_body(damage)))) {
        let scene = [body("good", cuboid([20.0; 3])), bad];
        let result = renderer().render_png(&scene, &fit(StandardView::Front), 64, 64);
        assert!(matches!(&result, Err(RenderError::BadMesh { body, .. }) if body == "damaged"), "{name}: {result:?}");
    }
}

#[test]
fn t_render_06_sizes_outside_the_limits_are_refused() {
    for (width, height) in [(0, 100), (100, 0), (4097, 100), (100, 4097), (u32::MAX, u32::MAX)] {
        let result = renderer().render_png(&[], &fit(StandardView::Front), width, height);
        assert_eq!(result, Err(RenderError::BadSize { width, height }));
    }
    for (width, height) in [(1, 1), (4096, 1), (1, 4096)] {
        let picture = Picture::decode(&renderer().render_png(&[], &fit(StandardView::Front), width, height).unwrap());
        assert_eq!((picture.width, picture.height), (width, height));
    }
}

#[test]
fn a_view_along_its_own_up_vector_still_renders_and_one_without_direction_does_not() {
    let cube = [body("cube", cuboid([20.0; 3]))];
    let look = |eye| ViewSpec::Look {
        eye,
        target: [10.0, 10.0, 10.0],
        up: [0.0, 0.0, 1.0],
        projection: Projection::Perspective,
    };
    let picture = renderer().render_png(&cube, &look([10.0, 10.0, 100.0]), 64, 64).unwrap();
    let empty = renderer().render_png(&[], &look([10.0, 10.0, 100.0]), 64, 64).unwrap();
    assert!(Picture::decode(&picture).difference(&Picture::decode(&empty)) > 0.1);
    for eye in [[10.0, 10.0, 10.0], [f32::NAN, 0.0, 0.0]] {
        assert!(matches!(renderer().render_png(&cube, &look(eye), 64, 64), Err(RenderError::Failed(_))));
    }
}
