use std::{
    collections::BTreeMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use wgpu::{BufferUsages, PollType, TextureView};

use super::*;
use crate::{Projection, Section, StandardView};

#[path = "../../tests/renderer/support/components.rs"]
#[allow(dead_code, reason = "shared with the integration tests")]
mod components;
#[path = "../../tests/renderer/support/scenes.rs"]
mod scenes;
#[path = "../../tests/renderer/support/shapes.rs"]
#[allow(dead_code, reason = "shared with the integration tests")]
mod shapes;

fn cube_picture(renderer: &OffscreenRenderer) -> Vec<u8> {
    let view = ViewSpec::Fit { from: StandardView::Isometric, projection: Projection::Perspective };
    renderer.render_png(&[shapes::body("cube", shapes::cuboid([20.0; 3]))], &view, 200, 200).unwrap()
}

fn flat_picture(renderer: &OffscreenRenderer) -> Vec<u8> {
    let mut pen = allsmith_flat_scene::Pen::new("area", [200, 52, 52, 255]);
    scenes::rectangle(&mut pen, [-100.0; 2], [100.0; 2]);
    renderer.render_flat_png(&scenes::scene(pen.finish()), 200, 200).unwrap()
}

fn is_shown(picture: &[u8], color: [u8; 3]) -> bool {
    png_pixels(picture).as_chunks::<4>().0.iter().any(|pixel| pixel[..3] == color)
}

#[test]
fn the_renderer_can_be_shared_between_threads() {
    fn shareable<T: Send + Sync>() {}
    shareable::<OffscreenRenderer>();
}

#[test]
fn t_render_05_without_an_adapter_rendering_is_unavailable() {
    assert!(matches!(OffscreenRenderer::with_adapters(&[]), Err(RenderError::Unavailable(_))));
}

#[test]
fn t_render_05_the_software_adapter_draws_when_there_is_no_hardware() {
    let renderer = OffscreenRenderer::with_adapters(&[Adapter::Software]).unwrap();
    let info = renderer.studio.lock().unwrap().gpu.device.adapter_info();
    assert_eq!(info.device_type, wgpu::DeviceType::Cpu, "{info:?}");
    let pixels = png_pixels(&cube_picture(&renderer));
    let center = pixels[(100 * 200 + 100) * 4];
    assert!(center < 150, "the cube covers the light background: {center}");
}

#[test]
#[ignore = "slow"]
fn t_render_05_a_lost_device_is_recreated() {
    for picture in [cube_picture, flat_picture] {
        let renderer = OffscreenRenderer::new().unwrap();
        let before = picture(&renderer);
        {
            let studio = renderer.studio.lock().unwrap();
            studio.gpu.device.destroy();
            studio.gpu.device.poll(PollType::Poll).unwrap();
        }
        assert!(picture(&renderer) == before, "the picture changed");
        assert!(!renderer.studio.lock().unwrap().gpu.loss.is_raised());
    }
}

#[test]
#[ignore = "slow"]
fn t_render_05_a_device_that_reports_an_error_is_replaced() {
    for picture in [cube_picture, flat_picture] {
        let renderer = OffscreenRenderer::new().unwrap();
        let before = picture(&renderer);
        let contradiction = BufferUsages::MAP_READ | BufferUsages::MAP_WRITE;
        renderer.studio.lock().unwrap().gpu.buffer("impossible", &[0; 4], contradiction);
        assert!(picture(&renderer) == before, "the picture changed");
    }
}

#[test]
fn both_kinds_of_view_share_a_device_and_each_painter_is_made_when_it_is_needed() {
    let renderer = OffscreenRenderer::new().unwrap();
    let is_made = || {
        let painters = &renderer.studio.lock().unwrap().painters;
        (painters.bodies.is_some(), painters.flat.is_some())
    };
    assert_eq!(is_made(), (false, false));
    let flat = flat_picture(&renderer);
    assert!(is_shown(&flat, [200, 52, 52]));
    assert_eq!(is_made(), (false, true));
    let cube = cube_picture(&renderer);
    assert_eq!(is_made(), (true, true));
    assert!(flat_picture(&renderer) == flat && cube_picture(&renderer) == cube, "one kind disturbs the other");
}

/// Draws a viewport and waits until the graphics device has finished.
struct Stage {
    studio: Studio,
    painter: Painter,
    into: TextureView,
}

impl Stage {
    fn new((width, height): (u32, u32)) -> Self {
        let studio = Studio::open(&[Adapter::Hardware]).unwrap();
        let painter = Viewport::new_painter(&studio.gpu, FORMAT);
        let into = target_texture(&studio.gpu, FORMAT, width, height).create_view(&Default::default());
        Self { studio, painter, into }
    }

    fn draw(&mut self, viewport: &Viewport) {
        let gpu = &self.studio.gpu;
        viewport.paint(&mut self.painter, gpu, viewport.pixel_size(), &self.into);
        gpu.device.poll(PollType::wait_indefinitely()).unwrap();
        gpu.take_error().unwrap();
    }

    /// How many buffers with this label are in graphics memory.
    fn count(&self, label: &str) -> usize {
        let report = self.studio.gpu.device.generate_allocator_report().expect("the device knows what it holds");
        report.allocations.iter().filter(|allocation| allocation.name == label).count()
    }
}

#[test]
fn t_render_08_a_shape_is_in_graphics_memory_once_and_as_long_as_a_body_has_it() {
    let mut stage = Stage::new((400, 400));
    let mut viewport = Viewport::default();
    viewport.resize(400.0, 400.0, 1.0);
    let board = components::board_with_components(2);
    viewport.set_scene(board.clone()).unwrap();
    viewport.set_standard_view(StandardView::Top);
    let mut held = |viewport: &Viewport| {
        stage.draw(viewport);
        ["positions", "normals", "colors", "indices", "body"].map(|label| stage.count(label))
    };
    assert_eq!(held(&viewport), [41, 41, 41, 41, 301]);
    viewport.update_bodies(vec![shapes::moved(board[1].clone(), [1.0, 0.0, 0.0])]).unwrap();
    assert_eq!(held(&viewport), [41, 41, 41, 41, 301]);

    let alike: Vec<&SceneBody> = board.iter().filter(|body| body.shape.key() == board[1].shape.key()).collect();
    let (last, others) = alike.split_last().unwrap();
    others.iter().for_each(|body| viewport.remove_body(&body.id));
    let bodies_left = 301 - others.len();
    assert_eq!(held(&viewport), [41, 41, 41, 41, bodies_left]);
    viewport.remove_body(&last.id);
    assert_eq!(held(&viewport), [40, 40, 40, 40, bodies_left - 1]);
    viewport.set_scene(Vec::new()).unwrap();
    assert_eq!(held(&viewport), [0; 5]);
}

/// The graphics device is shared, so tests of the speed would slow each other down.
static SPEED: Mutex<()> = Mutex::new(());

/// `turn` changes the picture from one frame to the next. It is told which part of the way through it is, from 0 to 1.
fn runs_at_60_fps(bodies: Vec<SceneBody>, turn: impl Fn(&mut Viewport, f64)) {
    const FRAMES: u32 = 60;
    let _turn = SPEED.lock().unwrap_or_else(PoisonError::into_inner);
    let mut stage = Stage::new((1920, 1080));
    let triangles: usize = bodies.iter().map(|body| body.shape.mesh().indices.len() / 3).sum();
    let one = shapes::moved(bodies[1].clone(), [1.0, 0.0, 0.0]);
    let mut viewport = Viewport::default();
    viewport.resize(1920.0, 1080.0, 1.0);
    stage.draw(&viewport);

    let start = Instant::now();
    viewport.set_scene(bodies).unwrap();
    viewport.set_standard_view(StandardView::Isometric);
    stage.draw(&viewport);
    let first = start.elapsed();
    let start = Instant::now();
    viewport.update_bodies(vec![one]).unwrap();
    stage.draw(&viewport);
    let moved = start.elapsed();

    let start = Instant::now();
    for frame in 0..FRAMES {
        turn(&mut viewport, f64::from(frame) / f64::from(FRAMES));
        stage.draw(&viewport);
    }
    let frame = start.elapsed() / FRAMES;
    println!("{triangles} triangles: {first:?} for the first scene, {moved:?} for a moved body, {frame:?} per frame");
    assert!(frame < Duration::from_secs(1) / 60, "{frame:?} per frame");
}

fn orbits_at_60_fps(bodies: Vec<SceneBody>) {
    runs_at_60_fps(bodies, |viewport, _| viewport.orbit(3.0, 0.5));
}

#[test]
#[ignore = "slow"]
fn t_render_03_a_large_assembly_orbits_at_60_fps() {
    orbits_at_60_fps(shapes::large_assembly());
}

#[test]
#[ignore = "slow"]
fn t_render_33_a_large_assembly_with_six_painted_plates_orbits_at_60_fps() {
    orbits_at_60_fps(shapes::large_painted_assembly());
}

#[test]
#[ignore = "slow"]
fn t_render_14_a_large_assembly_is_pulled_apart_at_60_fps() {
    let named = |body: SceneBody| SceneBody { id: format!("{}/0", body.id), ..body };
    let bodies: Vec<SceneBody> = shapes::large_assembly().into_iter().map(named).collect();
    let way = |(index, body): (usize, &SceneBody)| (body.id.trim_end_matches('0').to_owned(), [0.0, 0.0, index as f32]);
    let ways: BTreeMap<_, _> = bodies.iter().enumerate().map(way).collect();
    assert_eq!(ways.len(), bodies.len());
    runs_at_60_fps(bodies, |viewport, done| {
        if done == 0.0 {
            viewport.set_ways(ways.clone()).unwrap();
        }
        viewport.explode(done);
    });
}

#[test]
#[ignore = "slow"]
fn t_render_41_a_section_goes_through_a_large_assembly_at_60_fps() {
    const END: f64 = 370.0;
    runs_at_60_fps(shapes::large_assembly(), |viewport, done| {
        let section = Section { normal: [1.0, 0.0, 0.0], distance: (END * (1.0 - done)) as f32 };
        viewport.set_section(Some(section)).unwrap();
    });
}

#[test]
fn t_render_08_a_board_with_300_components_orbits_at_60_fps() {
    orbits_at_60_fps(components::board_with_components(140));
}

fn png_pixels(png: &[u8]) -> Vec<u8> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut pixels).unwrap();
    pixels
}
