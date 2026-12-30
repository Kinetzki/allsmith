//! The picture of a sheet, compared with its PDF.

use allsmith_drawing_exporter::{to_pdf, to_scene};
use allsmith_flat_scene::FlatScene;
use allsmith_sheet_model::{RenderedSheet, ViewOutcome};

use crate::{
    pdf_reader::{self, PdfPage},
    sheets::*,
};

type Drawn = ([f64; 2], [f64; 2], f64);

fn both(sheet: &RenderedSheet) -> (PdfPage, FlatScene) {
    (pdf_reader::read(&to_pdf(sheet).unwrap()), to_scene(sheet).unwrap())
}

fn strokes(scene: &FlatScene) -> Vec<Drawn> {
    let strokes = scene.pieces.iter().flat_map(|piece| &piece.strokes);
    strokes.map(|stroke| stroke.map(f64::from)).map(|[ax, ay, bx, by, width]| ([ax, ay], [bx, by], width)).collect()
}

fn is_near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

/// The strokes of this width on the upright line at `x`, as their ends with the round caps.
fn upright(strokes: &[Drawn], x: f64, width: f64) -> Vec<[f64; 2]> {
    let here = strokes.iter().filter(|(a, b, w)| is_near([a[0], b[0]], [x, x]) && (w - width).abs() < 1e-6);
    here.map(|(a, b, w)| [a[1].min(b[1]) - w / 2.0, a[1].max(b[1]) + w / 2.0]).collect()
}

#[test]
fn t_drawexp_04_solid_lines_and_arrowheads_are_those_of_the_pdf() {
    let (pdf, scene) = both(&plate_at(1.0));
    assert_eq!((scene.view.min, scene.view.max), ([0.0, 0.0], [297.0, 420.0]));
    assert_eq!((scene.background, scene.pieces[0].color), ([255; 4], [0, 0, 0, 255]));
    let drawn = strokes(&scene);
    let solid: Vec<_> = pdf.strokes.iter().filter(|stroke| stroke.dash.is_empty()).collect();
    assert!(solid.len() > 10, "border, title block and view");
    for stroke in solid {
        let mut points = stroke.points.clone();
        points.extend(stroke.points.first().filter(|_| stroke.is_closed));
        for ends in points.windows(2) {
            let is_same = |(a, b, width): &Drawn| {
                is_near(*a, ends[0]) && is_near(*b, ends[1]) && (width - stroke.width).abs() < 1e-6
            };
            assert!(drawn.iter().any(is_same), "{ends:?} is missing");
        }
    }
    let corners: Vec<_> = scene.pieces[0].corners.iter().map(|corner| corner.map(f64::from)).collect();
    let triangles: Vec<_> = scene.pieces[0].triangles.iter().map(|t| t.map(|index| corners[index as usize])).collect();
    assert_eq!(triangles.len(), pdf.fills.len());
    for (triangle, fill) in triangles.iter().zip(&pdf.fills) {
        assert!(triangle.iter().zip(fill).all(|(a, b)| is_near(*a, *b)), "{triangle:?} not {fill:?}");
    }
}

#[test]
fn t_drawexp_04_dashes_and_spaces_are_as_long_as_in_the_pdf() {
    let (_, scene) = both(&plate_at(1.0));
    let drawn = strokes(&scene);
    // 10 mm from 195 on: 3 on and 1.5 off, and the last dash ends with the line.
    let mut hidden = upright(&drawn, 107.0, 0.25);
    // The title block begins at the same distance from the left, further down.
    hidden.retain(|[from, _]| *from > 100.0);
    let expected = [[195.0, 198.0], [199.5, 202.5], [204.0, 205.0]];
    assert!(hidden.len() == 3 && hidden.iter().zip(expected).all(|(a, b)| is_near(*a, b)), "{hidden:?}");
    // 36 mm from 182 on: a long dash, 1 off, a short one, 1 off.
    let cutting = upright(&drawn, 90.0, 0.25);
    let start = |index: usize| 182.0 + 8.5 * (index / 2) as f64 + 7.0 * (index % 2) as f64;
    assert_eq!(cutting.len(), 9, "{cutting:?}");
    for (index, dash) in cutting.iter().enumerate() {
        let end = (start(index) + if index % 2 == 0 { 6.0 } else { 0.5 }).min(218.0);
        assert!(is_near(*dash, [start(index), end]), "dash {index}: {dash:?}");
    }
}

#[test]
fn t_drawexp_04_dashes_go_on_around_corners_and_short_lines_stay_visible() {
    let around = vec![[50.0, 50.0], [52.0, 50.0], [52.0, 60.0]];
    let short = vec![[70.0, 50.0], [70.0, 50.1]];
    let hidden = ViewOutcome::Drawn {
        model_origin: [50.0, 50.0],
        placements: Default::default(),
        visible: vec![],
        hidden: vec![around, short],
        smooth: vec![],
        cut_faces: vec![],
        hatch: vec![],
        dimensions: vec![],
        cutting_lines: vec![],
        notes: vec![],
        part_numbers: None,
    };
    let scene = to_scene(&sheet_with(vec![view("", [50.0, 50.0], hidden)])).unwrap();
    let drawn = strokes(&scene);
    // The first dash is 3 long, 2 of it before the corner. After 1.5 off, the next one begins 2.5 above it.
    let up = upright(&drawn, 52.0, 0.25);
    assert!(is_near(up[1], [52.5, 55.5]) && is_near(up[2], [57.0, 60.0]), "{up:?}");
    assert!((up[0][1] - 51.0).abs() < 1e-3, "{up:?}");
    assert_eq!(upright(&drawn, 70.0, 0.25).len(), 1);
}

#[test]
fn t_drawexp_04_texts_take_the_same_room_as_in_the_pdf() {
    let (mut sheet, text) = (plate_at(1.0), "⌀8 ±0.1° Größe Ωµ… mm");
    sheet.title_block.title = text.to_owned();
    let bare = strokes(&to_scene(&plate_at(1.0)).unwrap());
    let (pdf, scene) = both(&sheet);
    let place = pdf.text(text);
    let new: Vec<_> = strokes(&scene).into_iter().filter(|stroke| !bare.contains(stroke)).collect();
    let all = |axis: usize| {
        new.iter().flat_map(move |(a, b, w)| [a[axis].min(b[axis]) - w / 2.0, a[axis].max(b[axis]) + w / 2.0])
    };
    let (left, right) = (all(0).fold(f64::MAX, f64::min), all(0).fold(f64::MIN, f64::max));
    let height = new[0].2 * 8.0;
    assert!((left - place.at[0]).abs() < height * 0.3, "{left} not {}", place.at[0]);
    assert!((right - place.at[0] - place.width).abs() < height * 0.3, "{right} not {}", place.at[0] + place.width);
    let (bottom, top) = (all(1).fold(f64::MAX, f64::min), all(1).fold(f64::MIN, f64::max));
    assert!((place.at[1] - height * 0.4..place.at[1] + 0.01).contains(&bottom), "{bottom} for {}", place.at[1]);
    assert!((place.at[1] + height * 0.99..place.at[1] + height * 1.4).contains(&top), "{top} for {}", place.at[1]);
}

#[test]
fn t_drawexp_04_capitals_stand_on_the_line_and_are_as_tall_as_in_the_pdf() {
    let label = |name: &str| {
        let drawn = ViewOutcome::Drawn {
            model_origin: [100.0, 100.0],
            placements: Default::default(),
            visible: vec![],
            hidden: vec![],
            smooth: vec![],
            cut_faces: vec![],
            hatch: vec![],
            dimensions: vec![],
            cutting_lines: vec![cutting_line(name, [[90.0, 100.0], [90.0, 150.0]])],
            notes: vec![],
            part_numbers: None,
        };
        to_scene(&sheet_with(vec![view("", [100.0, 100.0], drawn)])).unwrap()
    };
    let bare = strokes(&label(""));
    let letters: Vec<_> = strokes(&label("H")).into_iter().filter(|stroke| !bare.contains(stroke)).collect();
    // One at each end, 5 mm tall and with its middle at the height of the end.
    let heights = letters.iter().flat_map(|(a, b, w)| [a[1].min(b[1]) - w / 2.0, a[1].max(b[1]) + w / 2.0]);
    let (low, high): (Vec<f64>, Vec<f64>) = heights.partition(|y| *y < 125.0);
    for (ends, middle) in [(low, 100.0), (high, 150.0)] {
        let (bottom, top) =
            (ends.iter().copied().fold(f64::MAX, f64::min), ends.iter().copied().fold(f64::MIN, f64::max));
        assert!((bottom - middle + 2.5).abs() < 1e-3 && (top - middle - 2.5).abs() < 1e-3, "{bottom} to {top}");
    }
}

#[test]
fn t_drawexp_04_an_empty_sheet_has_its_border_and_a_text_is_never_read_as_markup() {
    let (pdf, scene) = both(&empty_sheet());
    assert!(!strokes(&scene).is_empty() && !pdf.strokes.is_empty());
    let written = |title: &str| {
        let mut sheet = empty_sheet();
        sheet.title_block.title = title.to_owned();
        strokes(&to_scene(&sheet).unwrap()).len() - strokes(&scene).len()
    };
    let marked = "~{AB}";
    assert_eq!(written(marked), marked.chars().map(|sign| written(&sign.to_string())).sum::<usize>());
}

#[test]
fn t_drawexp_04_a_line_with_countless_dashes_is_drawn_solid() {
    let endless = ViewOutcome::Drawn {
        model_origin: [0.0, 0.0],
        placements: Default::default(),
        visible: vec![],
        hidden: vec![vec![[0.0, 0.0], [1e6, 0.0]]; 100],
        smooth: vec![],
        cut_faces: vec![],
        hatch: vec![],
        dimensions: vec![],
        cutting_lines: vec![],
        notes: vec![],
        part_numbers: None,
    };
    let scene = to_scene(&sheet_with(vec![view("", [50.0, 50.0], endless)])).unwrap();
    let empty = to_scene(&empty_sheet()).unwrap();
    assert_eq!(strokes(&scene).len(), strokes(&empty).len() + 100);
}
