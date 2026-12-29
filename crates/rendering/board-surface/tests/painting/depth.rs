//! The layers of paint lie so close to each other that a renderer could mix them up.

use std::{io::Cursor, sync::Arc};

use allsmith_board_surface::painted;
use allsmith_mesh_data::{IndexRange, Mesh, SceneBody, SceneShape};
use allsmith_renderer::{OffscreenRenderer, Projection, ViewSpec};

use crate::support::{add_rectangle, plate, scene, state};

const SIZE: [f32; 2] = [100.0, 60.0];
const THICKNESS: f32 = 1.6;
const PICTURE: [u32; 2] = [800, 600];
/// The lower left corner of the picture shows the axes, and one of them is green.
const CORNER_WITH_AXES: usize = 110;

fn body(id: &str, shape: Arc<SceneShape>) -> SceneBody {
    let mut transform = [0.0; 16];
    [0, 5, 10, 15].into_iter().for_each(|diagonal| transform[diagonal] = 1.0);
    SceneBody { id: id.into(), transform, color: [0.2, 0.1, 0.1, 1.0], shape }
}

/// Three metres away, so that the picture has to tell very different depths apart.
fn far_away() -> SceneBody {
    let mesh = Mesh {
        positions: [[3_000.0, 3_000.0, 3_000.0], [3_010.0, 3_000.0, 3_000.0], [3_000.0, 3_010.0, 3_000.0]].concat(),
        normals: [[0.0, 0.0, 1.0]; 3].concat(),
        indices: vec![0, 1, 2],
        faces: vec![IndexRange { start: 0, count: 3 }],
        ..Mesh::default()
    };
    body("far away", Arc::new(SceneShape::new(mesh, Vec::new())))
}

/// From 10 mm and from 3 m away, and from 3° above the surface. `up` is where the side looks to.
fn eyes(up: f32) -> [(&'static str, [f32; 3], [f32; 3]); 3] {
    let [x, y] = SIZE.map(|length| length / 2.0);
    let z = if up > 0.0 { THICKNESS } else { 0.0 };
    let (level, upright) = 3_f32.to_radians().sin_cos();
    let along = [0.0, 1.0, 0.0];
    [
        ("10 mm", [x, y, z + 10.0 * up], along),
        ("3 m", [x, y, z + 3_000.0 * up], along),
        ("3°", [x, y - 150.0 * upright, z + 150.0 * level * up], [0.0, 0.0, up]),
    ]
}

/// How many pixels are of any green, and how many are golden.
fn count(renderer: &OffscreenRenderer, shape: &Arc<SceneShape>, view: &ViewSpec) -> [usize; 2] {
    let [width, height] = PICTURE;
    let png = renderer.render_png(&[body("plate", Arc::clone(shape)), far_away()], view, width, height).unwrap();
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut bytes).unwrap();
    let [width, height] = PICTURE.map(|length| length as usize);
    let shows_axes = |index: usize| index % width < CORNER_WITH_AXES && index / width >= height - CORNER_WITH_AXES;
    let pixels = || bytes.as_chunks::<4>().0.iter().enumerate().filter(|(index, _)| !shows_axes(*index));
    let is_green = |[red, green, blue, _]: &[u8; 4]| *green > red.max(blue).saturating_add(20);
    let is_gold = |[red, _, blue, _]: &[u8; 4]| *red > blue.saturating_add(60);
    [pixels().filter(|(_, pixel)| is_green(pixel)).count(), pixels().filter(|(_, pixel)| is_gold(pixel)).count()]
}

#[test]
#[ignore = "slow"]
fn t_render_34_no_deeper_layer_shines_through() {
    let renderer = OffscreenRenderer::new().expect("a hardware or software adapter exists");
    let whole = SIZE.map(f64::from);
    let mut covered = scene(2, whole);
    for layer in ["F.Cu", "B.Cu", "F.SilkS", "B.SilkS"] {
        add_rectangle(&mut covered, layer, [0.0, 0.0], whole);
    }
    let mut bare = scene(2, whole);
    for layer in ["F.Cu", "B.Cu", "F.Mask", "B.Mask"] {
        add_rectangle(&mut bare, layer, [0.0, 0.0], whole);
    }
    for (what, scene, is_gold) in [("printing on covered copper", covered, false), ("bare copper", bare, true)] {
        let state = state(scene);
        let plain = plate(&state);
        let shape = painted(&plain, &state);
        for up in [1.0, -1.0] {
            let target = [SIZE[0] / 2.0, SIZE[1] / 2.0, if up > 0.0 { THICKNESS } else { 0.0 }];
            for (from, eye, upwards) in eyes(up) {
                for projection in [Projection::Orthographic, Projection::Perspective] {
                    let view = ViewSpec::Look { eye, target, up: upwards, projection };
                    let case = format!("{what} from {from}, up {up}, {projection:?}");
                    let [green, _] = count(&renderer, &plain, &view);
                    assert!(green > 50, "{case}: the plate is in the picture, {green} pixels");
                    let [green, gold] = count(&renderer, &shape, &view);
                    assert_eq!(green, 0, "{case}: pixels of the green below");
                    assert!(!is_gold || gold > 50, "{case}: {gold} pixels of copper");
                }
            }
        }
    }
}
