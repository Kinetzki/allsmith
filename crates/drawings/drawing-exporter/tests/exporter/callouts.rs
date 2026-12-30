//! Texts of several rows and pieces, and what else came with hole callouts and tolerances.

use allsmith_drawing_exporter::{to_dxf, to_pdf, to_scene};
use allsmith_sheet_model::{RenderedDimension, RenderedSheet, TextPiece, ViewOutcome};

use crate::{
    dxf_reader,
    pdf_reader::{self, PdfPage, PdfText},
    sheets::*,
};

const SIGNS: &str = "4× ⌀6.6 ±0.1 ↧10 ⌴ ⌵ −+°";

fn with_dimensions(dimensions: Vec<RenderedDimension>) -> RenderedSheet {
    let drawn = ViewOutcome::Drawn {
        model_origin: [0.0; 2],
        placements: Default::default(),
        visible: vec![],
        hidden: vec![],
        smooth: vec![],
        cut_faces: vec![],
        hatch: vec![],
        dimensions,
        cutting_lines: vec![],
        notes: vec![],
        part_numbers: None,
    };
    sheet_with(vec![view("", [100.0, 100.0], drawn)])
}

fn with_text(rows: Vec<Vec<TextPiece>>) -> PdfPage {
    pdf_reader::read(&to_pdf(&with_dimensions(vec![dimension([120.0, 130.0], size("", rows))])).unwrap())
}

fn middle(text: &PdfText) -> f64 {
    text.at[0] + text.width / 2.0
}

fn assert_near(actual: f64, expected: f64, what: &str) {
    assert!((actual - expected).abs() < 1e-3, "{what}: {actual}, not {expected}");
}

#[test]
fn t_drawexp_12_every_sign_of_a_callout_is_drawn_and_stays_a_text() {
    let sheet = with_dimensions(vec![dimension([120.0, 130.0], size(SIGNS, vec![vec![plain(SIGNS)]]))]);
    let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
    let shown = page.text(SIGNS);
    assert!(!shown.glyphs.contains(&0), "{:?}", shown.glyphs);
    let sign_of = |sign: char| shown.glyphs[SIGNS.chars().position(|other| other == sign).unwrap()];
    assert_ne!(sign_of('⌴'), sign_of('⌵'));

    let dxf = dxf_reader::read(&to_dxf(&sheet).unwrap());
    let entity = dxf.on_layer("DIMENSIONS")[0];
    assert_eq!((entity.text().as_str(), entity.get(7)), (SIGNS, Some("Dimensions")), "in a font with all signs");

    let strokes = |text: &str| {
        let sheet = with_dimensions(vec![dimension([120.0, 130.0], size(text, vec![vec![plain(text)]]))]);
        to_scene(&sheet).unwrap().pieces.iter().map(|piece| piece.strokes.len()).sum::<usize>()
    };
    for sign in SIGNS.chars().filter(|sign| !sign.is_whitespace()) {
        assert!(strokes(&sign.to_string()) > strokes(" "), "{sign} is in a picture");
    }
}

/// Rows of 3.5 high letters are 5.6 apart, around the middle of the text.
#[test]
fn t_drawexp_12_rows_stand_below_each_other() {
    let rows = ["4× M6x1", "⌀5 ↧10", "⌴ ⌀11 ↧6.4"];
    let page = with_text(rows.map(|row| vec![plain(row)]).to_vec());
    for (row, level) in rows.into_iter().zip([135.6, 130.0, 124.4]) {
        let shown = page.text(row);
        assert_near(middle(shown), 120.0, row);
        assert_near(shown.at[1], level - 1.75, row);
    }
}

#[test]
fn t_drawexp_12_two_limits_stand_above_each_other_behind_their_size() {
    let page = with_text(vec![vec![plain("4× ⌀6.6"), stacked("+0.20", "−0.15"), plain("↧10")]]);
    let [size, upper, lower, depth] = ["4× ⌀6.6", "+0.20", "−0.15", "↧10"].map(|text| page.text(text));
    let end = |text: &PdfText| text.at[0] + text.width;
    assert_near(upper.at[0], end(size) + 0.8, "a gap in front of the upper one");
    assert_near(lower.at[0], upper.at[0], "both begin at the same place");
    assert_near(depth.at[0], end(upper) + 0.8, "a gap behind them");
    assert_near((size.at[0] + end(depth)) / 2.0, 120.0, "the middle of the row");
    assert_near(size.at[1], 128.25, "the size");
    assert_near(upper.at[1], 130.5, "the upper one");
    assert_near(lower.at[1], 127.0, "the lower one");
}

/// The digits of a 0 stand at the digits of the other number, because it has no sign.
#[test]
fn t_drawexp_12_a_limit_of_zero_stands_at_the_digits() {
    for (upper, lower, zero, other) in [("+0.1", "0", "0", "+0.1"), ("0", "−0.1", "0", "−0.1")] {
        let page = with_text(vec![vec![plain("40"), stacked(upper, lower), plain(")")]]);
        let sign = page.text(other).width - pdf_width_of("0.1");
        assert_near(page.text(zero).at[0], page.text(other).at[0] + sign, "behind the sign");
        let end = page.text(other).at[0] + page.text(other).width;
        assert_near(page.text(")").at[0], end + 0.8, "the wider one counts");
    }
}

fn pdf_width_of(small: &str) -> f64 {
    with_text(vec![vec![stacked(small, "−0.1")]]).text(small).width
}

#[test]
fn t_drawexp_12_a_smooth_edge_is_thin_and_solid_on_a_layer_of_its_own() {
    let mut sheet = plate_at(1.0);
    let ViewOutcome::Drawn { smooth, .. } = &mut sheet.views[0].outcome else { unreachable!() };
    smooth.push(vec![[91.0, 195.0], [91.0, 205.0]]);
    let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
    let stroke = page.strokes.iter().find(|stroke| (stroke.points[0][0] - 91.0).abs() < 1e-3).unwrap();
    assert!((stroke.width - 0.25).abs() < 1e-3 && stroke.dash.is_empty(), "{stroke:?}");

    let dxf = dxf_reader::read(&to_dxf(&sheet).unwrap());
    let [line] = dxf.on_layer("SMOOTH")[..] else { panic!("one line on its layer") };
    assert_eq!(line.points(), [[91.0, 195.0], [91.0, 205.0]]);
    let layer = dxf.layers.iter().find(|layer| layer.get(2) == Some("SMOOTH")).unwrap();
    assert_eq!((layer.get(370), layer.get(6)), (Some("25"), Some("Continuous")));
}

#[test]
fn t_drawexp_12_the_general_tolerance_has_a_cell_only_when_there_is_one() {
    let mut sheet = empty_sheet();
    let material = "Glass-fibre polyamide 6";
    sheet.title_block.material = material.to_owned();
    for (tolerances, cells) in [("", 9), (" \n", 9), ("ISO 2768-m", 10)] {
        sheet.title_block.tolerances = tolerances.to_owned();
        let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
        let widths: Vec<f64> = page
            .strokes
            .iter()
            .filter(|stroke| stroke.is_closed && stroke.points.len() == 4 && (stroke.width - 0.25).abs() < 1e-3)
            .map(|stroke| stroke.points[1][0] - stroke.points[0][0])
            .collect();
        let has_label = page.contents().contains(&"General tolerance");
        assert_eq!((widths.len(), has_label), (cells + 1, cells == 10), "{widths:?} with the cone of the symbol");
        // The upper row of the block is 180 wide in both cases.
        assert_near(page.text(material).at[0], 331.5, "the material stays where it was");
        let (width, room) = (page.text(material).width, if has_label { 42.0 } else { 77.0 });
        assert!(width < room + 1e-3, "{width} in {room}");
        if has_label {
            assert_near(page.text(tolerances).at[0], 376.5, "beside the material");
        }
    }
}
