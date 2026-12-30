//! Texts, surface marks, the numbers of parts, and the table of parts.

use allsmith_doc_model::{InstanceId, NoteId, Point2};
use allsmith_drawing_exporter::{to_dxf, to_pdf, to_scene};
use allsmith_sheet_model::{
    Leader, LeaderEnd, NoteRow, PaperCircle, PartNumber, PartNumbers, RenderedNote, RenderedPartsList, RenderedSheet,
    SheetCell, ViewOutcome,
};
use uuid::Uuid;

use crate::{
    dxf_reader::{self, Dxf},
    pdf_reader::{self, PdfPage, Stroke},
    sheets::*,
};

fn note(at: Point2, rows: &[&str]) -> RenderedNote {
    let row = |(index, text): (usize, &&str)| NoteRow {
        at: [at[0], at[1] - 3.5 - 5.6 * index as f64],
        text: (*text).to_owned(),
    };
    RenderedNote {
        id: NoteId(Uuid::nil()),
        at,
        text: rows.join(" "),
        rows: rows.iter().enumerate().map(row).collect(),
        strokes: vec![],
        circle: None,
        leader: None,
        problem: None,
    }
}

fn with_leader(note: RenderedNote, line: &[Point2], end: LeaderEnd) -> RenderedNote {
    RenderedNote { leader: Some(Leader { line: line.to_vec(), end }), ..note }
}

/// On a view when `is_in_view`, and right on the sheet otherwise.
fn with_notes(notes: Vec<RenderedNote>, is_in_view: bool) -> RenderedSheet {
    let mut sheet = plate_at(1.0);
    let ViewOutcome::Drawn { notes: in_view, .. } = &mut sheet.views[0].outcome else { unreachable!() };
    *(if is_in_view { in_view } else { &mut sheet.notes }) = notes;
    sheet
}

fn read(sheet: &RenderedSheet) -> (PdfPage, Dxf) {
    (pdf_reader::read(&to_pdf(sheet).unwrap()), dxf_reader::read(&to_dxf(sheet).unwrap()))
}

fn assert_near(actual: Point2, expected: Point2, what: &str) {
    let off = (actual[0] - expected[0]).hypot(actual[1] - expected[1]);
    assert!(off < 1e-3, "{what}: {actual:?} should be {expected:?}");
}

/// The thin line that runs through these points.
fn stroke<'a>(page: &'a PdfPage, points: &[Point2]) -> &'a Stroke {
    let is_same = |stroke: &&Stroke| {
        let pairs = || stroke.points.iter().zip(points);
        stroke.points.len() == points.len() && pairs().all(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-3)
    };
    let found = page.strokes.iter().find(is_same).unwrap_or_else(|| panic!("{points:?} is missing"));
    assert!((found.width - 0.25).abs() < 1e-6 && found.dash.is_empty(), "{found:?}");
    found
}

/// Circles as their middles and radii.
fn circles(page: &PdfPage) -> Vec<(Point2, f64)> {
    let round = page.strokes.iter().filter(|stroke| stroke.is_closed && stroke.points.len() == 48);
    round
        .map(|Stroke { points, .. }| {
            let middle = [0, 1].map(|axis| points.iter().map(|point| point[axis]).sum::<f64>() / 48.0);
            let radii = points.iter().map(|point| (point[0] - middle[0]).hypot(point[1] - middle[1]));
            (middle, radii.fold(0.0, f64::max))
        })
        .collect()
}

#[test]
fn t_drawexp_13_a_note_is_written_as_texts_row_by_row() {
    let rows = [
        "Deburr (all edges) ((",
        r"See C:\parts\new \P {\fArial;x}",
        "%%c 50%% ^J <</Type>>",
        "4× ⌀6.6 ↧10",
        "Line 5",
        "Line 6",
        "Line 7",
        "Line 8",
        "Größe ±0,1",
        "Диаметр",
    ];
    for is_in_view in [true, false] {
        let (page, dxf) = read(&with_notes(vec![note([140.0, 330.0], &rows)], is_in_view));
        let on_layer = dxf.on_layer("NOTES");
        for (index, row) in rows.iter().enumerate() {
            let at = [140.0, 326.5 - 5.6 * index as f64];
            assert_near(page.text(row).at, at, row);
            assert!(!page.text(row).glyphs.contains(&0), "{row:?} has a picture for every character");
            let entity = on_layer.iter().find(|entity| entity.kind == "TEXT" && entity.text() == *row);
            let entity = entity.unwrap_or_else(|| panic!("{row:?} is missing in the DXF"));
            assert_near([entity.number(10), entity.number(20)], at, row);
            let style = if row.contains('⌀') { "Dimensions" } else { "Standard" };
            assert_eq!(entity.get(7), Some(style), "{row:?} needs a font that has its signs");
        }
        let plain = read(&with_notes(vec![], is_in_view));
        assert_eq!(page.texts.len(), plain.0.texts.len() + 10);
        assert_eq!(dxf.entities.len(), plain.1.entities.len() + 10, "nothing but ten texts");
    }
}

#[test]
fn t_drawexp_13_the_three_forms_of_the_mark_are_drawn() {
    let legs =
        vec![[[140.0, 300.0], [137.1, 305.0]], [[140.0, 300.0], [146.1, 310.5]], [[146.1, 310.5], [160.0, 310.5]]];
    let across = [[137.1, 305.0], [142.9, 305.0]];
    let circle = PaperCircle { center: [140.0, 303.3], radius: 1.67 };
    for (strokes, circle) in
        [(legs.clone(), None), ([legs.clone(), vec![across]].concat(), None), (legs.clone(), Some(circle))]
    {
        let mark = RenderedNote { strokes: strokes.clone(), circle, ..note([140.0, 300.0], &["Ra 3.2"]) };
        let (page, dxf) = read(&with_notes(vec![mark], true));
        for ends in &strokes {
            stroke(&page, ends);
        }
        let own: Vec<_> = circles(&page).into_iter().filter(|(middle, _)| middle[1] > 250.0).collect();
        assert_eq!(own.len(), usize::from(circle.is_some()));
        for (middle, radius) in own {
            assert_near(middle, [140.0, 303.3], "its circle");
            assert!((radius - 1.67).abs() < 1e-3, "{radius}");
        }
        let lines = dxf.on_layer("NOTES").iter().filter(|entity| entity.kind != "TEXT").count();
        assert_eq!(lines, strokes.len() + usize::from(circle.is_some()));
        page.text("Ra 3.2");
    }
}

#[test]
fn t_drawexp_13_a_leader_ends_in_an_arrow_a_dot_or_a_question_mark() {
    let line = [[139.0, 240.0], [136.0, 240.0], [116.0, 225.0]];
    let fills = |page: &PdfPage| page.fills.iter().filter(|fill| fill[0][1] > 220.0).cloned().collect::<Vec<_>>();
    let shown = |end: LeaderEnd| {
        let (page, dxf) = read(&with_notes(vec![with_leader(note([140.0, 242.0], &["Here"]), &line, end)], true));
        stroke(&page, &line);
        (page, dxf)
    };

    let (page, dxf) = shown(LeaderEnd::Arrow);
    let [arrow] = fills(&page).try_into().unwrap();
    assert_near(arrow[0], [116.0, 225.0], "its tip is on the edge");
    // The line comes with a slope of 3 in 4, so 3 mm back is 2.4 to the right and 1.8 up.
    let back = [(arrow[1][0] + arrow[2][0]) / 2.0, (arrow[1][1] + arrow[2][1]) / 2.0];
    assert_near(back, [118.4, 226.8], "it lies along the last part of the line");
    let layers: Vec<_> = dxf.on_layer("NOTES").iter().map(|entity| entity.kind.clone()).collect();
    assert!(layers.contains(&"SOLID".to_owned()), "{layers:?}");

    let (page, _) = shown(LeaderEnd::Dot);
    let dot = fills(&page);
    assert!(dot.len() > 5, "{dot:?}");
    let reach = |corner: &Point2| (corner[0] - 116.0).hypot(corner[1] - 225.0);
    let farthest = dot.iter().flatten().map(reach).fold(0.0, f64::max);
    assert!((farthest - 0.625).abs() < 1e-3, "five times as wide as the line: {farthest}");

    let (page, _) = shown(LeaderEnd::Lost { mark_at: [113.0, 222.0] });
    assert!(fills(&page).is_empty());
    let mark = page.text("?");
    assert_near([mark.at[0] + mark.width / 2.0, mark.at[1] + 1.75], [113.0, 222.0], "around its middle");

    let nowhere = with_leader(note([140.0, 242.0], &["Here"]), &[[1.0, 1.0], [1.0, 1.0]], LeaderEnd::Arrow);
    assert!(to_pdf(&with_notes(vec![nowhere], true)).is_ok(), "a leader without a direction has no arrow");
}

/// Its place below the lowest thing in the view does not depend on where somebody puts a note.
#[test]
fn t_drawexp_13_a_note_does_not_move_the_name_of_its_view() {
    let at = |sheet: &RenderedSheet| pdf_reader::read(&to_pdf(sheet).unwrap()).text("Front").at;
    let before = at(&plate_at(1.0));
    assert_eq!(at(&with_notes(vec![note([100.0, 90.0], &["Far below"])], true)), before);
}

fn number(number: u32, at: Point2, leader: Option<[Point2; 2]>) -> PartNumber {
    let text_height = if number > 99 { 2.5 } else { 3.5 };
    PartNumber { number, instance: InstanceId(Uuid::nil()), name: "Screw".to_owned(), at, text_height, leader }
}

#[test]
fn t_drawexp_13_numbers_stand_in_the_middle_of_their_circles() {
    let numbers = vec![
        number(1, [60.0, 260.0], Some([[62.7, 256.4], [90.0, 220.0]])),
        number(12, [100.0, 200.0], None),
        number(104, [140.0, 260.0], Some([[137.3, 256.4], [110.0, 220.0]])),
    ];
    let mut sheet = plate_at(1.0);
    let ViewOutcome::Drawn { part_numbers, .. } = &mut sheet.views[0].outcome else { unreachable!() };
    *part_numbers = Some(PartNumbers { numbers: numbers.clone(), left_out: vec!["Pin".to_owned()], problem: None });
    let (page, dxf) = read(&sheet);
    let drawn = circles(&page);
    for PartNumber { number, at, text_height, leader, .. } in &numbers {
        let (_, radius) = drawn.iter().find(|(middle, _)| (middle[0] - at[0]).hypot(middle[1] - at[1]) < 1e-3).unwrap();
        assert!((radius - 4.5).abs() < 1e-3, "{radius}");
        let shown = page.text(&number.to_string());
        assert_near([shown.at[0] + shown.width / 2.0, shown.at[1] + text_height / 2.0], *at, "in its middle");
        assert!(shown.width < 8.0, "{number} fits into its circle: {}", shown.width);
        if let Some(ends) = leader {
            stroke(&page, ends);
            let is_at_the_end = |fill: &&Vec<Point2>| fill.iter().all(|at| (at[0] - ends[1][0]).abs() < 0.63);
            assert!(page.fills.iter().any(|fill| is_at_the_end(&fill)), "a dot on the part");
        }
    }
    assert!(!page.contents().contains(&"Pin"), "what is left out is told in the window");
    let texts = dxf.on_layer("NOTES").iter().filter(|entity| entity.kind == "TEXT").count();
    assert_eq!(texts, 4, "three numbers and the name of the view");
}

/// The name of a view stands below its numbers.
#[test]
fn t_drawexp_13_the_name_makes_room_for_numbers_below_the_view() {
    let mut sheet = plate_at(1.0);
    let ViewOutcome::Drawn { part_numbers, .. } = &mut sheet.views[0].outcome else { unreachable!() };
    let numbers = vec![number(1, [100.0, 160.0], Some([[100.0, 164.5], [100.0, 200.0]]))];
    *part_numbers = Some(PartNumbers { numbers, left_out: vec![], problem: None });
    let page = pdf_reader::read(&to_pdf(&sheet).unwrap());
    let name = page.text("Front");
    assert!((name.at[1] - (155.5 - 8.5)).abs() < 1e-3, "{name:?}");
}

#[test]
fn t_drawexp_13_the_parts_list_is_a_table_of_texts() {
    let long = "Mounting bracket for the front wheel of the trailer, left side, with a very long name indeed";
    let texts = [["No.", "Qty", "Name", "Material"], ["1", "12", long, "Steel (S235)"], ["2", "1", "Lid", ""]];
    let widths = [15.0, 15.0, 90.0, 60.0];
    let cells = texts.iter().enumerate().flat_map(|(row, texts)| {
        texts.iter().enumerate().map(move |(column, text)| SheetCell {
            at: [107.0 + widths[..column].iter().sum::<f64>(), 46.0 + 5.5 * row as f64],
            size: [widths[column], 5.5],
            text: (*text).to_owned(),
            text_height: 2.5,
        })
    });
    let cells: Vec<SheetCell> = cells.collect();
    let mut sheet = plate_at(1.0);
    sheet.parts_list = Some(RenderedPartsList { cells: cells.clone(), left_out: vec![], problem: None });
    let (page, dxf) = read(&sheet);
    for SheetCell { at: [x, y], size: [width, height], text, .. } in &cells {
        let corners = [[*x, *y], [x + width, *y], [x + width, y + height], [*x, y + height]];
        assert!(stroke(&page, &corners).is_closed);
        if text.is_empty() {
            continue;
        }
        let shown = page
            .texts
            .iter()
            .find(|shown| (shown.at[0] - x - 1.65).abs() < 1e-3 && (shown.at[1] - y - 1.5).abs() < 1e-3);
        let shown = shown.unwrap_or_else(|| panic!("{text:?} is missing among {:?}", page.contents()));
        assert!(shown.width <= width - 3.3 + 1e-3, "{shown:?} stays in its cell");
        assert!(text.starts_with(shown.content.trim_end_matches('…')), "{shown:?}");
        assert!(dxf.texts().contains(&shown.content));
    }
    assert!(page.contents().contains(&"Steel (S235)"));
    let plain = read(&plate_at(1.0)).1;
    let added = dxf.on_layer("TITLE_BLOCK").len() - plain.on_layer("TITLE_BLOCK").len();
    assert_eq!(added, 12 + 11, "twelve cells and the eleven texts in them");
}

#[test]
fn t_drawexp_13_a_picture_has_them_too() {
    let mark = RenderedNote {
        strokes: vec![[[140.0, 300.0], [146.1, 310.5]]],
        circle: Some(PaperCircle { center: [140.0, 303.3], radius: 1.67 }),
        ..note([140.0, 300.0], &["Ra 3.2"])
    };
    let line = [[139.0, 240.0], [136.0, 240.0], [116.0, 225.0]];
    let counts = |sheet: &RenderedSheet| {
        let scene = to_scene(sheet).unwrap();
        let strokes: usize = scene.pieces.iter().map(|piece| piece.strokes.len()).sum();
        (strokes, scene.pieces.iter().map(|piece| piece.triangles.len()).sum::<usize>())
    };
    let plain = counts(&plate_at(1.0));
    let marked = counts(&with_notes(vec![with_leader(mark, &line, LeaderEnd::Arrow)], true));
    assert!(marked.0 > plain.0 + 48, "the circle alone has 48 strokes: {marked:?} instead of {plain:?}");
    assert_eq!(marked.1, plain.1 + 1, "one more arrowhead");
}
