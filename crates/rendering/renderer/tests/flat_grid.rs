//! The grid above a flat scene.

mod support;

use allsmith_flat_scene::{Color, FlatScene, View};
use allsmith_renderer::FlatViewport;
use support::{BACKGROUND, Picture, assert_color, photograph, scene, showing, surface};

/// The columns and rows whose crossings a picture of nothing but a grid has points at. Fails when that is not a grid.
#[track_caller]
fn columns_and_rows(picture: &Picture) -> (Vec<u32>, Vec<u32>) {
    let is_marked = |x: u32, y: u32| picture.at(x, y) != BACKGROUND;
    let columns: Vec<u32> = (0..picture.width).filter(|x| (0..picture.height).any(|y| is_marked(*x, y))).collect();
    let rows: Vec<u32> = (0..picture.height).filter(|y| (0..picture.width).any(|x| is_marked(x, *y))).collect();
    assert!(columns.iter().all(|x| rows.iter().all(|y| is_marked(*x, *y))), "a point is missing");
    (columns, rows)
}

/// Every place in the picture that is a multiple of the distance away from the middle.
fn around_middle(distance: usize) -> Vec<u32> {
    (200 % distance..400).step_by(distance).map(|place| place as u32).collect()
}

#[test]
fn a_grid_never_gets_denser_than_8_pixels() {
    // One millimetre is one pixel. The steps are multiplied by 1, 2, 5, 10, 20 and so on, whatever is enough.
    let cases = [
        (40.0, 40),
        (10.0, 10),
        (8.0, 8),
        (7.0, 14),
        (4.0, 8),
        (3.0, 15),
        (1.6, 8),
        (1.5, 15),
        (1.0, 10),
        (0.8, 8),
        (0.5, 10),
        (0.4, 8),
        (0.2, 10),
        (0.1, 10),
        (0.01, 10),
        (1e-12, 10),
    ];
    let mut viewport = showing(scene([]));
    for (step, distance) in cases {
        viewport.set_grid(Some(step));
        let expected = around_middle(distance);
        assert_eq!(columns_and_rows(&photograph(&viewport)), (expected.clone(), expected), "with a step of {step} mm");
    }
}

#[test]
fn a_grid_follows_the_camera() {
    let mut viewport = showing(scene([]));
    viewport.set_grid(Some(1.0));
    for (factor, distance) in [(4.0, 8), (2.0, 8), (2.0, 16), (4.0, 64), (1.0 / 128.0, 10)] {
        viewport.zoom(factor, 200.0, 200.0);
        let expected = around_middle(distance);
        assert_eq!(columns_and_rows(&photograph(&viewport)), (expected.clone(), expected));
    }
    // Two millimetres are one pixel now.
    viewport.set_grid(Some(200.0));
    viewport.pan(30.0, -20.0);
    assert_eq!(columns_and_rows(&photograph(&viewport)), (vec![30, 130, 230, 330], vec![80, 180, 280, 380]));
}

/// Neither the size of the numbers nor steps that are no whole pixels may move a point by more than half a pixel.
#[test]
fn points_lie_at_multiples_of_the_step_wherever_in_the_scene() {
    // One pixel is 0.01 mm. The nearest multiples of 1.27 mm are 1899.92 and 1901.19.
    let view = View { min: [1898.1; 2], max: [1901.9; 2] };
    let mut viewport = showing(FlatScene { view, ..scene([]) });
    viewport.set_grid(Some(1.27));
    viewport.pan(0.25, 0.25);
    assert_eq!(columns_and_rows(&photograph(&viewport)), (vec![65, 192, 319], vec![81, 208, 335]));

    // 12.7 pixels apart, and a quarter of a pixel beside the middle.
    let view = View { min: [-19.0; 2], max: [19.0; 2] };
    let mut viewport = showing(FlatScene { view, ..scene([]) });
    viewport.set_grid(Some(1.27));
    viewport.pan(0.25, 0.25);
    let expected: Vec<u32> = (-15..=15).map(|index| (200.25 + 12.7 * f64::from(index)) as u32).collect();
    assert_eq!(expected[14..18], [187, 200, 212, 225]);
    assert_eq!(columns_and_rows(&photograph(&viewport)), (expected.clone(), expected));
}

/// The smallest distance is one of CSS pixels, and points do not vanish on a fine screen.
#[test]
fn points_are_as_large_on_every_screen() {
    let cases: [(f64, u32, &[u32]); 6] = [
        (1.0, 8, &[200]),
        (1.05, 16, &[200]),
        (1.25, 16, &[199, 200]),
        (1.5, 16, &[199, 200]),
        (2.0, 16, &[199, 200]),
        (3.0, 40, &[199, 200, 201]),
    ];
    for (pixel_ratio, distance, middle) in cases {
        let mut viewport = FlatViewport::default();
        viewport.resize(400.0 / pixel_ratio, 400.0 / pixel_ratio, pixel_ratio);
        viewport.update(scene([]).into()).unwrap();
        viewport.set_grid(Some(8.0));
        let is_marked = |place: &u32| middle.iter().any(|pixel| (place + 400 - pixel).is_multiple_of(distance));
        let expected: Vec<u32> = (0..400).filter(is_marked).collect();
        let found = columns_and_rows(&photograph(&viewport));
        assert_eq!(found, (expected.clone(), expected), "with {pixel_ratio} device pixels per pixel");
    }
}

#[test]
fn points_are_faint_on_every_ground() {
    let grounds: [Color; 8] = [
        [255, 255, 255, 255],
        [245, 244, 239, 255],
        [255, 255, 194, 255],
        [0, 16, 35, 255],
        [200, 52, 52, 255],
        [77, 127, 196, 255],
        [127, 200, 127, 255],
        [227, 183, 46, 255],
    ];
    for ground in grounds {
        let empty = FlatScene { background: ground, ..scene([]) };
        let filled = scene([surface("area", ground, [-100.0; 2], [100.0; 2])]);
        for scene in [empty, filled] {
            let mut viewport = showing(scene);
            viewport.set_grid(Some(10.0));
            let picture = photograph(&viewport);
            assert_color(&picture, (205, 200), ground);
            let channels = picture.at(200, 200).into_iter().zip(ground);
            let contrast = channels.map(|(point, ground)| point.abs_diff(ground)).max().unwrap();
            assert!((25..=100).contains(&contrast), "{contrast} on {ground:?}");
        }
    }
}

#[test]
fn a_step_that_makes_no_sense_shows_no_grid() {
    let mut viewport = showing(scene([]));
    let nothing = photograph(&viewport);
    let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -10.0, 1e7].map(Some);
    for step in bad.into_iter().chain([None]) {
        viewport.set_grid(Some(10.0));
        assert_ne!(photograph(&viewport).difference(&nothing), 0.0);
        viewport.set_grid(step);
        assert_eq!(photograph(&viewport).difference(&nothing), 0.0, "with a step of {step:?}");
    }
    viewport.set_grid(Some(1e6));
    assert_eq!(columns_and_rows(&photograph(&viewport)), (vec![200], vec![200]));
}
