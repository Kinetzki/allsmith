//! Schematics as PDF.

use std::sync::Arc;

use allsmith_electronics_model::{
    testing::{Sample, every_circuit_item},
    *,
};
use allsmith_flat_view::{page, pdf};

use crate::support::{
    area, around, assert_near, mm,
    pages::{component, state},
    sheets::{Layer, Sheet, Word, load, sheets, title},
};

fn file_of(sample: &Sample) -> Vec<u8> {
    pdf(&state(sample))
}

/// The only sheet of a circuit in which nothing but this text stands.
fn sheet_with(text: &str, place: TextPlace) -> Sheet {
    let mut sample = Sample::new();
    sample.page().texts = vec![Arc::new(PageText { id: MarkId::new(), text: text.into(), place })];
    sheets(&load(&file_of(&sample))).remove(0)
}

fn place(degrees: i32, horizontal: Horizontal) -> TextPlace {
    let style = TextStyle { horizontal, ..TextStyle::PAGE };
    TextPlace { at: mm(100.0, 50.0), angle: Angle::from_degrees(degrees), style, hidden: false }
}

#[test]
fn t_flat_04_three_pages_become_three_sheets_in_their_size() {
    let mut sample = Sample::new();
    sample.circuit.name = r"Fan (control) \ 5 Ω".into();
    let pages = [("Power", [297.0, 210.0]), (r"MCU (main) \ 1", [420.0, 594.0]), ("Ω µ 漢", [100.0, 50.8])];
    let sheet = |(name, [width, height]): (&str, [f64; 2])| {
        let [width, height] = [width, height].map(|side| Length::try_from(side).unwrap());
        Arc::new(Page { size: Size::new(width, height), ..Page::new(PageId::new(), name) })
    };
    sample.circuit.pages = pages.map(sheet).to_vec();
    let document = load(&file_of(&sample));
    assert_eq!(title(&document), sample.circuit.name);
    let sheets = sheets(&document);
    assert_eq!(sheets.iter().map(|sheet| sheet.title.as_str()).collect::<Vec<_>>(), pages.map(|(name, _)| name));
    assert_eq!(sheets.iter().map(|sheet| sheet.size).collect::<Vec<_>>(), pages.map(|(_, size)| size));
    // White paper is what is left when nothing is drawn.
    assert!(sheets.iter().all(|sheet| sheet.layers.is_empty() && sheet.words.is_empty()));
}

#[test]
fn t_flat_04_text_appears_as_it_is() {
    let cases = [
        ("brackets", "(a) [b] {c} <d> ((", vec!["(a) [b] {c} <d> (("]),
        ("backslash", r"C:\new\(1\) \\", vec![r"C:\new\(1\) \\"]),
        ("unicode", "10 kΩ ±5 %, µF, Привет", vec!["10 kΩ ±5 %, µF, Привет"]),
        ("without a letter in the font", "漢字 1", vec!["漢字 1"]),
        ("several lines", " one\n\ntwo and\tthree ", vec!["one", "two and\tthree"]),
        ("marked up", "~{RESET} V_{CC}", vec!["~{RESET} V_{CC}"]),
    ];
    for (name, text, lines) in cases {
        println!("{name}");
        let place = place(0, Horizontal::Center);
        let sheet = sheet_with(text, place);
        let [Layer { color, strokes, .. }] = sheet.layers.as_slice() else { panic!("one text in one colour") };
        assert_eq!(*color, [0, 0, 194]);
        let expected = place.patches(text).into_iter().map(|line| {
            let [from, to] = [line.core[0], line.core[line.core.len() - 1]].map(Point::mm);
            [from[0], from[1], to[0], to[1], 0.1524]
        });
        assert_near(strokes, &expected.collect::<Vec<_>>());
        assert_eq!(sheet.words.iter().map(|word| word.text.as_str()).collect::<Vec<_>>(), lines);
    }
}

#[test]
fn t_flat_04_a_letter_that_the_font_lacks_is_a_box() {
    let sheet = sheet_with("漢", place(0, Horizontal::Center));
    let strokes = &sheet.layers[0].strokes;
    let [left, bottom, right, top, pen] = [strokes[0][0], strokes[0][1], strokes[1][2], strokes[1][3], 0.1524];
    let expected = [
        [left, bottom, left, top, pen],
        [left, top, right, top, pen],
        [right, top, right, bottom, pen],
        [right, bottom, left, bottom, pen],
    ];
    assert_near(strokes, &expected);
    // KiCad's box is 14 units wide and 21 high, and a letter 21 units.
    assert_near(&[[(right - left).abs(), (top - bottom).abs()]], &[[1.27 * 14.0 / 21.0, 1.27]]);
}

#[test]
fn words_lie_on_the_strokes_that_show_them() {
    for degrees in [0, 90, 210] {
        for horizontal in [Horizontal::Left, Horizontal::Center, Horizontal::Right] {
            println!("{degrees} {horizontal:?}");
            let sheet = sheet_with("NRST\nΩ-+", place(degrees, horizontal));
            let [first, second] = sheet.words.as_slice() else { panic!("two lines") };
            // Every stroke lies in the box of its line and touches a side of it, once both are turned back.
            let (sin, cos) = (-f64::from(degrees).to_radians()).sin_cos();
            let level = |[x, y]: [f64; 2]| [x * cos - y * sin, x * sin + y * cos];
            let level_box = |word: &Word| {
                let ([left, bottom], [along, up]) = (level(word.at), word.sides.map(level));
                assert_near(&[[along[1], up[0]]], &[[0.0; 2]]);
                [left, bottom, left + along[0], bottom + up[1]]
            };
            let lines: Vec<_> = sheet.layers[0]
                .strokes
                .iter()
                .map(|[x1, y1, x2, y2, pen]| {
                    let ([x1, y1], [x2, y2]) = (level([*x1, *y1]), level([*x2, *y2]));
                    [x1, y1, x2, y2, *pen]
                })
                .collect();
            let (of_first, of_second) = lines.split_at(TextStyle::PAGE.patches("NRST").len());
            assert_near(&[level_box(first), level_box(second)], &[around(of_first), around(of_second)]);
        }
    }
}

#[test]
fn a_sheet_looks_like_its_page() {
    let mut sample = every_circuit_item();
    let turned = component(&mut sample, "r_2");
    (turned.units[0].turn, turned.units[0].mirrored) = (Turn::Quarter, true);
    let state = state(&sample);
    let sheets = sheets(&load(&pdf(&state)));
    assert_eq!(sheets.len(), sample.circuit.pages.len());
    for (sheet, drawn) in sheets.iter().zip(&sample.circuit.pages) {
        let scene = page(&state, drawn.id).unwrap();
        assert_eq!(sheet.size, scene.view.max);
        let pieces: Vec<_> = scene.pieces.iter().filter(|piece| piece.name != "paper").collect();
        assert_eq!(sheet.layers.len(), pieces.len());
        for (layer, piece) in sheet.layers.iter().zip(pieces) {
            println!("{}", piece.name);
            let [red, green, blue, opacity] = piece.color;
            assert_eq!((layer.color, 255), ([red, green, blue], opacity));
            assert_near(&layer.strokes, &piece.strokes.iter().map(|line| line.map(f64::from)).collect::<Vec<_>>());
            assert!((layer.area - area(piece)).abs() < 1e-3, "{} and {} mm²", layer.area, area(piece));
        }
    }
}

#[test]
fn a_file_tells_nothing_but_the_circuit() {
    let sample = every_circuit_item();
    let file = file_of(&sample);
    assert_eq!(file, file_of(&sample));
    let document = load(&file);
    let info = document.trailer.get(b"Info").unwrap().as_reference().unwrap();
    let keys = document.get_dictionary(info).unwrap().iter().map(|(key, _)| String::from_utf8_lossy(key));
    assert_eq!(keys.collect::<Vec<_>>(), ["Title", "Creator"]);
    assert!(document.trailer.get(b"ID").is_err());
}
