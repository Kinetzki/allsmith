//! Numbers in circles around a view of an assembly.

use std::collections::BTreeMap;

use allsmith_doc_model::{
    DimensionKind, DimensionTarget, DisplayUnits, Drawing, DrawingView, InstanceId, Note, NoteId, NoteKind, Point2,
    Sheet, Transform, ViewDirection,
};
use allsmith_drawing_engine::{ListedPart, render};
use allsmith_kernel_proto::{KernelError, KernelResponse};
use allsmith_lettering::Font;
use allsmith_sheet_model::{
    DimensionOutcome, PART_NUMBER_RADIUS, PartNumber, PartNumbers, Rectangle, RenderedSheet, RenderedView, SheetFrame,
    ViewOutcome,
};

use crate::support::*;

const TOP: ViewDirection = ViewDirection::Top;
/// Of one block.
const SIZE: [f64; 3] = [40.0, 10.0, 10.0];
/// From one block to the next in a field of them.
const PITCH: Point2 = [45.0, 15.0];

/// Blocks in rows of `columns`, each a part of its own.
fn field(columns: usize, count: usize) -> Model {
    let parts = (0..count).map(|index| {
        let [x, y] = [index % columns, index / columns].map(|step| step as f64);
        let transform = Transform { translation: [x * PITCH[0], y * PITCH[1], 0.0], ..Transform::IDENTITY };
        TestPart { instance: Some(InstanceId::new()), topology: block(SIZE, 2.0), transform }
    });
    let parts: Vec<TestPart> = parts.collect();
    let listed = parts.iter().zip(1..).map(|(part, number)| listed(&format!("Part {number}"), &[part]));
    Model { listed: listed.collect(), parts, ..Model::default() }
}

fn listed(name: &str, of: &[&TestPart]) -> ListedPart {
    let instances = of.iter().filter_map(|part| part.instance).collect();
    ListedPart { name: name.to_owned(), material: String::new(), instances }
}

fn instance(model: &Model, index: usize) -> InstanceId {
    model.parts[index].instance.unwrap()
}

/// A view from above in the middle of a large sheet, with the numbers that stand somewhere already.
fn numbered(scale: f64, places: BTreeMap<InstanceId, Point2>) -> Drawing {
    let shown = DrawingView { part_numbers: Some(places), ..view(1, [420.0, 297.0], exploded(TOP, 0.0)) };
    let sheet = Sheet { width: 841.0, height: 594.0, scale, ..Sheet::default() };
    Drawing { sheet, ..drawing(vec![shown], vec![]) }
}

fn numbers_of(sheet: &RenderedSheet, view: usize) -> &PartNumbers {
    let ViewOutcome::Drawn { part_numbers, .. } = &sheet.views[view].outcome else { panic!("{sheet:?}") };
    part_numbers.as_ref().expect("the view has them")
}

fn numbers(model: &Model, scale: f64) -> PartNumbers {
    let (sheet, _) = render_with(&numbered(scale, BTreeMap::new()), model);
    numbers_of(&sheet, 0).clone()
}

fn apart(a: Point2, b: Point2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Left, bottom, right and top of all lines of a view.
fn bounds(sheet: &RenderedSheet, view: usize) -> [f64; 4] {
    let points = || visible(&sheet.views[view]).iter().flatten();
    let end = |axis: usize, pick: fn(f64, f64) -> f64| points().map(|at| at[axis]).reduce(pick).unwrap();
    [end(0, f64::min), end(1, f64::min), end(0, f64::max), end(1, f64::max)]
}

fn distance_to([left, bottom, right, top]: [f64; 4], [x, y]: Point2) -> f64 {
    (left - x).max(x - right).max(0.0).hypot((bottom - y).max(y - top).max(0.0))
}

/// Whether two lines have a point in common that is not an end of either.
fn cross([a, b]: [Point2; 2], [c, d]: [Point2; 2]) -> bool {
    let side = |[from, to]: [Point2; 2], at: Point2| {
        (to[0] - from[0]) * (at[1] - from[1]) - (to[1] - from[1]) * (at[0] - from[0])
    };
    side([a, b], c) * side([a, b], d) < -1e-9 && side([c, d], a) * side([c, d], b) < -1e-9
}

fn distance_to_line(at: Point2, [from, to]: [Point2; 2]) -> f64 {
    let way = [to[0] - from[0], to[1] - from[1]];
    let share = ((at[0] - from[0]) * way[0] + (at[1] - from[1]) * way[1]) / (way[0] * way[0] + way[1] * way[1]);
    let share = share.clamp(0.0, 1.0);
    apart(at, [from[0] + way[0] * share, from[1] + way[1] * share])
}

/// What holds for the numbers of a view, wherever they are.
fn assert_tidy(sheet: &RenderedSheet, view: usize, numbers: &[PartNumber]) {
    let outline = bounds(sheet, view);
    for (index, number) in numbers.iter().enumerate() {
        let reach = distance_to(outline, number.at);
        assert!(reach >= PART_NUMBER_RADIUS + 1.0, "{number:?} is {reach} away from {outline:?}");
        let [start, end] = number.leader.expect("it is away from its part");
        assert!((apart(start, number.at) - PART_NUMBER_RADIUS).abs() < 1e-9, "it starts at the circle: {number:?}");
        assert_eq!(distance_to(outline, end), 0.0, "it ends in the view: {number:?}");
        for other in &numbers[index + 1..] {
            assert!(apart(number.at, other.at) >= 11.0 - 1e-6, "{number:?} and {other:?}");
            assert!(!cross([start, end], other.leader.unwrap()), "{number:?} crosses {other:?}");
        }
        for other in numbers.iter().filter(|other| other.at != number.at) {
            let reach = distance_to_line(other.at, [start, end]);
            assert!(reach >= PART_NUMBER_RADIUS, "the leader of {number:?} runs through {other:?}");
        }
    }
}

#[test]
fn t_draw_25_circles_stand_around_the_view_and_no_leaders_cross() {
    for (columns, count, scale) in [(1, 1, 1.0), (4, 12, 1.0), (8, 40, 1.0), (40, 40, 0.25), (1, 40, 0.5)] {
        let model = field(columns, count);
        let (sheet, _) = render_with(&numbered(scale, BTreeMap::new()), &model);
        let PartNumbers { numbers, left_out, problem } = numbers_of(&sheet, 0);
        assert_eq!((left_out, problem), (&vec![], &None), "{count} parts");
        assert_eq!(numbers.len(), count);
        assert_tidy(&sheet, 0, numbers);
        for (index, number) in numbers.iter().enumerate() {
            assert_eq!(number.number as usize, index + 1);
            assert_eq!((&*number.name, number.instance), (&*model.listed[index].name, instance(&model, index)));
            let own = [index % columns, index / columns].map(|step| step as f64);
            let [left, bottom, ..] = bounds(&sheet, 0);
            let corner = [left + own[0] * PITCH[0] * scale, bottom + own[1] * PITCH[1] * scale];
            let place = [corner[0], corner[1], corner[0] + SIZE[0] * scale, corner[1] + SIZE[1] * scale];
            assert!(distance_to(place, number.leader.unwrap()[1]) < 1e-9, "{number:?} should end in {place:?}");
        }
    }
}

#[test]
fn t_draw_25_equal_parts_have_one_number() {
    let mut model = field(5, 10);
    let of = |indices: &[usize]| indices.iter().map(|index| &model.parts[*index]).collect::<Vec<_>>();
    let rows = [("Plate", of(&[4])), ("Screw", of(&[0, 1, 2, 3, 5, 6, 7])), ("Pin", of(&[8, 9]))];
    model.listed = rows.iter().map(|(name, parts)| listed(name, parts)).collect();
    let (sheet, _) = render_with(&numbered(1.0, BTreeMap::new()), &model);
    let PartNumbers { numbers, left_out, .. } = numbers_of(&sheet, 0);
    let shown: Vec<_> = numbers.iter().map(|number| (number.number, &*number.name)).collect();
    assert_eq!(shown, [(1, "Plate"), (2, "Screw"), (3, "Pin")]);
    assert!(left_out.is_empty());
    let [left, bottom, ..] = bounds(&sheet, 0);
    let middle_of = |instance: InstanceId| {
        let index = model.parts.iter().position(|part| part.instance == Some(instance)).unwrap();
        let [x, y] = [index % 5, index / 5].map(|step| step as f64);
        [left + x * PITCH[0] + SIZE[0] / 2.0, bottom + y * PITCH[1] + SIZE[1] / 2.0]
    };
    for (number, row) in numbers.iter().zip(&model.listed) {
        assert!(row.instances.contains(&number.instance), "{number:?}");
        let [_, end] = number.leader.unwrap();
        let [x, y] = middle_of(number.instance);
        let own = [x - SIZE[0] / 2.0, y - SIZE[1] / 2.0, x + SIZE[0] / 2.0, y + SIZE[1] / 2.0];
        assert_eq!(distance_to(own, end), 0.0, "it ends on the one that it names: {number:?}");
        let nearest =
            row.instances.iter().map(|other| apart(number.at, middle_of(*other))).fold(f64::INFINITY, f64::min);
        assert!(apart(number.at, end) <= nearest + 1e-9, "another one is nearer: {number:?}");
    }
}

#[test]
fn t_draw_25_a_cut_view_numbers_what_the_cut_shows() {
    let model = field(4, 12);
    let mut drawing = numbered(1.0, BTreeMap::new());
    let mut cut = view(2, [420.0, 450.0], section(1, [0.0, 20.0, 0.0], [0.0, 1.0, 0.0]));
    cut.part_numbers = Some(BTreeMap::new());
    drawing.views.push(cut);
    let mut kernel = FakeKernel::of(&model);
    kernel.cut_faces = vec![vec![vec![[0.0, 20.0, 0.0], [40.0, 20.0, 0.0], [40.0, 20.0, 10.0], [0.0, 20.0, 10.0]]]];
    let sheet = render(&drawing, DisplayUnits::Millimeters, &model, &kernel).unwrap();
    assert_eq!([0, 1].map(|view| numbers_of(&sheet, view).numbers.len()), [12, 12]);
    let looked_at = kernel.looked_at.lock().unwrap().clone();
    let drawn = kernel.views();
    assert_eq!(looked_at.len(), 2);
    for (looked_at, drawn) in looked_at.iter().zip(&drawn) {
        assert_eq!(
            (looked_at.toward_viewer, looked_at.up, looked_at.section),
            (drawn.toward_viewer, drawn.up, drawn.section)
        );
    }
    assert!(looked_at[0].section.is_none() && looked_at[1].section.is_some());
}

/// The nearest place is above the part, but a text lies between them. One step further out another text leaves no place
/// there, and so the way from below is the shortest.
#[test]
fn t_draw_25_circles_move_out_until_no_leader_runs_through_a_text() {
    let model = field(1, 1);
    let mut drawing = numbered(1.0, BTreeMap::new());
    let note = |at: Point2, words: &str| {
        let kind = NoteKind::Text { text: words.to_owned() };
        Note { id: NoteId::new(), view: None, on: None, at, kind }
    };
    let between = note([412.0, 308.0], "Above");
    let further_out = note([375.0, 326.0], "Remove all burrs and break each sharp edge");
    let beside_the_place_below = note([424.0, 284.5], "Below");
    drawing.notes = vec![between, further_out, beside_the_place_below];
    let (sheet, _) = render_with(&drawing, &model);
    let [number] = numbers_of(&sheet, 0).numbers.as_slice() else { panic!("{sheet:?}") };
    assert_close(number.at, [420.0, 272.5], "from there the leader keeps clear");
}

/// Each way to the part leads through one of the rows.
#[test]
fn t_draw_25_a_leader_that_cannot_keep_clear_is_as_short_as_ever() {
    let model = field(1, 1);
    let mut drawing = numbered(1.0, BTreeMap::new());
    let kind = NoteKind::Text { text: ["The upper half and more"; 3].join("\n") };
    drawing.notes = vec![Note { id: NoteId::new(), view: None, on: None, at: [395.0, 304.4], kind }];
    let (sheet, _) = render_with(&drawing, &model);
    let [number] = numbers_of(&sheet, 0).numbers.as_slice() else { panic!("{sheet:?}") };
    let reach = distance_to(bounds(&sheet, 0), number.at);
    assert!(reach < 20.0, "{number:?} is {reach} away from the view");
}

/// A text stands just above the part. Only 60 mm further up another one pushes the circle so far aside that its leader
/// would miss the first. Texts take the places beside the part, and below it the sheet ends.
#[test]
fn t_draw_25_circles_do_not_move_far_out_for_one_clear_leader() {
    let mut drawing = numbered(1.0, BTreeMap::new());
    drawing.views[0].position = [420.0, 20.0];
    let note = |at: Point2, words: &str| {
        let kind = NoteKind::Text { text: words.to_owned() };
        Note { id: NoteId::new(), view: None, on: None, at, kind }
    };
    let long = "Remove all burrs and break each sharp edge";
    let places = [([412.0, 29.0], "Above"), ([375.0, 92.75], long), ([300.0, 22.0], long), ([445.0, 22.0], long)];
    drawing.notes = places.map(|(at, words)| note(at, words)).to_vec();
    let (sheet, _) = render_with(&drawing, &field(1, 1));
    let [number] = numbers_of(&sheet, 0).numbers.as_slice() else { panic!("{sheet:?}") };
    assert_close(number.at, [420.0, 39.5], "it stays close to its part");
}

/// The sheet is just high enough for the view and one row of circles above and below it.
#[test]
fn t_draw_25_circles_stay_near_a_view_that_almost_fills_the_height_of_the_sheet() {
    let model = field(1, 40);
    let mut drawing = numbered(0.25, BTreeMap::new());
    drawing.sheet = Sheet { width: 841.0, height: 210.0, ..drawing.sheet };
    drawing.views[0].position = [300.0, 105.0];
    let (sheet, _) = render_with(&drawing, &model);
    let numbers = &numbers_of(&sheet, 0).numbers;
    assert_eq!(numbers.len(), 40);
    assert_tidy(&sheet, 0, numbers);
    for number in numbers {
        let reach = distance_to(bounds(&sheet, 0), number.at);
        assert!(reach < 40.0, "{number:?} is {reach} away from the view");
    }
}

/// Its plate and each component are drawn by themselves.
#[test]
fn t_draw_25_a_board_and_what_is_on_it_are_one_thing() {
    let mut model = field(3, 3);
    model.parts[1].instance = model.parts[0].instance;
    model.listed = vec![listed("Board", &[&model.parts[0]]), listed("Case", &[&model.parts[2]])];
    model.hidden = vec![0];
    let (sheet, _) = render_with(&numbered(1.0, BTreeMap::new()), &model);
    let PartNumbers { numbers, left_out, .. } = numbers_of(&sheet, 0);
    assert_eq!((numbers.len(), left_out.len()), (2, 0));
    let [left, bottom, ..] = bounds(&sheet, 0);
    let component = [left + PITCH[0], bottom, left + PITCH[0] + SIZE[0], bottom + SIZE[1]];
    let [_, end] = numbers[0].leader.unwrap();
    assert_eq!(distance_to(component, end), 0.0, "the plate is hidden, so it points at the component");
}

#[test]
fn t_draw_25_what_cannot_be_seen_is_named() {
    let mut model = field(3, 3);
    model.hidden = vec![1];
    let shown = numbers(&model, 1.0);
    assert_eq!(shown.numbers.iter().map(|number| number.number).collect::<Vec<_>>(), [1, 3], "the others keep theirs");
    assert_eq!((shown.left_out, shown.problem), (vec!["Part 2".to_owned()], None));

    model.listed = vec![listed("Block", &model.parts.iter().collect::<Vec<_>>())];
    model.hidden = vec![0, 2];
    let shown = numbers(&model, 1.0);
    let [number] = shown.numbers.as_slice() else { panic!("{shown:?}") };
    assert_eq!((number.number, number.instance), (1, instance(&model, 1)), "it points at the one that shows");
    assert!(shown.left_out.is_empty());

    model.hidden = vec![0, 1, 2];
    let nothing = numbers(&model, 1.0);
    assert_eq!((nothing.numbers, nothing.left_out), (vec![], vec!["Block".to_owned()]));
}

#[test]
fn t_draw_25_a_dragged_number_stays_and_the_others_make_room() {
    let model = field(4, 12);
    let own = numbers(&model, 1.0).numbers;
    // Where the number of another part would stand.
    let taken = [own[7].at[0] - 420.0 + 2.0, own[7].at[1] - 297.0];
    let places = BTreeMap::from([(instance(&model, 5), taken)]);
    let (sheet, _) = render_with(&numbered(1.0, places.clone()), &model);
    let moved = &numbers_of(&sheet, 0).numbers;
    assert_eq!(moved.len(), 12);
    assert_close(moved[5].at, [420.0 + taken[0], 297.0 + taken[1]], "it is where it was put");
    let others: Vec<PartNumber> = moved.iter().filter(|number| number.number != 6).cloned().collect();
    assert_tidy(&sheet, 0, &others);
    assert!(others.iter().all(|other| apart(other.at, moved[5].at) >= 11.0 - 1e-6), "{moved:?}");

    let mut elsewhere = numbered(1.0, places.clone());
    elsewhere.views[0].position = [400.0, 320.0];
    let (sheet, _) = render_with(&elsewhere, &model);
    assert_close(numbers_of(&sheet, 0).numbers[5].at, [400.0 + taken[0], 320.0 + taken[1]], "it goes with its view");

    let gone = BTreeMap::from([(InstanceId::new(), [0.0, 200.0])]);
    let (sheet, _) = render_with(&numbered(1.0, gone), &model);
    assert_eq!(numbers_of(&sheet, 0).numbers, own, "a place for an instance that is gone changes nothing");
}

/// Wherever it is dropped, also between two places of the others.
#[test]
fn t_draw_25_the_others_keep_their_distance_from_a_dragged_number() {
    let model = field(4, 12);
    for other in &numbers(&model, 1.0).numbers {
        for aside in [-8.0, -4.0, 4.0, 8.0] {
            let place = [other.at[0] - 420.0 + aside, other.at[1] - 297.0];
            let (sheet, _) = render_with(&numbered(1.0, BTreeMap::from([(instance(&model, 5), place)])), &model);
            let numbers = &numbers_of(&sheet, 0).numbers;
            let (dragged, others): (Vec<_>, Vec<_>) = numbers.iter().partition(|number| number.number == 6);
            assert_eq!((dragged.len(), others.len()), (1, 11));
            for other in others {
                assert!(apart(other.at, dragged[0].at) >= 11.0 - 1e-6, "{other:?} is too close to {:?}", dragged[0]);
            }
        }
    }
}

/// Whoever pulls one out of the row does not want the next one on its leader, or all others somewhere else.
#[test]
fn t_draw_25_the_others_keep_clear_of_the_leader_of_a_dragged_number() {
    let model = field(4, 12);
    let own = numbers(&model, 1.0).numbers;
    for (index, dragged) in own.iter().enumerate() {
        let [start, end] = dragged.leader.unwrap();
        let share = 25.0 / apart(start, end);
        let further_out = [0, 1].map(|axis| dragged.at[axis] + (start[axis] - end[axis]) * share);
        let place = [further_out[0] - 420.0, further_out[1] - 297.0];
        let (sheet, _) = render_with(&numbered(1.0, BTreeMap::from([(instance(&model, index), place)])), &model);
        let numbers = &numbers_of(&sheet, 0).numbers;
        let leader = numbers[index].leader.unwrap();
        for other in numbers.iter().filter(|other| other.number != dragged.number) {
            let reach = distance_to_line(other.at, leader);
            assert!(reach >= PART_NUMBER_RADIUS + 1.0 - 1e-6, "{other:?} is {reach} away from {leader:?}");
            let reach = distance_to(bounds(&sheet, 0), other.at);
            assert!(reach < 20.0, "{other:?} went {reach} away from the view for {:?}", numbers[index]);
        }
    }
}

/// Two of the same part can both have the number when both were dragged.
#[test]
fn t_draw_25_each_place_that_somebody_chose_is_kept() {
    let mut model = field(2, 2);
    model.listed = vec![listed("Block", &model.parts.iter().collect::<Vec<_>>())];
    let on_the_part = [-25.0, 1.0];
    let places = BTreeMap::from([(instance(&model, 0), on_the_part), (instance(&model, 1), [30.0, -40.0])]);
    let (sheet, _) = render_with(&numbered(1.0, places), &model);
    let [first, second] = numbers_of(&sheet, 0).numbers.as_slice() else { panic!("{sheet:?}") };
    assert_eq!((first.number, second.number), (1, 1));
    assert_close(first.at, [395.0, 298.0], "it stands on its part");
    assert_eq!(first.leader, None, "the circle covers what it would point to");
    assert!(second.leader.is_some());
}

#[test]
fn t_draw_25_circles_keep_clear_of_what_is_on_the_sheet() {
    let model = field(4, 12);
    let free = numbers(&model, 1.0).numbers;
    let mut drawing = numbered(1.0, BTreeMap::new());
    // Right where circles stood before.
    let covered = [0, 3, 8].map(|index: usize| free[index].at);
    let words = NoteKind::Text { text: "Two needed".to_owned() };
    drawing.notes = covered[..2]
        .iter()
        .map(|[x, y]| Note { id: NoteId::new(), view: None, on: None, at: [x - 8.0, y + 1.75], kind: words.clone() })
        .collect();
    let text_at = [covered[2][0] - 420.0, covered[2][1] - 297.0];
    let a = DimensionTarget { instance: model.parts[8].instance, ..target(edge_ref("front|top", &["front", "top"])) };
    drawing.dimensions = vec![dimension(1, text_at, DimensionKind::Linear { a, b: None })];
    let (sheet, _) = render_with(&drawing, &model);
    let numbers = &numbers_of(&sheet, 0).numbers;
    assert_eq!(numbers.len(), 12);
    assert_tidy(&sheet, 0, numbers);
    for number in numbers {
        for [x, y] in covered {
            // The dimension says 40, and the notes are wider than that.
            let text = [x - 2.8, y - 1.75, x + 2.8, y + 1.75];
            assert!(distance_to(text, number.at) >= PART_NUMBER_RADIUS + 1.0 - 1e-6, "{number:?} covers {text:?}");
        }
    }
    let ViewOutcome::Drawn { dimensions, .. } = &sheet.views[0].outcome else { panic!() };
    assert!(matches!(dimensions[0].outcome, DimensionOutcome::Value { .. }), "{dimensions:?}");
}

#[test]
fn t_draw_25_two_views_do_not_put_their_numbers_onto_each_other() {
    let model = field(4, 12);
    let mut drawing = numbered(1.0, BTreeMap::new());
    drawing.views.push(DrawingView { id: view_id(2), position: [420.0, 220.0], ..drawing.views[0].clone() });
    let (sheet, _) = render_with(&drawing, &model);
    let [upper, lower] = [0, 1].map(|view| numbers_of(&sheet, view).numbers.clone());
    assert_eq!((upper.len(), lower.len()), (12, 12));
    for own in &upper {
        assert!(distance_to(bounds(&sheet, 1), own.at) >= PART_NUMBER_RADIUS + 1.0, "{own:?} covers the other view");
        for other in &lower {
            assert!(apart(own.at, other.at) >= 11.0 - 1e-6, "{own:?} and {other:?}");
        }
    }
}

/// What the exporters write below the lowest thing in a view: 5 mm of space, then letters of 3.5 mm.
fn name_of(sheet: &RenderedSheet, view: usize) -> [f64; 4] {
    let circles = numbers_of(sheet, view).numbers.iter().map(|number| number.at[1] - PART_NUMBER_RADIUS);
    let baseline = circles.fold(bounds(sheet, view)[1], f64::min) - 8.5;
    let RenderedView { name, position, .. } = &sheet.views[view];
    let half = Font::embedded().unwrap().width(name, 3.5) / 2.0;
    [position[0] - half, baseline, position[0] + half, baseline + 3.5]
}

fn area_of(Rectangle { at, size }: Rectangle) -> [f64; 4] {
    [at[0], at[1], at[0] + size[0], at[1] + size[1]]
}

fn overlap(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// On an A4 sheet the title block takes two thirds of the width.
#[test]
fn t_draw_25_the_name_of_the_view_keeps_its_room_below_the_circles() {
    for (count, position) in [(3, [180.0, 90.0]), (12, [180.0, 95.0]), (12, [75.0, 62.0]), (24, [150.0, 110.0])] {
        let model = field(4, count);
        let mut drawing = numbered(0.5, BTreeMap::new());
        drawing.sheet = Sheet { width: 297.0, height: 210.0, ..drawing.sheet };
        (drawing.views[0].position, drawing.views[0].name) = (position, "All parts from above".to_owned());
        let (sheet, _) = render_with(&drawing, &model);
        let numbers = &numbers_of(&sheet, 0).numbers;
        assert_eq!(numbers.len(), count);
        assert_tidy(&sheet, 0, numbers);
        let SheetFrame { border, title_block, .. } = SheetFrame::of(&sheet.sheet);
        let (name, [left, bottom, right, _]) = (name_of(&sheet, 0), area_of(border));
        assert!(!overlap(name, area_of(title_block)), "{count} parts: {name:?} stands in the title block");
        assert!(name[0] > left && name[1] > bottom && name[2] < right, "{count} parts: {name:?} is not in {border:?}");
    }
}

#[test]
fn t_draw_25_leaders_keep_clear_of_the_title_block() {
    let model = field(4, 12);
    let mut drawing = numbered(0.5, BTreeMap::new());
    drawing.sheet = Sheet { width: 297.0, height: 210.0, ..drawing.sheet };
    drawing.views[0].name.clear();
    let mut below = 0;
    for x in [80.0, 90.0, 100.0, 110.0, 120.0] {
        drawing.views[0].position = [x, 70.0];
        let (sheet, _) = render_with(&drawing, &model);
        let title_block = area_of(SheetFrame::of(&sheet.sheet).title_block);
        let sides = [[0, 1, 2, 1], [0, 3, 2, 3], [0, 1, 0, 3], [2, 1, 2, 3]].map(|of| of.map(|end| title_block[end]));
        for number in &numbers_of(&sheet, 0).numbers {
            below += usize::from(number.at[1] < title_block[3]);
            let leader = number.leader.unwrap();
            let is_crossed = sides.iter().any(|[a, b, c, d]| cross(leader, [[*a, *b], [*c, *d]]));
            assert!(!is_crossed, "at {x}: {number:?} runs through {title_block:?}");
        }
    }
    assert!(below > 0, "no circle stood beside the title block");
}

/// Where a view leaves no room, the numbers stand along the border of the sheet, as many as fit there.
#[test]
fn t_draw_25_a_full_sheet_still_has_its_numbers() {
    for (model, scale, [width, height], count) in
        [(field(4, 12), 1.0, [210.0, 80.0], 12), (field(8, 40), 0.1, [60.0, 40.0], 6)]
    {
        let mut drawing = numbered(scale, BTreeMap::new());
        drawing.sheet = Sheet { width, height, ..drawing.sheet };
        drawing.views[0].position = [width / 2.0, height / 2.0];
        let (sheet, _) = render_with(&drawing, &model);
        let PartNumbers { numbers, left_out, .. } = numbers_of(&sheet, 0);
        assert_eq!((numbers.len(), left_out.len()), (count, model.parts.len() - count));
        let names: Vec<_> = numbers.iter().map(|number| &number.name).chain(left_out).collect();
        assert!(model.listed.iter().all(|part| names.contains(&&part.name)), "{names:?}");
        for number in numbers {
            let [x, y] = number.at;
            assert!((0.0..=width).contains(&x) && (0.0..=height).contains(&y), "{number:?} is off the sheet");
        }
    }
}

#[test]
fn t_draw_25_on_a_full_sheet_the_title_block_stays_readable() {
    let model = field(7, 37);
    let mut drawing = numbered(0.2, BTreeMap::new());
    drawing.sheet = Sheet { width: 297.0, height: 210.0, ..drawing.sheet };
    drawing.views[0].position = [75.0, 74.0];
    let (sheet, _) = render_with(&drawing, &model);
    let title_block = area_of(SheetFrame::of(&sheet.sheet).title_block);
    let PartNumbers { numbers, left_out, .. } = numbers_of(&sheet, 0);
    assert_eq!((numbers.len(), left_out.len()), (37, 0));
    for number in numbers {
        assert!(distance_to(title_block, number.at) >= PART_NUMBER_RADIUS, "{number:?} covers {title_block:?}");
    }
}

#[test]
fn t_draw_25_three_digits_are_smaller() {
    let model = field(10, 101);
    let mut drawing = numbered(0.5, BTreeMap::new());
    drawing.sheet = Sheet { width: 1189.0, height: 841.0, ..drawing.sheet };
    let (sheet, _) = render_with(&drawing, &model);
    let numbers = &numbers_of(&sheet, 0).numbers;
    let heights: Vec<f64> = [0, 8, 98, 99, 100].map(|index: usize| numbers[index].text_height).to_vec();
    assert_eq!(heights, [3.5, 3.5, 3.5, 2.5, 2.5]);
}

#[test]
fn t_draw_25_without_numbers_the_view_says_why() {
    let reason = |sheet: &RenderedSheet| {
        let PartNumbers { numbers, left_out, problem } = numbers_of(sheet, 0);
        assert!(numbers.is_empty() && left_out.is_empty());
        problem.clone().unwrap()
    };
    let mut of_a_part = numbered(1.0, BTreeMap::new());
    of_a_part.views[0].kind = base(TOP);
    let part = Model::part(block(SIZE, 2.0));
    let shown = reason(&render_with(&of_a_part, &part).0);
    assert_eq!(shown, "the view shows a part, and only an assembly has parts to number");

    let model = field(2, 2);
    let short = KernelResponse::Sightings(vec![vec![[0.0, 0.0]]]);
    let invalid = KernelResponse::Sightings(vec![vec![[0.0, f64::NAN]], vec![]]);
    for (answer, expected) in [
        (Err(KernelError::Timeout), "the geometry operation took too long"),
        (Ok(KernelResponse::Pong), "the geometry worker gave an unexpected answer"),
        (Ok(short), "the geometry worker gave an unexpected answer"),
        (Ok(invalid), "the geometry worker gave an unexpected answer"),
    ] {
        let mut kernel = FakeKernel::of(&model);
        kernel.seen = Some(answer);
        let sheet = render(&numbered(1.0, BTreeMap::new()), DisplayUnits::Millimeters, &model, &kernel).unwrap();
        assert_eq!(reason(&sheet), expected);
        assert!(!visible(&sheet.views[0]).is_empty(), "the view itself is drawn");
    }

    let mut plain = numbered(1.0, BTreeMap::new());
    plain.views[0].part_numbers = None;
    let (sheet, kernel) = render_with(&plain, &model);
    let ViewOutcome::Drawn { part_numbers, .. } = &sheet.views[0].outcome else { panic!() };
    assert_eq!(part_numbers, &None);
    assert_eq!(kernel.views().len(), 1);
}
