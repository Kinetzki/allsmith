mod support;

use std::sync::Arc;

use allsmith_flat_scene::{Color, FlatScene, Pen, Piece, View};
use allsmith_renderer::{FlatViewport, RenderError};
use support::{BACKGROUND, Picture, RED, assert_color, photograph, renderer, scene, showing, surface};

/// Half of it, laid over the background and over red.
const BLUE: Color = [0, 0, 255, 128];
const BLUE_ON_BACKGROUND: Color = [0, 8, 145, 255];
const BLUE_ON_RED: Color = [100, 26, 154, 255];

fn render(scene: &FlatScene, width: u32, height: u32) -> Picture {
    Picture::decode(&renderer().render_flat_png(scene, width, height).expect("the scene renders"))
}

fn stroke(color: Color, from: [f64; 2], to: [f64; 2], width: f64) -> Arc<Piece> {
    let mut pen = Pen::new("stroke", color);
    pen.item("stroke").stroke(from, to, width);
    pen.finish().unwrap()
}

#[test]
fn a_stroke_is_as_wide_as_it_says_at_every_scale() {
    let scene = scene([stroke(RED, [-100.0, 0.0], [100.0, 0.0], 20.0)]);
    for (size, first, last) in [(400, 190, 209), (800, 380, 419)] {
        let picture = render(&scene, size, size);
        for (row, expected) in [(first - 1, BACKGROUND), (first, RED), (last, RED), (last + 1, BACKGROUND)] {
            assert_color(&picture, (size / 2, row), expected);
        }
    }
}

#[test]
fn the_ends_of_a_stroke_are_round() {
    let picture = render(&scene([stroke(RED, [-100.0, 0.0], [100.0, 0.0], 20.0)]), 400, 400);
    let covered = [(308, 200), (306, 206), (91, 200), (93, 193)];
    let free = [(311, 200), (308, 208), (88, 200), (91, 191)];
    covered.into_iter().for_each(|place| assert_color(&picture, place, RED));
    free.into_iter().for_each(|place| assert_color(&picture, place, BACKGROUND));
}

#[test]
fn a_stroke_with_equal_ends_is_a_dot() {
    let picture = render(&scene([stroke(RED, [0.0, 100.0], [0.0, 100.0], 30.0)]), 400, 400);
    for place in [(200, 100), (213, 100), (200, 86), (209, 109)] {
        assert_color(&picture, place, RED);
    }
    for place in [(216, 100), (200, 83), (211, 111), (188, 88)] {
        assert_color(&picture, place, BACKGROUND);
    }
}

#[test]
fn a_hairline_is_one_device_pixel_wide_at_every_scale() {
    // Its middle runs through the centres of the pixels of row 200.
    let hairline = scene([stroke(RED, [-100.0, -0.5], [100.0, -0.5], 0.0)]);
    for (factor, pixel_ratio) in [(1.0, 1.0), (50.0, 1.0), (0.1, 1.0), (1.0, 2.0), (50.0, 2.0)] {
        let mut viewport = FlatViewport::default();
        viewport.resize(400.0 / pixel_ratio, 400.0 / pixel_ratio, pixel_ratio);
        viewport.update(hairline.clone().into()).unwrap();
        viewport.zoom(factor, 200.0 / pixel_ratio, 200.5 / pixel_ratio);
        let picture = photograph(&viewport);
        for (row, expected) in [(199, BACKGROUND), (200, RED), (201, BACKGROUND)] {
            assert_color(&picture, (200, row), expected);
        }
    }
}

#[test]
fn thin_strokes_never_fade_away() {
    let thin = scene([stroke(RED, [-100.0, -0.5], [100.0, -0.5], 0.01)]);
    assert_color(&render(&thin, 400, 400), (200, 200), RED);
}

#[test]
fn a_surface_ends_where_its_corners_are() {
    let picture = render(&scene([surface("area", RED, [-50.0, -30.0], [50.0, 30.0])]), 400, 400);
    for place in [(150, 170), (249, 170), (150, 229), (249, 229)] {
        assert_color(&picture, place, RED);
    }
    for place in [(149, 170), (250, 229), (150, 169), (249, 230)] {
        assert_color(&picture, place, BACKGROUND);
    }
}

#[test]
fn a_translucent_surface_shows_no_seam_between_its_triangles() {
    let picture = render(&scene([surface("area", BLUE, [-50.0; 2], [50.0; 2])]), 400, 400);
    for step in 0..100 {
        assert_color(&picture, (150 + step, 249 - step), BLUE_ON_BACKGROUND);
    }
}

#[test]
fn pieces_are_drawn_in_their_order() {
    let red = surface("red", RED, [-100.0, -50.0], [0.0, 50.0]);
    let blue = surface("blue", BLUE, [-50.0, -50.0], [100.0, 50.0]);
    let blue_above = render(&scene([red.clone(), blue.clone()]), 400, 400);
    let red_above = render(&scene([blue, red]), 400, 400);
    for (picture, overlap) in [(blue_above, BLUE_ON_RED), (red_above, RED)] {
        assert_color(&picture, (120, 200), RED);
        assert_color(&picture, (170, 200), overlap);
        assert_color(&picture, (270, 200), BLUE_ON_BACKGROUND);
        assert_color(&picture, (320, 200), BACKGROUND);
    }
}

#[test]
fn the_whole_view_fits_into_every_shape_of_picture() {
    let scene = scene([surface("area", RED, [-190.0; 2], [190.0; 2])]);
    for (width, height, left, top) in [(400, 400, 10, 10), (800, 400, 210, 10), (400, 800, 10, 210)] {
        let picture = render(&scene, width, height);
        assert_eq!((picture.width, picture.height), (width, height));
        for (x, y) in [(left, top), (width - 1 - left, height - 1 - top)] {
            assert_color(&picture, (x, y), RED);
        }
        for (x, y) in [(left - 1, height / 2), (width - left, height / 2), (width / 2, top - 1)] {
            assert_color(&picture, (x, y), BACKGROUND);
        }
    }
}

#[test]
fn a_picture_is_opaque_even_when_the_background_is_not() {
    let nothing = FlatScene { background: [10, 20, 30, 0], ..scene([]) };
    assert_eq!(render(&nothing, 40, 30).at(20, 15), [10, 20, 30, 255]);
}

/// A board can lie a metre away from the origin, where the numbers of the graphics device are 60 nm apart. What they
/// leave out must not make the picture jump while it is moved by parts of a pixel.
#[test]
fn far_from_the_origin_a_micrometre_is_still_exact() {
    let track = stroke(RED, [1000.0, 999.0], [1000.0, 1001.0], 0.1);
    let view = View { min: [999.9; 2], max: [1000.1; 2] };
    let mut viewport = showing(FlatScene { view, ..scene([track]) });
    let [left, right] = [100.0, 200.0].map(|x| viewport.position(x, 200.0)[0]);
    assert!((right - left - 0.1).abs() < 1e-9, "100 pixels are 0.1 mm");
    let half = [100, 34, 44, 255];
    for step in 0..12 {
        let picture = photograph(&viewport);
        let edge = 150 + step;
        // The left edge lies on the boundary of two pixels, and after half a step in the middle of one.
        assert_color(&picture, (edge - 1, 200), BACKGROUND);
        assert_color(&picture, (edge, 200), RED);
        assert_color(&picture, (edge + 99, 200), RED);
        assert_color(&picture, (edge + 100, 200), BACKGROUND);
        viewport.pan(0.5, 0.0);
        assert_color(&photograph(&viewport), (edge, 200), half);
        viewport.pan(0.5, 0.0);
    }
}

#[test]
fn highlights_lie_above_everything_and_are_a_pixel_wider() {
    let mut track = Pen::new("tracks", RED);
    track.item("track").stroke([-100.0, 0.0], [0.0, 0.0], 20.0).stroke([0.0, 0.0], [0.0, 100.0], 20.0);
    let cover = surface("cover", [255; 4], [-60.0, -50.0], [-40.0, 50.0]);
    let mut viewport = showing(scene([track.finish().unwrap(), cover]));
    let plain = photograph(&viewport);
    viewport.set_highlight(Some("elsewhere".to_owned()), vec!["nowhere".to_owned()]);
    assert_eq!(photograph(&viewport).difference(&plain), 0.0);

    // Three quarters of (64, 156, 255) over red, over the white cover and, at half strength, over the background.
    viewport.set_highlight(None, vec!["track".to_owned()]);
    let selected = photograph(&viewport);
    let over_red = [98, 130, 204, 255];
    assert_color(&selected, (120, 200), over_red);
    assert_color(&selected, (150, 200), [112, 181, 255, 255]);
    assert_color(&selected, (120, 189), [24, 69, 118, 255]);
    assert_color(&selected, (120, 188), BACKGROUND);
    // Both strokes cover their common end, which must not be darker.
    assert_color(&selected, (200, 200), over_red);

    // Three fifths of (255, 176, 46) over red and over the selection.
    viewport.set_highlight(Some("track".to_owned()), vec![]);
    assert_color(&photograph(&viewport), (200, 200), [233, 126, 48, 255]);
    viewport.set_highlight(Some("track".to_owned()), vec!["track".to_owned()]);
    assert_color(&photograph(&viewport), (200, 200), [192, 158, 109, 255]);
    viewport.set_highlight(None, vec![]);
    assert_eq!(photograph(&viewport).difference(&plain), 0.0);
}

#[test]
fn a_highlighted_surface_is_tinted_evenly() {
    let mut viewport = showing(scene([surface("area", RED, [-50.0; 2], [50.0; 2])]));
    viewport.set_highlight(None, vec!["area".to_owned()]);
    let picture = photograph(&viewport);
    for step in 0..100 {
        assert_color(&picture, (150 + step, 249 - step), [98, 130, 204, 255]);
    }
    assert_color(&picture, (149, 200), BACKGROUND);
}

/// The names of pins are items of their own and lie on the filled body of their symbol.
#[test]
fn texts_on_a_highlighted_symbol_stay_readable_on_paper() {
    const PAPER: Color = [245, 244, 239, 255];
    const BODY: Color = [255, 255, 194, 255];
    const NAME: Color = [0, 100, 100, 255];
    let mut outline = Pen::new("outlines", RED);
    outline.item("symbol").stroke([-50.0, -50.0], [-50.0, 50.0], 10.0);
    let mut names = Pen::new("names", NAME);
    names.item("pin").stroke([-20.0, 0.0], [20.0, 0.0], 10.0);
    let body = surface("symbol", BODY, [-50.0; 2], [50.0; 2]);
    let pieces = [body, outline.finish().unwrap(), names.finish().unwrap()];
    let mut viewport = showing(FlatScene { background: PAPER, ..scene(pieces) });

    // Three tenths of (64, 156, 255) on surfaces and still three quarters on strokes, then 24 % of (255, 176, 46) and
    // 60 %.
    let selected = [[198, 225, 212, 255], [19, 117, 147, 255], [98, 130, 204, 255]];
    let hovered = [[255, 236, 158, 255], [61, 118, 87, 255], [233, 126, 48, 255]];
    for (hover, selection, [on_body, on_name, on_outline]) in
        [(None, vec!["symbol".to_owned()], selected), (Some("symbol".to_owned()), vec![], hovered)]
    {
        viewport.set_highlight(hover, selection);
        let picture = photograph(&viewport);
        assert_color(&picture, (220, 170), on_body);
        assert_color(&picture, (200, 200), on_name);
        assert_color(&picture, (150, 200), on_outline);
        assert!(contrast(on_body, on_name) >= 3.0, "{}", contrast(on_body, on_name));
        assert_color(&picture, (120, 200), PAPER);
    }
}

/// As the accessibility guidelines for the web define it, where 3 is the least for large texts and signs.
fn contrast(lighter: Color, darker: Color) -> f64 {
    let luminance = |[red, green, blue, _]: Color| {
        let linear = |channel: u8| {
            let value = f64::from(channel) / 255.0;
            if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
    };
    (luminance(lighter) + 0.05) / (luminance(darker) + 0.05)
}

#[test]
fn a_highlight_follows_its_item_into_the_next_scene() {
    let mut viewport = showing(scene([surface("area", RED, [-50.0; 2], [50.0; 2])]));
    viewport.set_highlight(None, vec!["area".to_owned(), "later".to_owned()]);
    let next = scene([
        surface("area", RED, [-150.0, -50.0], [-100.0, 50.0]),
        surface("later", RED, [100.0, -50.0], [150.0, 50.0]),
    ]);
    viewport.update(next.update_for(&viewport.marks())).unwrap();
    let moved = photograph(&viewport);
    assert_color(&moved, (200, 200), BACKGROUND);
    assert_color(&moved, (75, 200), [98, 130, 204, 255]);
    assert_color(&moved, (325, 200), [98, 130, 204, 255]);

    viewport.clear();
    viewport.update(next.into()).unwrap();
    assert_color(&photograph(&viewport), (75, 200), RED);
}

#[test]
fn a_flat_picture_of_an_impossible_size_is_refused() {
    for (width, height) in [(0, 100), (100, 0), (4097, 100), (100, 4097)] {
        let refusal = renderer().render_flat_png(&scene([]), width, height);
        assert_eq!(refusal, Err(RenderError::BadSize { width, height }));
    }
    assert_eq!(render(&scene([]), 4096, 1).width, 4096);
}

#[test]
fn t_render_10_a_damaged_scene_gives_no_picture() {
    let mut piece = Piece::clone(&surface("area", RED, [-50.0; 2], [50.0; 2]));
    piece.triangles[0] = [0, 1, 4];
    let damaged = [
        scene([Arc::new(piece)]),
        FlatScene { view: View { min: [0.0; 2], max: [0.0; 2] }, ..scene([]) },
        scene([stroke(RED, [0.0; 2], [1.0; 2], 1.0), stroke(RED, [0.0; 2], [1.0; 2], 1.0)]),
    ];
    for scene in damaged {
        let refusal = renderer().render_flat_png(&scene, 100, 100);
        assert!(matches!(refusal, Err(RenderError::BadScene(_))), "{refusal:?}");
    }
}
