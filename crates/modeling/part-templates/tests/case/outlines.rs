//! T-TEMPLATE-03 and T-TEMPLATE-04: walls around boards of all shapes, and how they follow their numbers.

use allsmith_doc_model::*;
use allsmith_part_templates::{BoardShape, CaseChoices};
use allsmith_sketch_outline::{Loop, Segment};

use crate::{
    boards::{
        bare, chain, l_shape, lines, notched, plan, rectangle, refused, rounded_rectangle, suggested, with_holes,
    },
    made::{Made, distances, settled},
};

const SAME: f64 = 1e-3;

fn made(board: &BoardShape) -> Made {
    Made::of(board, &CaseChoices::default())
}

fn boards() -> Vec<(&'static str, BoardShape)> {
    vec![
        ("four holes", with_holes(3.2)),
        ("a rectangle", bare(rectangle())),
        ("round corners", bare(rounded_rectangle(4.0))),
        ("an L", bare(l_shape())),
        ("a circle", bare(chain([Segment::circle([20.0, 10.0], 15.0)]))),
        ("a notch", bare(notched(9.0))),
        ("a slanted corner", bare(lines(&[[0.0, 0.0], [50.0, 0.0], [50.0, 18.0], [38.0, 30.0], [0.0, 30.0]]))),
    ]
}

/// Whether the walls of a case are as thick as its numbers say, and the lid fits into them.
fn assert_fits(name: &str, board: &Loop, made: &Made) {
    let Made { case, lid, .. } = *made;
    let number = |number: &str| made.number(&format!("case_{number}")).unwrap();
    let [gap, wall, play] = ["gap", "wall", "play"].map(number);
    let area = |part: PartId, step: &str| made.area(part, step);
    let (outside, inside, rim) = (area(case, "Outside"), area(case, "Inside"), area(case, "Room for the lip"));
    let (cover, lip) = (area(lid, "Lid"), area(lid, "Lip"));
    // As far as in the corner between two walls that meet at a right angle.
    let corner = 2.0_f64.sqrt();
    for (what, from, to, wanted) in [
        ("gap", board, &inside.edge, gap),
        ("wall", &inside.edge, &outside.edge, wall),
        ("wall around the lip", &rim.edge, &outside.edge, 0.4 * wall),
        ("play", &lip.edge, &rim.edge, play),
        ("lip", &lip.cutouts[0], &lip.edge, 0.6 * wall - play),
        ("inside of the lip", &lip.cutouts[0], &inside.edge, 0.0),
        ("lid", &cover.edge, &outside.edge, 0.0),
    ] {
        let [least, most] = distances(from, to);
        assert!((least - wanted).abs() < SAME, "{name}: {what} {least} instead of {wanted}");
        assert!(most < wanted * corner + SAME, "{name}: {what} up to {most} instead of {wanted}");
    }
    assert_eq!(outside.cutouts.len() + inside.cutouts.len() + rim.cutouts.len() + cover.cutouts.len(), 0);
    assert_eq!(lip.cutouts.len(), 1);
}

fn assert_held(name: &str, board: &BoardShape) {
    let made = made(board);
    for (step, sketch) in made.sketches() {
        let settled = settled(sketch);
        for (drawn, solved) in sketch.entities.iter().zip(&settled.entities) {
            let is_same = match (&drawn.geometry, &solved.geometry) {
                (SketchGeometry::Point { at }, SketchGeometry::Point { at: solved }) => {
                    (0..2).all(|axis| (at[axis] - solved[axis]).abs() < 1e-5)
                }
                (SketchGeometry::Circle { radius, .. }, SketchGeometry::Circle { radius: solved, .. }) => {
                    (radius - solved).abs() < 1e-5
                }
                (drawn, solved) => drawn == solved,
            };
            assert!(is_same, "{name}, {step}: {drawn:?} moves to {solved:?}");
        }
    }
    assert_fits(name, &board.outline, &made);
}

#[test]
fn t_template_03_a_case_consists_of_steps_that_are_held_where_they_are_drawn() {
    assert_held("four holes", &with_holes(3.2));
}

#[test]
#[ignore = "slow"]
fn t_template_03_cases_of_all_shapes_are_held_where_they_are_drawn() {
    boards().iter().for_each(|(name, board)| assert_held(name, board));
}

#[test]
fn t_template_03_a_case_consists_of_these_steps() {
    let made = made(&with_holes(3.2));
    assert_eq!(made.names(made.case), ["Outside", "Inside", "Room for the lip", "Posts", "Holes for M3 inserts"]);
    assert_eq!(made.names(made.lid), ["Lid", "Lip", "Tubes", "Holes for M3 screws"]);
    let heights = |part, step| made.heights(part, step);
    // The board lies between 0 and 1.6, with 5 mm below and 2 mm above it.
    assert_eq!(heights(made.case, "Outside"), [-7.0, 3.6]);
    assert_eq!(heights(made.case, "Inside"), [-5.0, f64::INFINITY]);
    assert_eq!(heights(made.case, "Posts"), [-5.0, 0.0]);
    assert_eq!(heights(made.case, "Holes for M3 inserts"), [-6.0, 0.0]);
    assert_eq!(heights(made.lid, "Lid"), [3.6, 5.6]);
    assert_eq!(heights(made.lid, "Lip"), [0.6, 3.6]);
    assert_eq!(heights(made.case, "Room for the lip"), [0.3, f64::INFINITY]);
    assert_eq!(heights(made.lid, "Tubes"), [1.6, 3.6]);
    assert_eq!(heights(made.lid, "Holes for M3 screws"), [f64::NEG_INFINITY, 5.6]);
}

const OTHER_NUMBERS: [(&str, &str); 5] =
    [("case_wall", "3"), ("case_gap", "0.5"), ("case_play", "0.2"), ("case_floor", "1.5"), ("case_above", "9")];

fn assert_follows(name: &str, made: &Made) {
    assert_eq!(made.heights(made.case, "Outside"), [-6.5, 10.6], "{name}");
    assert_eq!(made.heights(made.lid, "Lid"), [10.6, 12.1], "{name}");
    assert_eq!(made.heights(made.lid, "Lip"), [7.6, 10.6], "{name}");
}

#[test]
fn t_template_03_a_case_follows_its_numbers() {
    let board = with_holes(3.2);
    let mut made = made(&board);
    OTHER_NUMBERS.into_iter().for_each(|(number, value)| made.set(number, value));
    assert_fits("four holes", &board.outline, &made);
    assert_follows("four holes", &made);
}

#[test]
#[ignore = "slow"]
fn t_template_03_cases_of_all_shapes_follow_each_of_their_numbers() {
    for (name, board) in boards() {
        let mut made = made(&board);
        for (number, value) in OTHER_NUMBERS {
            made.set(number, value);
            assert_fits(&format!("{name} with {number} = {value}"), &board.outline, &made);
        }
        assert_follows(name, &made);
    }
}

#[test]
fn t_template_03_only_numbers_that_are_used_come_with_a_case() {
    let names = |board: &BoardShape, choices: &CaseChoices| {
        let parts = allsmith_part_templates::case(board, choices, "case2").unwrap();
        let name = |edit: &NumberEdit| match edit {
            NumberEdit::Set { name, formula, .. } => format!("{name} = {formula}"),
            other => panic!("{other:?}"),
        };
        parts.numbers.iter().map(name).collect::<Vec<_>>().join(", ")
    };
    let always = "case2_gap = 1, case2_wall = 2, case2_floor = 2, case2_below = 5, case2_board = 1.6, \
                  case2_above = 2, case2_lip = 3, case2_play = 0.3";
    let suggested = CaseChoices::default();
    assert_eq!(names(&bare(rounded_rectangle(4.0)), &suggested), always);
    assert_eq!(
        names(&bare(rectangle()), &suggested),
        format!("{always}, case2_corner = min(3, case2_gap + case2_wall)")
    );
    let sharp = CaseChoices { corner: Some(0.0), ..suggested };
    assert_eq!(names(&bare(rectangle()), &sharp), always);
}

/// With walls of 3 mm, the centres of the arcs of the lip lie in the corners of its inner line.
#[test]
fn t_template_03_a_case_can_be_made_with_walls_of_any_thickness() {
    let with = |wall: f64| CaseChoices { wall: Some(wall), ..CaseChoices::default() };
    for tenths in 12..=50 {
        let wall = f64::from(tenths) / 10.0;
        let parts = allsmith_part_templates::case(&with_holes(3.2), &with(wall), "case");
        parts.unwrap_or_else(|error| panic!("{wall} mm: {error}"));
    }
    assert_fits("walls of 3 mm", &rectangle(), &Made::of(&with_holes(3.2), &with(3.0)));
}

/// Otherwise the walls would be thinner there than anywhere else.
#[test]
fn t_template_03_upright_edges_are_rounded_no_more_than_the_walls_allow() {
    let wide = CaseChoices { corner: Some(8.0), ..CaseChoices::default() };
    let mut made = Made::of(&bare(rectangle()), &wide);
    assert_eq!(made.number("case_corner"), Some(3.0));
    made.set("case_wall", "4");
    assert_eq!(made.number("case_corner"), Some(5.0));
    assert_fits("a wide corner", &rectangle(), &made);
}

#[test]
fn t_template_04_walls_are_equally_thick_in_notches_too() {
    let sharp = CaseChoices { corner: Some(0.0), ..CaseChoices::default() };
    for width in [6.5, 7.0, 9.0, 20.0] {
        let made = Made::of(&bare(notched(width)), &sharp);
        assert_fits(&format!("a notch of {width} mm"), &notched(width), &made);
    }
}

/// The arc in the corner of the notch is smaller than the way from the board to the outside of the wall (A901).
#[test]
fn t_template_04_a_small_arc_in_an_inner_corner_does_not_reach_the_outside() {
    let outline = chain([
        Segment::line([0.0, 0.0], [50.0, 0.0]),
        Segment::line([50.0, 0.0], [50.0, 15.0]),
        Segment::line([50.0, 15.0], [22.0, 15.0]),
        Segment::through([22.0, 15.0], [22.0 - 2.0_f64.sqrt(), 17.0 - 2.0_f64.sqrt()], [20.0, 17.0]),
        Segment::line([20.0, 17.0], [20.0, 30.0]),
        Segment::line([20.0, 30.0], [0.0, 30.0]),
        Segment::line([0.0, 30.0], [0.0, 0.0]),
    ]);
    let made = made(&bare(outline.clone()));
    assert_fits("a small arc", &outline, &made);
    let count = |step: &str| made.area(made.case, step).edge.curves.len();
    assert_eq!([count("Inside"), count("Outside")], [7 + 5, 6 + 5], "with one arc in each outer corner");
}

#[test]
fn t_template_04_a_notch_without_room_for_two_walls_is_refused_with_its_place() {
    let follow = CaseChoices { follows_outline: Some(true), ..CaseChoices::default() };
    let board = bare(notched(4.0));
    assert_eq!(refused(&board, &follow), "follows_outline leaves no room for the walls at (25.0, 20.0)");

    let suggested = suggested(&board);
    assert!(!suggested.follows_outline);
    assert_eq!(suggested.not_done[0], "The case is a box around the board and does not follow its outline.");
    let made = made(&board);
    assert_fits("a box", &rectangle(), &made);
    assert_eq!(made.area(made.case, "Inside").edge.curves.len(), 8);

    // Nobody misses anything when the board is a box itself.
    let box_around = CaseChoices { follows_outline: Some(false), ..CaseChoices::default() };
    assert_eq!(plan(&with_holes(3.2), &box_around).not_done, [""; 0]);
}

#[test]
fn t_template_04_an_outline_with_too_many_curves_gets_a_box() {
    let teeth = (0..20).flat_map(|tooth| {
        let left = f64::from(tooth) * 10.0;
        [[left, 0.0], [left + 5.0, 0.0], [left + 5.0, -8.0], [left + 10.0, -8.0]]
    });
    let corners: Vec<_> = teeth.chain([[200.0, 30.0], [0.0, 30.0]]).collect();
    let board = bare(lines(&corners));
    let follow = CaseChoices { follows_outline: Some(true), ..CaseChoices::default() };
    let reason = refused(&board, &follow);
    assert!(reason.starts_with("follows_outline works with up to 60 lines and arcs"), "{reason}");
    assert!(!suggested(&board).follows_outline);
}
