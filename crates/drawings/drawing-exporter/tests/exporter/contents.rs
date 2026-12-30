//! What a reader of the sheet finds on it.

use allsmith_doc_model::{DisplayUnits, ProjectionAngle};
use allsmith_drawing_exporter::{to_dxf, to_pdf};
use allsmith_sheet_model::{DimensionOutcome, ViewOutcome};

use crate::{dxf_reader, pdf_reader, sheets::*};

fn drawn(dimensions: Vec<allsmith_sheet_model::RenderedDimension>) -> ViewOutcome {
    ViewOutcome::Drawn {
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
    }
}

#[test]
fn t_drawexp_03_an_empty_sheet_still_has_its_border_and_title_block() {
    let mut sheet = empty_sheet();
    sheet.title_block.title = "Nothing yet".to_owned();
    let labels = ["Author", "Date", "Material", "Title", "Projection", "Number", "Revision", "Scale", "Units"];

    let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
    for text in labels.into_iter().chain(["Nothing yet", "First angle", "1:1"]) {
        page.text(text);
    }
    let border = page.strokes.iter().find(|stroke| stroke.is_closed && (stroke.width - 0.5).abs() < 1e-3).unwrap();
    for (actual, expected) in border.points.iter().flatten().zip([20.0, 10.0, 410.0, 10.0, 410.0, 287.0, 20.0, 287.0]) {
        assert!((actual - expected).abs() < 1e-3, "{:?}", border.points);
    }

    let dxf = dxf_reader::read(&to_dxf(&sheet).unwrap());
    let texts = dxf.texts();
    for text in labels.into_iter().chain(["Nothing yet", "First angle", "1:1"]) {
        assert!(texts.contains(&text.to_owned()), "{text} is missing from {texts:?}");
    }
}

#[test]
fn t_drawexp_01_the_title_block_shows_every_field() {
    let mut sheet = empty_sheet();
    sheet.sheet.projection = ProjectionAngle::Third;
    sheet.sheet.scale = 0.1;
    let title = &mut sheet.title_block;
    title.title = "Bearing cap".to_owned();
    title.number = "A-1042".to_owned();
    title.revision = "C".to_owned();
    title.author = "J. Doe".to_owned();
    title.date = "2026-12-23".to_owned();
    title.material = "EN AW-6082".to_owned();
    let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
    for text in ["Bearing cap", "A-1042", "C", "J. Doe", "2026-12-23", "EN AW-6082", "Third angle", "1:10"] {
        page.text(text);
    }
}

/// The tail of a y reaches a third of the letter height of 5 mm below its baseline.
#[test]
fn t_drawexp_01_the_tails_of_the_title_end_above_the_line_below_it() {
    let mut sheet = empty_sheet();
    sheet.title_block.title = "Vise body".to_owned();
    let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
    let baseline = page.text("Vise body").at[1];
    let corners = page.strokes.iter().flat_map(|stroke| &stroke.points).map(|point| point[1]);
    let line = corners.filter(|y| *y < baseline).fold(0.0, f64::max);
    assert!((baseline - line - 2.4).abs() < 1e-3, "{baseline} is {} above the line", baseline - line);
}

#[test]
fn t_drawexp_01_the_title_block_names_the_units() {
    for (units, shown, other) in [(DisplayUnits::Millimeters, "mm", "in"), (DisplayUnits::Inches, "in", "mm")] {
        let mut sheet = empty_sheet();
        sheet.units = units;
        pdf_reader::read(&to_pdf(&sheet).unwrap()).text(shown);
        let texts = dxf_reader::read(&to_dxf(&sheet).unwrap()).texts();
        assert!(texts.iter().any(|text| text == shown) && !texts.iter().any(|text| text == other), "{texts:?}");
    }
}

/// ISO 5456: with first angle the cone is left of its round view, with third angle right of it.
#[test]
fn t_drawexp_01_the_projection_symbol_matches_the_angle() {
    for (projection, cone_is_left) in [(ProjectionAngle::First, true), (ProjectionAngle::Third, false)] {
        let mut sheet = empty_sheet();
        sheet.sheet.projection = projection;
        let dxf = dxf_reader::read(&to_dxf(&sheet).unwrap());
        let outlines = dxf.on_layer("TITLE_BLOCK");
        let outlines = outlines.iter().filter(|entity| entity.kind == "LWPOLYLINE").map(|entity| entity.points());
        let middle = |points: &[[f64; 2]]| points.iter().map(|point| point[0]).sum::<f64>() / points.len() as f64;
        let circle = outlines.clone().find(|points| points.len() > 20).unwrap();
        let cone = outlines.clone().find(|points| points.len() == 4 && points[0][1] != points[1][1]).unwrap();
        assert_eq!(middle(&cone) < middle(&circle), cone_is_left, "{projection:?}");
        let height = |x: f64| {
            let ys: Vec<f64> = cone.iter().filter(|point| point[0] == x).map(|point| point[1]).collect();
            (ys[0] - ys[1]).abs()
        };
        assert!(height(cone[0][0]) < height(cone[1][0]), "the narrow end is on the left");
    }
}

#[test]
fn t_drawexp_01_dimension_text_is_centred_where_the_sheet_says() {
    let value = size("⌀8", vec![vec![plain("⌀8")]]);
    let sheet = sheet_with(vec![view("", [100.0, 100.0], drawn(vec![dimension([120.0, 130.0], value)]))]);
    let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
    let text = page.text("⌀8");
    assert!((text.at[0] + text.width / 2.0 - 120.0).abs() < 1e-3);
    assert!((text.at[1] + 3.5 / 2.0 - 130.0).abs() < 1e-3);
    assert!(!text.glyphs.contains(&0), "the font has every sign");
}

#[test]
fn t_drawexp_01_a_dangling_dimension_is_a_question_mark_with_a_leader() {
    let lost = DimensionOutcome::Dangling { reason: "the referenced shape no longer exists".to_owned() };
    let sheet = sheet_with(vec![view("Front", [100.0, 100.0], drawn(vec![dimension([130.0, 100.0], lost)]))]);
    let dxf = dxf_reader::read(&to_dxf(&sheet).unwrap());
    let shown = dxf.on_layer("DIMENSIONS");
    let kinds: Vec<&str> = shown.iter().map(|entity| entity.kind.as_str()).collect();
    assert_eq!(kinds, ["LINE", "TEXT"]);
    assert_eq!(shown[0].points(), [[126.5, 100.0], [116.5, 100.0]], "from the text towards the view");
    assert_eq!(shown[1].text(), "?");
    assert!(pdf_reader::read(&to_pdf(&sheet).unwrap()).contents().contains(&"?"));
}

#[test]
fn t_drawexp_01_a_failed_view_is_a_boxed_note_with_its_reason() {
    let sheet =
        sheet_with(vec![view("Section A-A", [150.0, 150.0], failed("the section plane does not cut the model"))]);
    let dxf = dxf_reader::read(&to_dxf(&sheet).unwrap());
    let notes = dxf.on_layer("NOTES");
    let texts: Vec<String> = notes.iter().filter(|entity| entity.kind == "TEXT").map(|entity| entity.text()).collect();
    assert_eq!(texts.join(" "), "Section A-A cannot be drawn: the section plane does not cut the model");

    let frame = notes.iter().find(|entity| entity.kind == "LWPOLYLINE").unwrap().points();
    let ([left, bottom], [right, top]) = (frame[0], frame[2]);
    assert_eq!([(left + right) / 2.0, (bottom + top) / 2.0], [150.0, 150.0]);
    for text in notes.iter().filter(|entity| entity.kind == "TEXT") {
        let (x, y) = (text.number(10), text.number(20));
        assert!(x > left && x < right && y > bottom && y + 2.5 < top, "({x}, {y}) is in the box");
    }
}

#[test]
fn t_drawexp_01_views_are_captioned_below_everything_they_show() {
    let dxf = dxf_reader::read(&to_dxf(&plate_at(1.0)).unwrap());
    let caption = dxf.on_layer("NOTES")[0].clone();
    assert_eq!(caption.text(), "Front");
    // The dimension's text reaches down to 178.25.
    assert_eq!([caption.number(11), caption.number(21)], [100.0, 169.75]);

    let mut sheet = plate_at(1.0);
    let ViewOutcome::Drawn { cutting_lines, .. } = &mut sheet.views[0].outcome else { unreachable!() };
    cutting_lines.push(cutting_line("B", [[80.0, 160.0], [80.0, 218.0]]));
    let dxf = dxf_reader::read(&to_dxf(&sheet).unwrap());
    // Half of the letter's 5 mm lies below the end of the line, which is lower than the corner of the arrowhead.
    assert_eq!(dxf.on_layer("NOTES")[0].number(21), 157.5 - 8.5);
}

#[test]
fn t_drawexp_01_a_cutting_line_without_a_label_has_no_letters() {
    let mut sheet = plate_at(1.0);
    let ViewOutcome::Drawn { cutting_lines, .. } = &mut sheet.views[0].outcome else { unreachable!() };
    cutting_lines[0].label.clear();
    let dxf = dxf_reader::read(&to_dxf(&sheet).unwrap());
    let kinds: Vec<&str> = dxf.on_layer("CUTTING_ENDS").iter().map(|entity| entity.kind.as_str()).collect();
    assert_eq!(kinds, ["LINE", "LINE", "SOLID", "LINE", "LINE", "SOLID"]);
}
