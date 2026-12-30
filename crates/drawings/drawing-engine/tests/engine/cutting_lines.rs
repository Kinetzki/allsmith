//! Where a view shows that a section cuts it.

use crate::support::*;
use allsmith_doc_model::{DisplayUnits, DrawingView, Point2, Point3, ViewDirection, ViewKind, ViewSide};
use allsmith_drawing_engine::render;
use allsmith_sheet_model::{CuttingLine, RenderedSheet};

const LEFT: Point3 = [-1.0, 0.0, 0.0];
const RIGHT: Point3 = [1.0, 0.0, 0.0];
const FRONT: Point3 = [0.0, -1.0, 0.0];

/// The views on the block, which is 40 wide, 20 deep and 10 high. Every section cuts it somewhere.
fn draw(scale: f64, views: Vec<DrawingView>) -> RenderedSheet {
    let model = Model::part(block([40.0, 20.0, 10.0], 3.0));
    let mut kernel = FakeKernel::of(&model);
    kernel.cut_faces = vec![vec![vec![[0.0, 0.0, 0.0], [5.0, 5.0, 0.0], [5.0, 5.0, 5.0]]]];
    let mut drawing = drawing(views, vec![]);
    drawing.sheet.scale = scale;
    render(&drawing, DisplayUnits::Millimeters, &model, &kernel).unwrap()
}

/// The block from above around (100, 100) at 1:1, so its left edge is at 80 and its lower one at 90.
fn top_view_with(sections: Vec<ViewKind>) -> Vec<CuttingLine> {
    let name = "Section A-A".to_owned();
    let sections = sections
        .into_iter()
        .zip(2..)
        .map(|(kind, id)| DrawingView { name: name.clone(), ..view(id, [300.0, 100.0], kind) });
    let views = [view(1, [100.0, 100.0], base(ViewDirection::Top))].into_iter().chain(sections);
    cutting_lines(&draw(1.0, views.collect()).views[0]).to_vec()
}

fn assert_points(actual: &[Point2], expected: &[Point2], what: &str) {
    assert_eq!(actual.len(), expected.len(), "{what}");
    for (actual, expected) in actual.iter().zip(expected) {
        assert_close(*actual, *expected, what);
    }
}

#[test]
fn t_draw_06_a_view_shows_where_a_section_cuts_it_and_which_way_the_section_looks() {
    let lines = top_view_with(vec![section(1, [15.0, 0.0, 0.0], RIGHT)]);
    let [CuttingLine { section: made_from_it, line, ends, .. }] = lines.as_slice() else { panic!("{lines:?}") };
    assert_eq!(*made_from_it, view_id(2));
    // 8 mm past the block, in the order in which the plane's normal turns to the left.
    assert_points(line, &[[95.0, 82.0], [95.0, 118.0]], "line");
    assert_points(&ends[0].stroke, &[[95.0, 82.0], [95.0, 88.0]], "lower end, clear of the outline");
    assert_points(&ends[1].stroke, &[[95.0, 118.0], [95.0, 112.0]], "upper end, clear of the outline");
    for (end, y) in ends.iter().zip([82.0, 118.0]) {
        assert_points(&end.shaft, &[[105.0, y], [100.0, y]], "the arrow comes from where the normal points to");
        assert_close(end.head[0], [95.0, y], "it points to the line");
        let mut corners = [end.head[1], end.head[2]];
        corners.sort_by(|a, b| a[1].total_cmp(&b[1]));
        assert_points(&corners, &[[100.0, y - 5.0 / 6.0], [100.0, y + 5.0 / 6.0]], "its head");
        assert_close(end.label_at, [108.0, y], "the letter behind it");
    }

    let [other] = top_view_with(vec![section(1, [15.0, 0.0, 0.0], LEFT)]).try_into().unwrap();
    assert_eq!(other.ends.map(|end| end.shaft.map(|point| point[0])), [[85.0, 90.0]; 2], "from the other side");
}

#[test]
fn t_draw_06_every_section_has_its_own_line_at_the_sheet_scale() {
    let views = vec![
        view(1, [100.0, 100.0], base(ViewDirection::Top)),
        view(2, [300.0, 100.0], section(1, [0.0, 5.0, 0.0], FRONT)),
        view(3, [300.0, 200.0], section(1, [30.0, 0.0, 0.0], LEFT)),
    ];
    let sheet = draw(0.5, views);
    let [level, upright] = cutting_lines(&sheet.views[0]) else { panic!("{:?}", sheet.views[0]) };
    // At 1:2 the block reaches from (90, 95) to (110, 105).
    assert_points(&level.line, &[[82.0, 97.5], [118.0, 97.5]], "at Y = 5");
    assert_points(&upright.line, &[[105.0, 113.0], [105.0, 87.0]], "at X = 30");
    assert_eq!((level.section, upright.section), (view_id(2), view_id(3)));
}

#[test]
fn t_draw_06_a_slanted_cut_reaches_past_the_whole_view() {
    let [CuttingLine { line, ends, .. }] =
        top_view_with(vec![section(1, [20.0, 10.0, 0.0], [1.0, 1.0, 0.0])]).try_into().unwrap();
    // The corners of the block lie up to (20 + 10) / sqrt(2) from its middle, seen along the cut.
    let reach = 30.0 / 2f64.sqrt() + 8.0;
    let side = reach / 2f64.sqrt();
    assert_points(&line, &[[100.0 + side, 100.0 - side], [100.0 - side, 100.0 + side]], "line");
    let [tail, _] = ends[0].shaft;
    let arrow = 10.0 / 2f64.sqrt();
    assert_close(tail, [line[0][0] + arrow, line[0][1] + arrow], "square to the line");
}

#[test]
fn t_draw_06_only_the_view_that_a_section_was_made_from_shows_it() {
    let sheet = draw(
        1.0,
        vec![
            view(1, [100.0, 100.0], base(ViewDirection::Top)),
            view(2, [100.0, 200.0], projected(1, ViewSide::Above)),
            view(3, [300.0, 100.0], section(1, [15.0, 0.0, 0.0], RIGHT)),
            view(4, [300.0, 200.0], section(3, [0.0, 5.0, 0.0], FRONT)),
        ],
    );
    let shown: Vec<usize> = sheet.views.iter().map(|view| cutting_lines(view).len()).collect();
    assert_eq!(shown, [1, 0, 1, 0], "a section can be cut again, too");
}

#[test]
fn t_draw_06_a_plane_that_the_view_does_not_see_edge_on_has_no_line() {
    let flat = [0.0, 0.0, 1.0];
    let leaning = [1.0, 0.0, 0.01];
    let typed_with_three_decimals = [0.577, 0.816, 0.0004];
    for (normal, is_shown) in [(flat, false), (leaning, false), (typed_with_three_decimals, true)] {
        let lines = top_view_with(vec![section(1, [20.0, 10.0, 5.0], normal)]);
        assert_eq!(lines.len(), usize::from(is_shown), "{normal:?}");
    }
}

#[test]
fn t_draw_06_a_section_that_cannot_be_drawn_has_no_line() {
    let views = vec![
        view(1, [100.0, 100.0], base(ViewDirection::Top)),
        view(2, [300.0, 100.0], section(1, [500.0, 0.0, 0.0], RIGHT)),
    ];
    let (sheet, _) = render_with(&drawing(views, vec![]), &Model::part(block([40.0, 20.0, 10.0], 3.0)));
    failure(&sheet.views[1]);
    assert_eq!(cutting_lines(&sheet.views[0]), []);
}

#[test]
fn t_draw_06_the_label_is_the_letter_in_the_name_of_the_section() {
    for (name, label) in [
        ("Section A-A", "A"),
        ("  Section B \u{2013} C-C ", "C"),
        ("AB\u{2013}AB", "AB"),
        ("Section A-B", "Section A-B"),
        ("Section -", "Section -"),
        ("Bore", "Bore"),
        (" ", ""),
    ] {
        let cut = DrawingView { name: name.to_owned(), ..view(2, [300.0, 100.0], section(1, [15.0, 0.0, 0.0], RIGHT)) };
        let sheet = draw(1.0, vec![view(1, [100.0, 100.0], base(ViewDirection::Top)), cut]);
        let [line] = cutting_lines(&sheet.views[0]) else { panic!("{name:?}") };
        assert_eq!(line.label, label, "{name:?}");
        let half_width = 0.8 * 5.0 * label.chars().count() as f64 / 2.0;
        for end in &line.ends {
            assert!(end.label_at[0] - half_width > end.shaft[0][0], "{name:?} runs into its arrow");
        }
    }
}
