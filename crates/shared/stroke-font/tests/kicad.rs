//! Compares with `kicad_shapes.json`, which holds what KiCad 10.0.8 draws for the same texts, in nanometres.

use allsmith_stroke_font::{Horizontal, Layout, Vertical, strokes};
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    text: String,
    width: f64,
    height: f64,
    pen: f64,
    italic: bool,
    horizontal: Horizontal,
    vertical: Vertical,
    segments: Vec<[f64; 4]>,
}

fn segments(text: &str, layout: &Layout) -> Vec<[f64; 4]> {
    let pieces = strokes(text, layout).into_iter().flat_map(|stroke| {
        let dot = if stroke.len() == 1 { vec![[stroke[0], stroke[0]]] } else { Vec::new() };
        let lines: Vec<_> = stroke.windows(2).map(|piece| [piece[0], piece[1]]).collect();
        dot.into_iter().chain(lines)
    });
    pieces.map(|[from, to]| [from[0], from[1], to[0], to[1]].map(|mm| mm * 1e6)).collect()
}

/// Regardless of the order in which they are drawn and of the end where the pen starts.
fn sorted(mut segments: Vec<[f64; 4]>) -> Vec<[f64; 4]> {
    for segment in &mut segments {
        let [a, b, c, d] = *segment;
        if (a.round(), b.round()) > (c.round(), d.round()) {
            *segment = [c, d, a, b];
        }
    }
    segments.sort_by_key(|segment| segment.map(|value| (value / 100.0).round() as i64));
    segments
}

#[test]
fn text_covers_the_same_surface_as_in_kicad() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("kicad_shapes.json")).unwrap();
    for case in cases {
        let layout = Layout {
            width: case.width,
            height: case.height,
            pen: case.pen,
            italic: case.italic,
            horizontal: case.horizontal,
            vertical: case.vertical,
        };
        let ours = sorted(segments(&case.text, &layout));
        let theirs = sorted(case.segments);
        assert_eq!(ours.len(), theirs.len(), "{:?}", case.text);
        for (a, b) in ours.iter().zip(&theirs) {
            let close = a.iter().zip(b).all(|(a, b)| (a - b).abs() < 20.0);
            assert!(close, "{:?}: {a:?} is not {b:?}", case.text);
        }
    }
}

#[test]
fn a_letter_without_a_shape_appears_as_a_box() {
    let layout = Layout {
        width: 1.0,
        height: 1.0,
        pen: 0.15,
        italic: false,
        horizontal: Horizontal::Left,
        vertical: Vertical::Bottom,
    };
    assert_eq!(strokes("\u{4e00}", &layout), strokes("\u{1f600}", &layout));
    assert_eq!(strokes("\u{4e00}", &layout)[0].len(), 5);
    assert!(strokes("", &layout).is_empty());
    assert_eq!(strokes("~{open", &layout).len(), strokes("~", &layout).len() + strokes("{open", &layout).len());
}
