//! The numbers of pads in pictures of single footprints.

use allsmith_electronics_model::{
    testing::{chip, header},
    *,
};
use allsmith_flat_view::footprint;

use crate::support::{around, assert_near, assert_reads, boards::layers, items, mm, names, piece, strokes};

/// One pad at (3, 4) without anything around it.
fn single_pad(number: &str, shape: PadShape, degrees: i32) -> Footprint {
    let mut footprint = chip("Pad");
    let pad = Pad { number: number.into(), shape, angle: Angle::from_degrees(degrees), ..footprint.pads[0].clone() };
    footprint.pads = vec![Pad { at: mm(3.0, 4.0), ..pad }];
    footprint
}

fn size(width: i64, height: i64) -> Size {
    Size::new(Length::from_um(width), Length::from_um(height))
}

/// KiCad's letters for numbers on pads, by their height in millimetres.
fn letters(height: f64) -> TextStyle {
    let [width, height, pen] = [0.9, 1.0, 0.15].map(|part| Length::try_from(part * height).unwrap());
    TextStyle { size: Size::new(width, height), ..TextStyle::plain(height, pen) }
}

/// Width and height of the box around it.
fn room_for(number: &str) -> [f64; 2] {
    let bounds = Bounds::around(&letters(1.0).patches(number)).unwrap();
    [bounds.width(), bounds.height()].map(|nm| nm as f64 / 1e6)
}

#[test]
fn numbers_of_pads_are_as_large_as_fits() {
    let oval = |width, height| PadShape::Oval { size: size(width, height) };
    let narrow = 0.9 * 0.6 / room_for("12")[1];
    let round = |number: &str, diameter: f64| 0.9 * diameter / f64::hypot(room_for(number)[0], room_for(number)[1]);
    let drawing = PadDrawing {
        shape: Shape::Rectangle { from: mm(-1.0, -0.3), to: mm(1.0, 0.3) },
        width: Length::ZERO,
        filled: true,
    };
    let drawn = PadShape::Custom { base: PadBase::Circle, size: size(200, 200), drawings: vec![drawing] };
    let cases = [
        ("large", "7", PadShape::Circle { diameter: Length::from_um(4000) }, 0, 0, 1.0),
        ("round", "7", PadShape::Circle { diameter: Length::from_um(500) }, 0, 0, round("7", 0.5)),
        ("square and turned", "12", PadShape::Rectangle { size: size(800, 800) }, 90, 0, round("12", 0.8)),
        ("level", "12", oval(2000, 600), 0, 0, narrow),
        ("upright", "12", oval(600, 2000), 0, 90, narrow),
        ("turned", "12", oval(2000, 600), 90, 90, narrow),
        ("upright and turned", "12", oval(600, 2000), 270, 0, narrow),
        ("turned around", "12", oval(2000, 600), 180, 0, narrow),
        ("slanting", "12", oval(2000, 600), 30, 30, narrow),
        ("slanting the other way", "12", oval(2000, 600), 150, 330, narrow),
        ("drawn", "12", drawn, 0, 0, narrow),
    ];
    for (name, number, shape, turned, reads_at, height) in cases {
        println!("{name}");
        let scene = footprint(&single_pad(number, shape, turned));
        let written = piece(&scene, "F.Cu/pad numbers from 0");
        assert_eq!((written.color, items(written)), ([255, 255, 255, 255], vec![]));
        let lines = strokes(written, "");
        assert_reads(&lines, number, Angle::from_degrees(reads_at), letters(height));
        let [left, bottom, right, top] = around(&lines);
        if reads_at % 90 == 0 {
            assert_near(&[[(left + right) / 2.0, (bottom + top) / 2.0]], &[[3.0, 4.0]]);
        }
    }
}

#[test]
fn a_long_number_reaches_into_the_round_ends_of_its_pad() {
    let shape = PadShape::Oval { size: size(2000, 800) };
    let scene = footprint(&single_pad("A1234", shape, 0));
    let lines = strokes(piece(&scene, "F.Cu/pad numbers from 0"), "");
    let [left, bottom, right, top] = around(&lines);
    // Nine tenths of what would just fit, so the corner of the full box lies on the edge of the pad.
    let [x, y] = [(right - left) / 2.0 / 0.9, (top - bottom) / 2.0 / 0.9];
    assert!(x > 0.6 && y < 0.4, "{x} {y}");
    assert!(((x - 0.6).hypot(y) - 0.4).abs() < 1e-5, "{x} {y}");
}

#[test]
fn what_covers_a_pad_covers_its_number() {
    let contact = |number: &str, layer: &str| {
        let shape = PadShape::Rectangle { size: size(700, 3200) };
        Pad { layers: layers(&[layer]), ..single_pad(number, shape, 0).pads.remove(0) }
    };
    let mut edge = header("Edge");
    edge.pads.truncate(1);
    let paste = contact("P", "F.Paste");
    edge.pads.extend([contact("A1", "B.Cu"), contact("B1", "F.Cu"), contact("", "F.Cu"), paste]);
    let scene = footprint(&edge);
    let expected = [
        "B.Cu/pads",
        "B.Cu/pad numbers from 0",
        "F.Cu/pads",
        "F.Cu/pad numbers from 0",
        "holes/pad walls",
        "holes/pads",
        "holes/pad numbers from 0",
    ];
    assert_eq!(names(&scene).into_iter().filter(|name| name.contains("/pad")).collect::<Vec<_>>(), expected);
    for (level, number) in [("B.Cu", "A1"), ("F.Cu", "B1"), ("holes", "1")] {
        let written = strokes(piece(&scene, &format!("{level}/pad numbers from 0")), "");
        assert_eq!(written.len(), letters(1.0).patches(number).len(), "{level}");
    }
}

#[test]
fn a_footprint_with_many_pads_shows_each_of_them_once() {
    let mut large = chip("Large");
    let pad = Pad { shape: PadShape::Rectangle { size: size(900, 900) }, ..large.pads[0].clone() };
    let nth = |index: u16| Pad { number: (index % 10).to_string(), at: mm(f64::from(index), 0.0), ..pad.clone() };
    large.pads = (0..1001).map(nth).collect();
    let scene = footprint(&large);
    let pads = piece(&scene, "F.Cu/pads");
    assert_eq!(items(pads), (0..1001).map(|index| format!("pad:{index}")).collect::<Vec<_>>());
    // A rectangle consists of two triangles.
    let mut triangles = vec![0; 1001];
    pads.triangle_items.iter().for_each(|[item]| triangles[*item as usize] += 1);
    assert_eq!((triangles, pads.strokes.len()), (vec![2; 1001], 0));
    for (first, count) in [(0, 500), (500, 500), (1000, 1)] {
        let written = strokes(piece(&scene, &format!("F.Cu/pad numbers from {first}")), "");
        let expected: usize = (0..count).map(|index| letters(1.0).patches(&(index % 10).to_string()).len()).sum();
        assert_eq!(written.len(), expected);
        let [left, _, right, _] = around(&written);
        assert!(left > f64::from(first) - 0.5 && right < f64::from(first + count) - 0.5, "{left} to {right}");
    }
}
