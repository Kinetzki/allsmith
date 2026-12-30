//! T-TEMPLATE-05: what is chosen when nobody does, and what cannot be chosen.

use allsmith_part_templates::{BoardShape, CaseChoices, CaseSizes, NeededPart, StandardKind};

use crate::{
    boards::{bare, component, hanging, plan, rectangle, refused, suggested, with_holes},
    made::Made,
};

fn choose(change: impl FnOnce(&mut CaseChoices)) -> CaseChoices {
    let mut choices = CaseChoices::default();
    change(&mut choices);
    choices
}

fn screw(size: &'static str, length: f64, count: u32) -> [NeededPart; 2] {
    let part = |kind, length| NeededPart { kind, size, length, count };
    [part(StandardKind::CapScrew, Some(length)), part(StandardKind::Insert, None)]
}

/// A plug at the right edge of a board with four holes, which ends this far beyond the edge.
fn with_plug(out: f64) -> BoardShape {
    let plug = component("J1", [45.0 + out, 15.0], [10.0, 9.0, 3.2]);
    BoardShape { components: vec![plug], ..with_holes(3.2) }
}

fn openings(board: &BoardShape, choices: &CaseChoices) -> Vec<(String, bool)> {
    plan(board, choices).openings.into_iter().map(|opening| (opening.component, opening.is_open)).collect()
}

#[test]
fn t_template_05_sizes_come_from_the_parts() {
    let sizes = CaseSizes {
        gap: 1.0,
        wall: 2.0,
        floor: 2.0,
        below: 5.0,
        above: 2.0,
        lip: 3.0,
        play: 0.3,
        opening: 1.0,
        corner: 3.0,
    };
    assert_eq!(suggested(&bare(rectangle())).sizes, sizes);

    let components =
        vec![component("U1", [25.0, 15.0], [5.0, 5.0, 12.03]), hanging("J2", [25.0, 15.0], [5.0, 5.0, 4.55])];
    let board = BoardShape { components, ..bare(rectangle()) };
    assert_eq!(suggested(&board).sizes, CaseSizes { above: 14.1, below: 5.6, ..sizes });

    // On a thin board without parts there is no room for the whole lip.
    let thin = BoardShape { thickness: 0.8, ..bare(rectangle()) };
    assert_eq!(suggested(&thin).sizes, CaseSizes { lip: 2.5, ..sizes });
}

#[test]
fn t_template_05_holes_name_their_screws() {
    for (diameter, size, length, below) in [
        (2.2, "M2", 8.0, 5.0),
        (2.05, "M2", 8.0, 5.0),
        (2.7, "M2.5", 10.0, 5.0),
        (3.2, "M3", 10.0, 5.0),
        (3.35, "M3", 10.0, 5.0),
        (4.3, "M4", 12.0, 7.1),
    ] {
        let plan = suggested(&with_holes(diameter));
        assert!(plan.screws);
        assert_eq!(plan.parts, screw(size, length, 4), "{diameter}");
        assert_eq!((plan.sizes.below, plan.not_done), (below, vec![]), "{diameter}");
    }
    for diameter in [2.9, 3.4, 5.3] {
        let plan = suggested(&with_holes(diameter));
        assert_eq!(plan.parts, []);
        let reason = format!("H1 gets no screw, because none from M2 to M4 fits its {diameter} mm.");
        assert_eq!((plan.not_done[0].as_str(), plan.not_done.len()), (reason.as_str(), 5));
    }
}

/// The highest part decides how long the screws have to be, and there are none between 20 and 25 mm.
#[test]
fn t_template_05_there_is_room_for_screws_of_a_usual_length() {
    let board = |height: f64| {
        let components = vec![component("U1", [25.0, 15.0], [5.0, 5.0, height])];
        BoardShape { components, ..with_holes(3.2) }
    };
    for (height, above, length) in [(3.2, 5.2, 14.0), (8.0, 10.0, 18.0), (10.0, 12.0, 20.0), (12.0, 15.7, 25.0)] {
        let plan = suggested(&board(height));
        assert_eq!((plan.sizes.above, plan.parts), (above, screw("M3", length, 4).to_vec()), "{height}");
    }
    let plan = plan(&board(12.0), &choose(|choices| choices.above = Some(14.0)));
    assert_eq!(plan.parts, screw("M3", 0.0, 4)[1..]);
    assert_eq!(plan.not_done, ["No M3 screw of a usual length fits. It would have to be from 20.6 to 23.3 mm long."]);
}

#[test]
fn t_template_05_a_board_without_holes_lies_on_a_ledge() {
    let made = Made::of(&bare(rectangle()), &CaseChoices::default());
    assert_eq!(made.names(made.case), ["Outside", "Inside", "Inside the ledge", "Room for the lip"]);
    assert_eq!(made.heights(made.case, "Inside")[0], 0.0);
    assert_eq!(made.heights(made.case, "Inside the ledge")[0], -5.0);
    assert!((made.area(made.case, "Inside the ledge").area() - 48.0 * 28.0).abs() < 1e-3);
    assert_eq!(made.names(made.lid), ["Lid", "Lip"]);

    let plan = suggested(&bare(rectangle()));
    assert!(!plan.screws);
    assert_eq!(plan.not_done, ["Without screws nothing but its lip holds the lid."]);
    let wanted = refused(&bare(rectangle()), &choose(|choices| choices.screws = Some(true)));
    assert_eq!(wanted, "screws cannot be used. The board has no holes for them.");

    // Two posts alone would let it tip.
    let mut two = with_holes(3.2);
    two.holes.truncate(2);
    let made = Made::of(&two, &CaseChoices::default());
    let steps = ["Outside", "Inside", "Inside the ledge", "Room for the lip", "Posts", "Holes for M3 inserts"];
    assert_eq!(made.names(made.case), steps);
    let without = Made::of(&with_holes(3.2), &choose(|choices| choices.screws = Some(false)));
    assert_eq!(without.names(without.case), ["Outside", "Inside", "Inside the ledge", "Room for the lip"]);
}

#[test]
fn t_template_05_a_part_where_a_post_would_stand_is_named() {
    let with = |part| BoardShape { components: vec![part], ..with_holes(3.2) };
    let below = suggested(&with(hanging("C7", [6.0, 6.0], [2.0, 2.0, 1.0])));
    assert_eq!(below.not_done, ["H1 gets no screw, because C7 is where its post would stand."]);
    assert_eq!(below.parts, screw("M3", 10.0, 3));
    let above = suggested(&with(component("U2", [6.0, 6.0], [2.0, 2.0, 1.0])));
    assert_eq!(above.not_done, ["H1 gets no screw, because U2 is where the lid would press on the board."]);

    let mut board = with(component("U2", [6.0, 6.0], [2.0, 2.0, 1.0]));
    board.holes.truncate(1);
    let wanted = refused(&board, &choose(|choices| choices.screws = Some(true)));
    assert_eq!(
        wanted,
        "screws cannot be used. H1 gets no screw, because U2 is where the lid would press on the board."
    );
    // Turned by 45°, a long part reaches the hole that it does not reach otherwise.
    let mut long = component("U3", [14.0, 14.0], [26.0, 2.0, 1.0]);
    assert_eq!(suggested(&with(long.clone())).not_done, [""; 0]);
    long.angle = 45.0;
    assert_eq!(suggested(&with(long)).not_done.len(), 1);
}

#[test]
fn t_template_05_holes_have_to_be_away_from_the_edge_and_from_each_other() {
    let mut board = with_holes(3.2);
    board.holes[0].at = [2.0, 2.0];
    assert_eq!(suggested(&board).not_done, ["H1 gets no screw, because it is too close to the edge of the board."]);
    let wide = plan(&board, &choose(|choices| choices.gap = Some(1.5)));
    assert_eq!(wide.not_done, [""; 0]);

    board.holes[0].at = [40.0, 4.0];
    assert_eq!(suggested(&board).not_done, ["H2 gets no screw, because it is too close to another one."]);
}

#[test]
fn t_template_05_openings_are_offered_for_what_reaches_the_edge() {
    let mut board = with_plug(0.4);
    board.components.extend([
        component("U1", [25.0, 15.0], [5.0, 5.0, 1.0]),
        component("C1", [25.0, 1.5], [2.0, 2.0, 1.0]),
        component("C2", [15.0, 1.4], [2.0, 2.0, 1.0]),
    ]);
    let all = |j1, c2| vec![("J1".to_owned(), j1), ("C1".to_owned(), false), ("C2".to_owned(), c2)];
    assert_eq!(openings(&board, &CaseChoices::default()), all(true, false));
    assert_eq!(openings(&board, &choose(|choices| choices.openings = Some(vec![]))), all(false, false));
    let c2 = choose(|choices| choices.openings = Some(vec!["C2".to_owned()]));
    assert_eq!(openings(&board, &c2), all(false, true));

    // One for something farther away has to be asked for.
    let u1 = choose(|choices| choices.openings = Some(vec!["U1".to_owned()]));
    assert_eq!(openings(&board, &u1).len(), 4);
    let nobody = choose(|choices| choices.openings = Some(vec!["J9".to_owned()]));
    assert_eq!(refused(&board, &nobody), "openings cannot be made for J9, which does not stand on the board");
}

#[test]
fn t_template_05_an_opening_is_wider_than_its_part() {
    let mut board = with_plug(0.4);
    board.components.push(component("U1", [25.0, 15.0], [5.0, 5.0, 8.0]));
    let made = Made::of(&board, &CaseChoices::default());
    let steps = ["Outside", "Inside", "Room for the lip", "Opening for J1", "Posts", "Holes for M3 inserts"];
    assert_eq!(made.names(made.case), steps);
    // 9 mm wide and 3.2 high on the board, with 1 mm around it. It begins within the board and ends beyond the wall.
    let opening = made.area(made.case, "Opening for J1");
    let [width, length] = [9.0 + 2.0, 0.5 + 1.5 * 3.0];
    assert!((opening.area() - width * length).abs() < 1e-3, "{}", opening.area());
    let [x, y] = opening.center();
    assert!((x - (49.5 + length / 2.0)).abs() < 1e-3 && (y - 15.0).abs() < 1e-3, "{x}, {y}");
    assert_eq!(made.heights(made.case, "Opening for J1"), [0.6, 5.8]);
    // The lip ends far above it.
    assert_eq!(made.names(made.lid), ["Lid", "Lip", "Tubes", "Holes for M3 screws"]);
}

#[test]
fn t_template_05_an_opening_close_to_the_lid_goes_up_to_it() {
    let made = Made::of(&with_plug(0.4), &CaseChoices::default());
    assert_eq!(made.heights(made.case, "Opening for J1"), [0.6, f64::INFINITY]);
    assert_eq!(made.names(made.lid)[..3], ["Lid", "Lip", "Opening for J1"]);
    assert_eq!(made.heights(made.lid, "Opening for J1"), [0.6, 6.8]);
}

#[test]
fn t_template_05_something_in_the_wall_needs_an_opening_that_is_open_above() {
    let mut board = with_plug(1.5);
    board.components.push(component("U1", [25.0, 15.0], [5.0, 5.0, 8.0]));
    let made = Made::of(&board, &CaseChoices::default());
    assert_eq!(made.heights(made.case, "Opening for J1")[1], f64::INFINITY);
    let remark = "The opening for J1 goes up to the lid, because J1 stands out from the board. It could not be put \
                  into the case otherwise.";
    assert_eq!(suggested(&board).not_done, [remark]);

    let closed = choose(|choices| choices.openings = Some(vec![]));
    assert_eq!(refused(&board, &closed), "openings have to have one for J1, or the wall would run through it");
    // Something without a telling name gets one as well.
    board.components[0].name = "U7".to_owned();
    assert_eq!(openings(&board, &CaseChoices::default()), [("U7".to_owned(), true)]);
    // One opening goes through one wall only.
    board.components[0].at = [46.5, 26.5];
    let reason = "openings cannot make way for U7, which stands out from the board on more than one side";
    let without_screws = choose(|choices| choices.screws = Some(false));
    assert_eq!(refused(&board, &without_screws), reason);
}

#[test]
fn t_template_05_what_hangs_at_the_edge_gets_room_in_the_ledge_and_an_opening_below() {
    let plug = hanging("J1", [45.4, 15.0], [10.0, 9.0, 3.2]);
    let board =
        BoardShape { components: vec![plug, hanging("C1", [45.4, 15.0], [2.0, 2.0, 1.0])], ..bare(rectangle()) };
    let made = Made::of(&board, &CaseChoices::default());
    let steps = ["Outside", "Inside", "Inside the ledge", "Room for J1", "Room for the lip", "Opening for J1"];
    assert_eq!(made.names(made.case), steps);
    assert_eq!(made.heights(made.case, "Room for J1"), [-5.0, 0.0]);
    assert_eq!(made.heights(made.case, "Opening for J1"), [-4.2, 1.0]);
}

#[test]
fn t_template_05_two_parts_in_one_place_share_an_opening() {
    let mut board = with_plug(0.4);
    board.components.push(component("J2", [45.4, 15.0], [10.0, 4.0, 2.0]));
    let plan = suggested(&board);
    assert_eq!(plan.not_done, ["J2 has no opening of its own, but shares that for J1."]);
    let made = Made::of(&board, &CaseChoices::default());
    assert_eq!(made.names(made.case).iter().filter(|name| name.starts_with("Opening")).count(), 1);
}

#[test]
fn t_template_05_guessed_heights_are_named() {
    let guess = |name: &str| {
        let part = component(name, [25.0, 15.0], [2.0, 2.0, 1.0]);
        allsmith_part_templates::BoardComponent { is_guess: true, ..part }
    };
    for (names, sentence) in [
        (&["U1"][..], "The height of U1 is a guess."),
        (&["U1", "U2", "C3"], "The heights of U1, U2 and C3 are guesses."),
        (&["A", "B", "C", "D", "E", "F", "G"], "The heights of A, B, C, D, E and 2 others are guesses."),
    ] {
        let board = BoardShape { components: names.iter().map(|name| guess(name)).collect(), ..with_holes(3.2) };
        assert_eq!(suggested(&board).not_done, [sentence]);
    }
}

#[test]
fn t_template_05_sizes_that_do_not_go_together_are_refused() {
    let mut board = with_holes(3.2);
    board.components =
        vec![component("U1", [25.0, 15.0], [5.0, 5.0, 8.0]), hanging("C1", [25.0, 15.0], [5.0, 5.0, 6.0])];
    let reason = |change: fn(&mut CaseChoices)| refused(&board, &choose(change));
    assert_eq!(
        reason(|choices| choices.above = Some(8.0)),
        "above has to be at least 8.2 mm, because U1 takes 8 mm there"
    );
    assert_eq!(
        reason(|choices| choices.below = Some(5.0)),
        "below has to be at least 6.2 mm, because C1 takes 6 mm there"
    );
    assert_eq!(reason(|choices| choices.gap = Some(0.0)), "gap has to be from 0.2 to 100 mm");
    assert_eq!(reason(|choices| choices.wall = Some(f64::NAN)), "wall has to be from 1 to 50 mm");
    assert_eq!(
        reason(|choices| choices.play = Some(1.0)),
        "play has to be at most 0.9 mm, or the lip would be too thin"
    );
    assert_eq!(
        reason(|choices| choices.lip = Some(12.0)),
        "lip has to be at most 11.3 mm, or it would reach below the board"
    );
    let shallow = refused(&with_holes(3.2), &choose(|choices| choices.below = Some(3.0)));
    assert_eq!(shallow, "below has to be at least 4.7 mm for the inserts of the M3 screws");
}
