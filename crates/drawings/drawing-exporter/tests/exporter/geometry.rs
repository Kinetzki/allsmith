//! Where things land on the page, and with which pen.

use allsmith_drawing_exporter::{to_dxf, to_pdf};
use allsmith_sheet_model::ViewOutcome;

use crate::{dxf_reader, pdf_reader, pdf_reader::Stroke, sheets::*};

fn assert_points(actual: &[[f64; 2]], expected: &[[f64; 2]], what: &str) {
    assert_eq!(actual.len(), expected.len(), "{what}: {actual:?}");
    for (a, e) in actual.iter().zip(expected) {
        assert!((a[0] - e[0]).abs() < 1e-3 && (a[1] - e[1]).abs() < 1e-3, "{what}: {actual:?} not {expected:?}");
    }
}

#[test]
fn t_drawexp_01_the_page_has_the_size_of_the_sheet() {
    for [width, height] in [[420.0, 297.0], [210.0, 297.0], [100.0, 80.0], [1189.0, 841.0]] {
        let mut sheet = empty_sheet();
        (sheet.sheet.width, sheet.sheet.height) = (width, height);
        let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
        assert_points(&[page.size], &[[width, height]], "PDF page");
        for stroke in &page.strokes {
            for [x, y] in &stroke.points {
                assert!((0.0..=width).contains(x) && (0.0..=height).contains(y), "({x}, {y}) is on the page");
            }
        }

        let dxf = dxf_reader::read(&to_dxf(&sheet).unwrap());
        let limits = dxf.header("$LIMMAX");
        assert_eq!([limits[0].1.parse(), limits[1].1.parse()], [Ok(width), Ok(height)]);
        assert_eq!(dxf.header("$INSUNITS")[0].1, "4", "millimetres");
        assert_eq!(dxf.header("$ACADVER")[0].1, "AC1015");
    }
}

#[test]
fn t_drawexp_01_geometry_keeps_the_sheet_scale_in_both_formats() {
    for (scale, label) in [(1.0, "1:1"), (0.5, "1:2"), (2.0, "2:1")] {
        let sheet = plate_at(scale);
        let at = |x: f64, y: f64| [100.0 + x * scale, 200.0 + y * scale];
        let outline = [at(-20.0, -5.0), at(20.0, -5.0), at(20.0, 5.0), at(-20.0, 5.0)];
        let bend = [at(0.0, 0.0), at(3.0, 1.0), at(4.0, 4.0)];
        let hidden = [at(7.0, -5.0), at(7.0, 5.0)];
        let hatch = [at(-20.0, -5.0), at(-10.0, 5.0)];
        let width = [[100.0 - 20.0 * scale, 180.0], [100.0 + 20.0 * scale, 180.0]];

        let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
        let with_pen = |width: f64, is_dashed: bool| -> Vec<&Stroke> {
            let same = |stroke: &&Stroke| (stroke.width - width).abs() < 1e-3 && stroke.dash.is_empty() != is_dashed;
            page.strokes.iter().filter(same).collect()
        };
        let thick = with_pen(0.5, false);
        assert_points(&thick[0].points, &outline, "cut outline");
        assert!(thick[0].is_closed);
        assert_points(&thick[1].points, &bend, "visible line");
        assert!(!thick[1].is_closed);
        let dashed = with_pen(0.25, true);
        assert_eq!(dashed.len(), 2);
        assert_points(&dashed[0].points, &hidden, "hidden line");
        assert_points(&[[dashed[0].dash[0], dashed[0].dash[1]]], &[[3.0, 1.5]], "dashes");
        assert_points(&with_pen(0.18, false)[0].points, &hatch, "hatch");
        assert_points(&with_pen(0.25, false)[0].points, &width, "dimension line");
        page.text(label);

        let dxf = dxf_reader::read(&to_dxf(&sheet).unwrap());
        let visible = dxf.on_layer("VISIBLE");
        assert_points(&visible[0].points(), &outline, "cut outline");
        assert_eq!(visible[0].get(70), Some("1"), "closed");
        assert_points(&visible[1].points(), &bend, "visible line");
        assert_eq!(visible[1].get(70), Some("0"), "open");
        assert_points(&dxf.on_layer("HIDDEN")[0].points(), &hidden, "hidden line");
        assert_points(&dxf.on_layer("HATCH")[0].points(), &hatch, "hatch");
        assert_points(&dxf.on_layer("DIMENSIONS")[0].points(), &width, "dimension line");
        assert!(dxf.texts().contains(&label.to_owned()));
    }
}

#[test]
fn t_drawexp_01_a_cutting_line_is_narrow_with_wide_ends_arrows_and_letters() {
    let sheet = plate_at(1.0);
    let line = [[90.0, 182.0], [90.0, 218.0]];
    let wide = [
        [[90.0, 182.0], [90.0, 188.0]],
        [[100.0, 182.0], [95.0, 182.0]],
        [[90.0, 218.0], [90.0, 212.0]],
        [[100.0, 218.0], [95.0, 218.0]],
    ];

    let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
    let shows = |points: &[[f64; 2]; 2]| {
        let is_there = |stroke: &&Stroke| {
            stroke.points.len() == 2
                && stroke.points.iter().flatten().zip(points.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-3)
        };
        page.strokes.iter().find(is_there).unwrap_or_else(|| panic!("no line at {points:?}"))
    };
    let narrow = shows(&line);
    assert!((narrow.width - 0.25).abs() < 1e-3);
    for (dash, expected) in narrow.dash.iter().zip([6.0, 1.0, 0.5, 1.0]) {
        assert!((dash - expected).abs() < 1e-3, "{:?}", narrow.dash);
    }
    assert_eq!(narrow.dash.len(), 4);
    for stroke in wide.iter().map(shows) {
        assert!((stroke.width - 0.5).abs() < 1e-3 && stroke.dash.is_empty());
    }
    let letters: Vec<_> = page.texts.iter().filter(|text| text.content == "A").collect();
    assert_eq!(letters.len(), 2);
    for (letter, y) in letters.iter().zip([182.0, 218.0]) {
        assert_points(&[[letter.at[0] + letter.width / 2.0, letter.at[1]]], &[[103.0, y - 2.5]], "letter");
    }

    let dxf = dxf_reader::read(&to_dxf(&sheet).unwrap());
    assert_points(&dxf.on_layer("CUTTING_LINES")[0].points(), &line, "line");
    let ends = dxf.on_layer("CUTTING_ENDS");
    let strokes = ends.iter().filter(|entity| entity.kind == "LINE");
    for (stroke, expected) in strokes.zip(&wide) {
        assert_points(&stroke.points(), expected, "wide end or arrow");
    }
    let heights: Vec<f64> = ends.iter().filter(|entity| entity.kind == "TEXT").map(|text| text.number(40)).collect();
    assert_eq!(heights, [5.0, 5.0]);
}

#[test]
fn t_drawexp_01_dxf_layers_carry_the_line_weights() {
    let dxf = dxf_reader::read(&to_dxf(&plate_at(1.0)).unwrap());
    let layer = |name: &str| dxf.layers.iter().find(|layer| layer.get(2) == Some(name)).unwrap();
    for (name, weight, line_type) in [
        ("VISIBLE", "50", "Continuous"),
        ("HIDDEN", "25", "HIDDEN"),
        ("DIMENSIONS", "25", "Continuous"),
        ("HATCH", "18", "Continuous"),
        ("CUTTING_LINES", "25", "CENTER"),
        ("CUTTING_ENDS", "50", "Continuous"),
    ] {
        assert_eq!(layer(name).get(370), Some(weight), "{name}");
        assert_eq!(layer(name).get(6), Some(line_type), "{name}");
    }
    for (name, dashes, length) in [("HIDDEN", &[3.0, -1.5][..], 4.5), ("CENTER", &[6.0, -1.0, 0.5, -1.0], 8.5)] {
        let dashed = dxf.line_types.iter().find(|line_type| line_type.get(2) == Some(name)).unwrap();
        assert_eq!(dashed.numbers(49), dashes);
        assert_eq!((dashed.number(73), dashed.number(40)), (dashes.len() as f64, length));
    }
}

/// Without flag 128 CAD programs start the dashes anew at every point. The pieces of a curve are
/// shorter than a dash, so it would look solid.
#[test]
fn t_drawexp_01_the_dashes_of_a_hidden_curve_run_on_across_its_points() {
    let mut sheet = plate_at(1.0);
    let ViewOutcome::Drawn { hidden, .. } = &mut sheet.views[0].outcome else { unreachable!() };
    hidden.push(vec![[90.0, 200.0], [91.0, 200.5], [92.0, 200.0]]);
    let dxf = dxf_reader::read(&to_dxf(&sheet).unwrap());
    let flags_on = |layer: &str| -> Vec<&str> { dxf.on_layer(layer).iter().filter_map(|line| line.get(70)).collect() };
    assert_eq!(flags_on("HIDDEN"), ["128"]);
    assert_eq!(flags_on("VISIBLE"), ["1", "0"], "solid lines need no such flag");
}

/// The two encoders must not drift apart: same lines, same fills, same texts, same places.
#[test]
fn t_drawexp_01_pdf_and_dxf_show_the_same_page() {
    let mut sheet = plate_at(1.0);
    sheet.views.push(view("Side", [200.0, 200.0], failed("the geometry worker crashed")));
    sheet.title_block.title = "Plate".to_owned();
    let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
    let dxf = dxf_reader::read(&to_dxf(&sheet).unwrap());

    let of_kind = |kinds: &[&str]| dxf.entities.iter().filter(|e| kinds.contains(&e.kind.as_str())).collect::<Vec<_>>();
    let lines = of_kind(&["LINE", "LWPOLYLINE"]);
    assert_eq!(lines.len(), page.strokes.len());
    for (line, stroke) in lines.iter().zip(&page.strokes) {
        assert_points(&stroke.points, &line.points(), "line");
        assert_eq!(stroke.is_closed, line.get(70) == Some("1"));
    }
    let solids = of_kind(&["SOLID"]);
    assert_eq!(solids.len(), 4);
    assert_eq!(solids.len(), page.fills.len());
    for (solid, fill) in solids.iter().zip(&page.fills) {
        assert_points(fill, &solid.points(), "arrowhead");
    }
    let texts = of_kind(&["TEXT"]);
    assert_eq!(texts.len(), page.texts.len());
    for (text, shown) in texts.iter().zip(&page.texts) {
        assert_eq!(text.text(), shown.content);
        let is_centred = text.get(72) == Some("1");
        let start = [text.number(10) - if is_centred { shown.width / 2.0 } else { 0.0 }, text.number(20)];
        assert_points(&[shown.at], &[start], &shown.content);
    }
}
