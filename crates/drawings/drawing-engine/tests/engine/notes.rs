//! Texts and surface marks. The block is 60 wide, 10 deep and 20 high. From the front it reaches from (70, 90) to
//! (130, 110), and its middle is at (100, 100).

use allsmith_doc_model::{
    DimensionTarget, DisplayUnits, Drawing, InstanceId, Note, NoteId, NoteKind, Point2, Removal, ViewDirection,
};
use allsmith_drawing_engine::render;
use allsmith_kernel_proto::CurveKind;
use allsmith_lettering::Font;
use allsmith_sheet_model::{Leader, LeaderEnd, RenderedNote, RenderedSheet, ViewOutcome};

use crate::support::*;

const FRONT: ViewDirection = ViewDirection::Front;
const TOP: ViewDirection = ViewDirection::Top;

fn text(text: &str) -> NoteKind {
    NoteKind::Text { text: text.to_owned() }
}

fn mark(removal: Removal) -> NoteKind {
    NoteKind::Surface { removal, ra: 3.2 }
}

fn note(kind: NoteKind, at: Point2, on: Option<DimensionTarget>) -> Note {
    Note { id: NoteId::new(), view: Some(view_id(1)), on, at, kind }
}

fn edge(a: &str, b: &str) -> Option<DimensionTarget> {
    Some(target(edge_ref(&allsmith_shape_refs::names::edge_name(a, b), &[a, b])))
}

fn face(name: &str) -> Option<DimensionTarget> {
    Some(target(face_ref(name, &[])))
}

fn with_notes(direction: ViewDirection, centre: Point2, notes: Vec<Note>) -> Drawing {
    Drawing { notes, ..drawing(vec![view(1, centre, base(direction))], vec![]) }
}

fn plate() -> Model {
    Model::part(block([60.0, 10.0, 20.0], 3.0))
}

fn notes_of(sheet: &RenderedSheet) -> &[RenderedNote] {
    match &sheet.views[0].outcome {
        ViewOutcome::Drawn { notes, .. } => notes,
        ViewOutcome::Failed { reason } => panic!("{reason}"),
    }
}

/// In a view of the model from `direction`, with its middle at (100, 100).
fn shown_on(model: &Model, direction: ViewDirection, note: Note) -> RenderedNote {
    let (sheet, _) = render_with(&with_notes(direction, [100.0, 100.0], vec![note]), model);
    let [shown] = notes_of(&sheet) else { panic!("{sheet:?}") };
    shown.clone()
}

fn shown(note: Note) -> RenderedNote {
    shown_on(&plate(), FRONT, note)
}

fn assert_line(actual: &[Point2], expected: &[Point2]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?} should be {expected:?}");
    for (actual, expected) in actual.iter().zip(expected) {
        assert_close(*actual, *expected, "a point of the line");
    }
}

fn leader(note: &RenderedNote) -> &Leader {
    note.leader.as_ref().unwrap_or_else(|| panic!("{note:?} has no leader"))
}

fn tip(note: &RenderedNote) -> Point2 {
    *leader(note).line.last().unwrap()
}

fn apart(a: Point2, b: Point2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[test]
fn t_draw_24_a_text_points_at_its_edge_and_moves_with_its_view() {
    let note = note(text("Break this edge"), [40.0, 30.0], edge("front", "top"));
    let kept = note.id;
    for [x, y] in [[0.0, 0.0], [50.0, -20.0]] {
        let (sheet, _) = render_with(&with_notes(FRONT, [100.0 + x, 100.0 + y], vec![note.clone()]), &plate());
        let [shown] = notes_of(&sheet) else { panic!("{sheet:?}") };
        assert_eq!((shown.id, &*shown.text, &shown.problem), (kept, "Break this edge", &None));
        let [row] = shown.rows.as_slice() else { panic!("{shown:?}") };
        assert_close(shown.at, [140.0 + x, 130.0 + y], "its upper left corner");
        assert_close(row.at, [140.0 + x, 126.5 + y], "the text hangs below it");
        // The edge ends at x = 130. The leader first runs level and stays away from the corner.
        let expected = [[139.0, 128.25], [136.0, 128.25], [128.0, 110.0]].map(|at| [at[0] + x, at[1] + y]);
        assert_line(&leader(shown).line, &expected);
        assert_eq!(leader(shown).end, LeaderEnd::Arrow);
        assert!(shown.strokes.is_empty() && shown.circle.is_none());
    }
}

#[test]
fn t_draw_24_the_leader_begins_on_the_side_of_its_target() {
    let words = "Break this edge";
    let shown = shown(note(text(words), [-90.0, 30.0], edge("front", "top")));
    let width = Font::embedded().unwrap().width(words, 3.5);
    let start = 10.0 + width + 1.0;
    let line = &leader(&shown).line;
    assert_close(line[0], [start, 128.25], "right of the text");
    assert_close(line[1], [start + 3.0, 128.25], "it runs level first");
    assert_close(line[2], [72.0, 110.0], "the near end of the edge");
}

#[test]
fn t_draw_24_ten_lines_stand_below_each_other() {
    let lines: Vec<String> = (1..=10).map(|line| format!("Line {line}")).collect();
    let shown = shown(note(text(&lines.join("\n")), [40.0, 60.0], edge("front", "top")));
    assert_eq!(shown.rows.iter().map(|row| row.text.clone()).collect::<Vec<_>>(), lines);
    for (index, row) in shown.rows.iter().enumerate() {
        assert_close(row.at, [140.0, 156.5 - 5.6 * index as f64], &row.text);
    }
    assert_eq!(shown.text, lines.join(" "));
    // The last one is the nearest.
    assert_close(leader(&shown).line[0], [139.0, 156.5 - 5.6 * 9.0 + 1.75], "the start of the leader");

    let with_gap = shown_on(&plate(), FRONT, note(text("Above\n\n\tBelow \n"), [0.0, 40.0], None));
    let rows: Vec<_> = with_gap.rows.iter().map(|row| (&*row.text, row.at[1])).collect();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!((rows[0].0, rows[1].0), ("Above", "Below"));
    let space = Font::embedded().unwrap().width(" ", 3.5);
    let indent = with_gap.rows[1].at[0] - with_gap.rows[0].at[0];
    assert!((indent - space).abs() < 1e-9, "a line keeps its indentation: {indent}");
    assert!((rows[0].1 - rows[1].1 - 11.2).abs() < 1e-9, "an empty line keeps its room: {rows:?}");
    assert_eq!(with_gap.text, "Above Below");
}

#[test]
fn t_draw_24_without_an_arrow_it_stands_in_its_view_or_on_the_sheet() {
    let in_view = note(text("Two needed"), [-20.0, 40.0], None);
    let on_sheet = Note { view: None, ..note(text("Remove all burrs"), [25.0, 280.0], None) };
    let marked = Note { view: None, ..note(mark(Removal::Required), [30.0, 200.0], None) };
    let drawing = with_notes(FRONT, [100.0, 100.0], vec![on_sheet.clone(), in_view.clone(), marked.clone()]);
    let (sheet, _) = render_with(&drawing, &plate());
    let [own] = notes_of(&sheet) else { panic!("{sheet:?}") };
    assert_eq!((own.id, own.at, &own.leader, &own.problem), (in_view.id, [80.0, 140.0], &None, &None));
    let [text, mark] = sheet.notes.as_slice() else { panic!("{:?}", sheet.notes) };
    assert_eq!((text.id, text.at, &text.leader, &text.problem), (on_sheet.id, [25.0, 280.0], &None, &None));
    assert_eq!((mark.id, mark.at, &mark.leader, mark.strokes.len()), (marked.id, [30.0, 200.0], &None, 4));

    let failed = Model { error: Some("the part was deleted".to_owned()), ..Model::default() };
    let (sheet, _) = render_with(&drawing, &failed);
    assert_eq!(failure(&sheet.views[0]), "the part was deleted");
    assert_eq!(sheet.notes.len(), 2, "what stands on the sheet stays");
}

/// ISO 1302 gives the form: two legs at 60°, a level line above the text, and what closes the legs or forbids to.
#[test]
fn t_draw_24_a_mark_has_three_forms() {
    let width = Font::embedded().unwrap().width("Ra 3.2", 3.5);
    let leg = |height: f64| height / 3f64.sqrt();
    for (removal, is_closed, has_circle) in
        [(Removal::Either, false, false), (Removal::Required, true, false), (Removal::NotAllowed, false, true)]
    {
        let shown = shown(note(mark(removal), [40.0, 30.0], edge("front", "top")));
        let at = [140.0, 130.0];
        assert_eq!((shown.at, &*shown.text), (at, "Ra 3.2"));
        let [row] = shown.rows.as_slice() else { panic!("{shown:?}") };
        assert_close(row.at, [146.3, 136.0], "its text");
        let short = [140.0 - leg(5.0), 135.0];
        let long = [140.0 + leg(10.5), 140.5];
        let mut expected = vec![[at, short], [at, long], [long, [146.3 + width + 1.0, 140.5]]];
        if is_closed {
            expected.push([short, [140.0 + leg(5.0), 135.0]]);
        }
        assert_eq!(shown.strokes.len(), expected.len(), "{removal:?}");
        for (stroke, expected) in shown.strokes.iter().zip(&expected) {
            assert_line(stroke, expected);
        }
        assert_eq!(shown.circle.is_some(), has_circle, "{removal:?}");
        if let Some(circle) = shown.circle {
            let (up, side) = (circle.center[1] - at[1], circle.center[0] - at[0]);
            // From the middle of the circle to a leg that rises at 60°.
            let to_leg = up * 0.5;
            assert!((to_leg - circle.radius).abs() < 1e-9 && side.abs() < 1e-9, "it touches both legs: {circle:?}");
            assert!((up + circle.radius - 5.0).abs() < 1e-9, "it is as high as the short leg: {circle:?}");
        }
        assert_line(&leader(&shown).line, &[[143.0, 130.0], [135.0, 130.0], [128.0, 110.0]]);
    }
}

#[test]
fn t_draw_24_a_mark_right_at_its_line_stands_on_it() {
    for (at, expected) in
        [([20.0, 11.5], [120.0, 110.0]), ([20.0, 8.5], [120.0, 110.0]), ([31.0, 10.5], [130.0, 110.0])]
    {
        let shown = shown(note(mark(Removal::Required), at, edge("front", "top")));
        assert_close(shown.at, expected, "its tip is on the line");
        assert_eq!((&shown.leader, &shown.problem), (&None, &None), "{at:?}");
        assert_close(shown.strokes[0][0], expected, "so are its legs");
    }
    let near = shown(note(mark(Removal::Required), [20.0, 13.0], edge("front", "top")));
    assert_eq!(near.at, [120.0, 113.0]);
    assert!(near.leader.is_some(), "3 mm away it has a leader");
    let upright = |x: f64| shown(note(mark(Removal::Required), [x, 0.0], edge("front", "right")));
    for x in [28.5, 30.0, 31.0] {
        let across = upright(x);
        assert_close(across.at, [130.0, 100.0], "so it does on an upright line");
        assert_eq!(across.leader, None, "{x}");
    }
    assert_eq!(leader(&upright(45.0)).end, LeaderEnd::Arrow);
    let words = shown(note(text("Sharp"), [20.0, 11.0], edge("front", "top")));
    assert_eq!(words.at, [120.0, 111.0], "a text stays where it was put");
}

/// From above, the hole of 6 mm is around (100, 85).
#[test]
fn t_draw_24_a_mark_stands_on_a_round_line_too() {
    let model = Model::part(block([60.0, 40.0, 20.0], 3.0));
    for angle in [30.0_f64, 100.0, 135.0, 225.0, 315.0] {
        let (sin, cos) = angle.to_radians().sin_cos();
        let at = [3.5 * cos, -15.0 + 3.5 * sin];
        let shown = shown_on(&model, TOP, note(mark(Removal::Required), at, edge("hole", "top")));
        let from_middle = apart(shown.at, [100.0, 85.0]);
        assert!((from_middle - 3.0).abs() < 0.02, "at {angle}° its tip is {from_middle} away from the middle");
        assert_eq!(shown.leader, None, "at {angle}°");
    }
}

/// From above, the hole is around (100, 85), and the plate reaches from (70, 80) to (130, 120).
#[test]
fn t_draw_24_a_dot_ends_inside_of_a_face_and_not_in_its_hole() {
    for radius in [3.0, 4.5] {
        let model = Model::part(block([60.0, 40.0, 20.0], radius));
        for at in [[0.0, -40.0], [-20.0, 45.0], [60.0, 0.0], [-90.0, -30.0], [3.0, -13.5]] {
            let shown = shown_on(&model, TOP, note(text("Polished"), at, face("top")));
            assert_eq!(leader(&shown).end, LeaderEnd::Dot, "{at:?}");
            let [x, y] = tip(&shown);
            let from_border = (x - 70.0).min(130.0 - x).min(y - 80.0).min(120.0 - y);
            assert!(from_border >= 3.0, "{at:?} ends at ({x}, {y})");
            assert!(apart([x, y], [100.0, 85.0]) >= radius + 3.0 - 0.02, "{at:?} ends at ({x}, {y})");
            let start = leader(&shown).line[1];
            let nearest = [start[0].clamp(73.0, 127.0), start[1].clamp(83.0, 117.0)];
            let detour = apart(start, [x, y]) - apart(start, nearest);
            assert!(detour < 5.0, "{at:?} ends at ({x}, {y}), {detour} further away than it has to");
        }
    }
    // From above, this one reaches from y = 95 to 105.
    let shown = shown_on(&plate(), TOP, note(text("Polished"), [0.0, -30.0], face("top")));
    assert_eq!(leader(&shown).end, LeaderEnd::Dot, "a narrow face has less room around the dot");
    assert!((97.4..98.0).contains(&tip(&shown)[1]), "{:?}", tip(&shown));
}

#[test]
fn t_draw_24_a_face_that_the_view_sees_edge_on_is_a_line() {
    let shown = shown(note(text("Polished"), [40.0, 30.0], face("top")));
    assert_eq!(leader(&shown).end, LeaderEnd::Arrow);
    assert_close(tip(&shown), [128.0, 110.0], "the line that the face is");
    let stands = shown_on(&plate(), FRONT, note(mark(Removal::Either), [-10.0, 11.0], face("top")));
    assert_eq!((stands.at, &stands.leader), ([90.0, 110.0], &None));
}

#[test]
fn t_draw_24_a_hole_is_pointed_at_in_its_middle_or_at_its_rim() {
    // The hole runs through the plate at X = 30.
    let side = shown(note(text("Reamed"), [40.0, 30.0], face("hole")));
    assert_eq!(leader(&side).end, LeaderEnd::Dot);
    assert_close(tip(&side), [100.0, 100.0], "the middle of its axis");

    let above = shown_on(&plate(), TOP, note(text("Reamed"), [40.0, 30.0], face("hole")));
    assert_eq!(leader(&above).end, LeaderEnd::Arrow);
    assert!((apart(tip(&above), [100.0, 100.0]) - 3.0).abs() < 0.01, "at its rim: {:?}", tip(&above));
    let rim = shown_on(&plate(), TOP, note(text("Reamed"), [40.0, 30.0], edge("hole", "top")));
    assert_close(tip(&rim), tip(&above), "the same as its edge");
}

/// The rim of the hole begins at (103, 100).
#[test]
fn t_draw_24_a_rim_has_no_corner_to_keep_away_from() {
    for up in [-1.0, 0.0, 1.0] {
        let shown = shown_on(&plate(), TOP, note(text("Reamed"), [40.0, up + 1.75], edge("hole", "top")));
        let start = leader(&shown).line[1];
        let length = apart(start, tip(&shown));
        assert!((length - (apart(start, [100.0, 100.0]) - 3.0)).abs() < 0.01, "the shortest way: {shown:?}");
    }
}

#[test]
fn t_draw_24_a_free_curve_is_pointed_at_where_it_ends() {
    let mut topology = block([60.0, 10.0, 20.0], 3.0);
    let name = allsmith_shape_refs::names::edge_name("front", "top");
    let curve = topology.bodies[0].edges.iter_mut().find(|edge| edge.reference.name == name).unwrap();
    curve.curve = CurveKind::Other;
    let shown =
        shown_on(&Model::part(topology), FRONT, note(text("Break this edge"), [-30.0, 30.0], edge("front", "top")));
    assert_eq!(leader(&shown).end, LeaderEnd::Arrow);
    assert_close(tip(&shown), [70.0, 110.0], "nobody knows how it runs between its ends");
}

#[test]
fn t_draw_24_a_face_without_known_edges_gets_a_dot_at_its_origin() {
    let mut topology = block([60.0, 10.0, 20.0], 3.0);
    topology.bodies[0].edges.retain(|edge| !edge.reference.name.contains("top"));
    let model = Model::part(topology);
    for (direction, origin) in [(FRONT, [100.0, 110.0]), (TOP, [100.0, 100.0])] {
        let shown = shown_on(&model, direction, note(text("Polished"), [40.0, 30.0], face("top")));
        assert_eq!((&shown.problem, leader(&shown).end), (&None, LeaderEnd::Dot), "{direction:?}");
        assert_close(tip(&shown), origin, "all that is known of it");
    }
}

/// From the front, the middle of the hole is at (100, 100). The shortest way there would begin on the other side.
#[test]
fn t_draw_24_a_leader_does_not_run_through_its_own_note() {
    let font = Font::embedded().unwrap();
    let width = |words: &str| font.width(words, 3.5);
    let long = "A first line that is longer than the second";
    let words = shown(note(text(&format!("{long}\nshort")), [-20.0, -20.0], face("hole")));
    let rows = vec![[80.0, 76.5, 80.0 + width(long), 80.0], [80.0, 70.9, 80.0 + width("short"), 74.4]];
    let sign = shown(note(mark(Removal::Either), [-0.5, -30.0], face("hole")));
    let around = [96.7, 70.5, 105.8 + width("Ra 3.2"), 80.5];
    for (shown, areas) in [(words, rows), (sign, vec![around])] {
        let line = &leader(&shown).line;
        for step in 0..=100 {
            let share = f64::from(step) / 100.0;
            let at = [0, 1].map(|axis| line[1][axis] + (line[2][axis] - line[1][axis]) * share);
            for [left, bottom, right, top] in &areas {
                let is_inside = at[0] > *left && at[0] < *right && at[1] > *bottom && at[1] < *top;
                assert!(!is_inside, "{line:?} runs through {:?}", shown.text);
            }
        }
    }
}

#[test]
fn t_draw_24_a_note_on_top_of_its_target_has_no_leader() {
    for (kind, at) in [(text("Reamed"), [-5.0, 1.75]), (mark(Removal::Either), [-2.0, -5.0])] {
        let shown = shown(note(kind, at, face("hole")));
        assert_eq!((&shown.leader, &shown.problem), (&None, &None), "{:?}", shown.text);
    }
}

#[test]
fn t_draw_24_a_note_whose_edge_is_gone_is_marked() {
    let gone = "the referenced shape no longer exists";
    for kind in [text("Break this edge"), mark(Removal::NotAllowed)] {
        for on in [edge("front", "roof"), face("roof")] {
            let shown = shown(note(kind.clone(), [40.0, 30.0], on));
            assert_eq!(shown.problem.as_deref(), Some(gone));
            assert_eq!(shown.at, [140.0, 130.0], "it stays where it was");
            assert!(!shown.rows.is_empty());
            let Leader { line, end: LeaderEnd::Lost { mark_at } } = leader(&shown) else { panic!("{shown:?}") };
            assert!((apart(line[1], line[2]) - 10.0).abs() < 1e-9, "{line:?}");
            assert!(apart(*mark_at, [100.0, 100.0]) < apart(line[1], [100.0, 100.0]), "towards the view: {line:?}");
        }
    }
    let on = Some(DimensionTarget { instance: Some(InstanceId::new()), ..edge("front", "top").unwrap() });
    let shown = shown(note(text("Break this edge"), [40.0, 30.0], on));
    assert_eq!(shown.problem.as_deref(), Some("the view no longer shows the part that it points to"));
}

#[test]
fn t_draw_24_a_mark_is_in_micrometres_whatever_the_project_uses() {
    let marks = [(3.2, "Ra 3.2"), (0.025, "Ra 0.025"), (12.5, "Ra 12.5"), (100.0, "Ra 100")];
    for (units, unit) in [(DisplayUnits::Millimeters, ""), (DisplayUnits::Inches, " µm")] {
        let kinds = marks.iter().map(|(ra, _)| NoteKind::Surface { removal: Removal::Either, ra: *ra });
        let notes = kinds.map(|kind| note(kind, [40.0, 30.0], None)).collect();
        let model = plate();
        let sheet = render(&with_notes(FRONT, [100.0, 100.0], notes), units, &model, &FakeKernel::of(&model)).unwrap();
        let shown: Vec<&str> = notes_of(&sheet).iter().map(|note| &*note.text).collect();
        assert_eq!(shown, marks.map(|(_, text)| format!("{text}{unit}")));
    }
}
