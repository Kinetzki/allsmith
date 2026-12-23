use std::time::{Duration, Instant};

use wgpu::{BufferUsages, PollType};

use super::*;
use crate::{Projection, StandardView};

#[path = "../../tests/support/shapes.rs"]
#[allow(dead_code, reason = "shared with the integration tests")]
mod shapes;

fn cube_picture(renderer: &OffscreenRenderer) -> Vec<u8> {
    let view = ViewSpec::Fit { from: StandardView::Isometric, projection: Projection::Perspective };
    renderer.render_png(&[shapes::body("cube", shapes::cuboid([20.0; 3]))], &view, 200, 200).unwrap()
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
fn t_render_05_a_lost_device_is_recreated() {
    let renderer = OffscreenRenderer::new().unwrap();
    let before = cube_picture(&renderer);
    {
        let studio = renderer.studio.lock().unwrap();
        studio.gpu.device.destroy();
        studio.gpu.device.poll(PollType::Poll).unwrap();
    }
    assert!(cube_picture(&renderer) == before, "the picture changed");
    assert!(!renderer.studio.lock().unwrap().gpu.loss.is_raised());
}

#[test]
fn t_render_05_a_device_that_reports_an_error_is_replaced() {
    let renderer = OffscreenRenderer::new().unwrap();
    let before = cube_picture(&renderer);
    let contradiction = BufferUsages::MAP_READ | BufferUsages::MAP_WRITE;
    renderer.studio.lock().unwrap().gpu.buffer("impossible", &[0; 4], contradiction);
    assert!(cube_picture(&renderer) == before, "the picture changed");
}

#[test]
fn t_render_03_a_large_assembly_orbits_at_60_fps() {
    const FRAMES: u32 = 60;
    let mut studio = Studio::open(&[Adapter::Hardware]).unwrap();
    let mut viewport = Viewport::default();
    viewport.resize(1920.0, 1080.0, 1.0);
    viewport.set_scene(shapes::large_assembly()).unwrap();
    viewport.set_standard_view(StandardView::Isometric);
    let texture = target_texture(&studio.gpu, FORMAT, 1920, 1080);
    let view = texture.create_view(&Default::default());
    let mut draw = |viewport: &Viewport| {
        studio.painter.paint(&studio.gpu, &viewport.picture(viewport.pixel_size()), &view);
        studio.gpu.device.poll(PollType::wait_indefinitely()).unwrap();
        studio.gpu.take_error().unwrap();
    };
    draw(&viewport);
    let start = Instant::now();
    for _ in 0..FRAMES {
        viewport.orbit(3.0, 0.5);
        draw(&viewport);
    }
    let frame = start.elapsed() / FRAMES;
    println!("{frame:?} per frame, finished on the GPU");
    assert!(frame < Duration::from_secs(1) / 60, "{frame:?} per frame");
}

fn png_pixels(png: &[u8]) -> Vec<u8> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut pixels).unwrap();
    pixels
}
