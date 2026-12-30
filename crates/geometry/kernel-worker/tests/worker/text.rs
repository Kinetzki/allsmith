//! Lines of letters on bodies and beside them.

use std::time::{Duration, Instant};

use allsmith_doc_model::{AxisRef, BodyOperation, FeatureKind, PlaneRef, Point2, TextAlign};
use allsmith_kernel_proto::{BodyTopology, KernelError};
use allsmith_lettering::{Area, Font, Letter, Outline, Piece};

use crate::{
    checks::{assert_close, assert_part, assert_sound},
    part::{GROUND, Part, first_body},
    shapes::{CUT, INTERSECT, JOIN, NEW, add_block},
};

const HEIGHT: f64 = 5.0;
const DEPTH: f64 = 0.5;
const PLATE: f64 = 80.0 * 20.0 * 3.0;

struct Text<'a> {
    plane: PlaneRef,
    text: &'a str,
    at: Point2,
    align: TextAlign,
    angle: f64,
    reverse: bool,
}

/// On the ground, from the origin to the right.
fn text(text: &str) -> Text<'_> {
    Text { plane: GROUND, text, at: [0.0; 2], align: TextAlign::Left, angle: 0.0, reverse: false }
}

impl Text<'_> {
    fn step(self, operation: BodyOperation) -> FeatureKind {
        let Self { plane, text, at: [x, y], align, angle, reverse } = self;
        let (height, depth) = (HEIGHT, DEPTH);
        FeatureKind::Text { plane, text: text.into(), height, depth, x, y, align, angle, reverse, operation }
    }
}

/// 80 x 20 x 3 mm, with its top.
fn plate() -> (Part, PlaneRef) {
    let mut part = Part::new();
    add_block(&mut part, [0.0, 0.0], [80.0, 20.0], 3.0, NEW);
    let top = PlaneRef::on(part.face_facing([0.0, 0.0, 1.0]));
    (part, top)
}

fn letters(text: &str) -> Vec<Letter> {
    Font::embedded().unwrap().outlines(text, HEIGHT).unwrap()
}

/// Of letters whose areas do not overlap.
fn area_of(text: &str) -> f64 {
    letters(text).iter().flat_map(|letter| &letter.areas).flat_map(Area::outlines).map(Outline::signed_area).sum()
}

fn refusal(part: &mut Part, kind: FeatureKind) -> String {
    match part.try_add(kind) {
        Err(KernelError::Rejected { reason }) => reason,
        other => panic!("{other:?}"),
    }
}

#[test]
fn t_worker_28_letters_are_raised_and_engraved() {
    let written = "Ø8 %B";
    let volume = area_of(written) * DEPTH;
    assert!(volume > 10.0);
    for (operation, expected) in [(JOIN, PLATE + volume), (CUT, PLATE - volume), (INTERSECT, volume)] {
        let (mut part, top) = plate();
        let on_top = Text { plane: top, align: TextAlign::Center, ..text(written) };
        part.add(on_top.step(operation));
        assert_part(&part, 1, expected);
        let raised = if operation == JOIN { 3.0 + DEPTH } else { 3.0 };
        assert_close(part.topology().bodies[0].bounds_max[2], raised);
    }
}

#[test]
fn t_worker_28_beside_the_plate_a_text_is_one_body() {
    let (mut part, _) = plate();
    let step = part.add(Text { at: [0.0, 50.0], ..text("i8 %") }.step(NEW));
    assert_part(&part, 2, PLATE + area_of("i8 %") * DEPTH);
    assert_eq!(part.topology().bodies[1].body, first_body(step));
}

/// The box around the letters themselves, from a line that starts at the origin.
fn drawn(text: &str) -> [Point2; 2] {
    let letters = letters(text);
    let points = letters.iter().flat_map(|letter| &letter.areas).flat_map(|area| &area.edge.pieces).map(Piece::to);
    points.fold([[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]], |[low, high], at| {
        [[low[0].min(at[0]), low[1].min(at[1])], [high[0].max(at[0]), high[1].max(at[1])]]
    })
}

#[test]
fn t_worker_28_a_text_stands_where_it_is_put() {
    // Only straight lines, so its corners are those of the box.
    let written = "HEVE";
    let ([low, high], width) = (drawn(written), Font::embedded().unwrap().width(written, HEIGHT));
    let (left, right, top) = (low[0], high[0], high[1]);
    let at = [30.0, -4.0];
    let [x, y] = at;
    let cases = [
        (TextAlign::Left, 0.0, [x + left, y], [x + right, y + top]),
        (TextAlign::Center, 0.0, [x + left - width / 2.0, y], [x + right - width / 2.0, y + top]),
        (TextAlign::Right, 0.0, [x + left - width, y], [x + right - width, y + top]),
        (TextAlign::Left, 90.0, [x - top, y + left], [x, y + right]),
        (TextAlign::Right, 180.0, [x - right + width, y - top], [x - left + width, y]),
    ];
    for (align, angle, low, high) in cases {
        for (reverse, [bottom, top]) in [(false, [0.0, DEPTH]), (true, [-DEPTH, 0.0])] {
            let mut part = Part::new();
            part.add(Text { at, align, angle, reverse, ..text(written) }.step(NEW));
            let BodyTopology { bounds_min, bounds_max, .. } = part.topology().bodies.remove(0);
            let expected = [[low[0], low[1], bottom], [high[0], high[1], top]];
            for (is, should) in [bounds_min, bounds_max].iter().flatten().zip(expected.iter().flatten()) {
                assert!((is - should).abs() < 1e-3, "{align:?} {angle}: {bounds_min:?} {bounds_max:?}, {expected:?}");
            }
        }
    }
}

/// A cedilla is drawn over its letter, and so is an accent that is a character of its own.
#[test]
fn t_worker_28_overlapping_outlines_become_one_piece() {
    for written in ["Ç", "e\u{301}"] {
        let mut part = Part::new();
        part.add(text(written).step(NEW));
        assert_sound(&part);
        let body = part.topology().bodies.remove(0);
        assert!(body.volume <= area_of(written) * DEPTH * (1.0 + 1e-9), "{written}");
    }
    let mut part = Part::new();
    part.add(text("Ç").step(NEW));
    let tops = part.topology().bodies[0].faces.iter().filter(|face| face.reference.name.ends_with("/cap/end")).count();
    assert_eq!(tops, 1);
}

#[test]
fn t_worker_28_a_text_can_be_repeated() {
    let (mut part, top) = plate();
    let engraved = part.add(Text { plane: top, at: [-35.0, -2.0], ..text("A1") }.step(CUT));
    part.add(FeatureKind::LinearPattern {
        source: vec![engraved],
        axis: AxisRef::X,
        spacing: 20.0,
        count: 3,
        second: None,
    });
    assert_part(&part, 1, PLATE - 3.0 * area_of("A1") * DEPTH);
}

#[test]
fn t_worker_28_a_text_that_cannot_be_written_is_refused_with_the_reason() {
    let (mut part, top) = plate();
    let missing = refusal(&mut part, text("A漢").step(NEW));
    assert_eq!(missing, "the font has no \"漢\"");
    assert_eq!(refusal(&mut part, text("\u{200B}").step(NEW)), "the text has nothing that could be seen");
    let above = Text { plane: top.clone(), reverse: true, ..text("A") };
    assert_eq!(refusal(&mut part, above.step(CUT)), "the cut does not touch the body");
    let nowhere = Text { at: [f64::NAN, 0.0], ..text("A") };
    assert_eq!(refusal(&mut part, nowhere.step(NEW)), "the place of the text is not a number");
    let mut flat = Text { plane: top, ..text("A") }.step(CUT);
    if let FeatureKind::Text { depth, .. } = &mut flat {
        *depth = 0.0;
    }
    assert_eq!(refusal(&mut part, flat), "the depth must be above 0");
    assert_close(part.volume(), PLATE);
}

#[test]
#[ignore = "slow"]
fn t_worker_28_twenty_letters_take_less_than_five_seconds() {
    let written = "Gehäuse 80 & Ø8,5 %B";
    assert_eq!(written.chars().count(), 20);
    let (mut part, top) = plate();
    let start = Instant::now();
    part.add(Text { plane: top, align: TextAlign::Center, ..text(written) }.step(CUT));
    let taken = start.elapsed();
    assert!(taken < Duration::from_secs(5), "{taken:?}");
    assert_sound(&part);
}
