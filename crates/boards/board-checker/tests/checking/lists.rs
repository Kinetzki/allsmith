//! The list as a whole: its order and its length.

use allsmith_board_checker::check;
use allsmith_copper_geometry::testing::{footprint, placed, round, surface_pad};
use allsmith_electronics_model::{ComponentId, Side};
use allsmith_electronics_state::{BoardRule, FootprintOwner, PlacedFootprint, Severity};

use crate::support::{at, bare_hole, board, last_footprint, problems, rules, state};

#[test]
fn errors_come_first_and_each_kind_stays_together() {
    let mut scene = board();
    // Warnings and errors by turns.
    scene.via([30.0, 30.0], "F.Cu", "B.Cu");
    scene.via([30.4, 30.0], "F.Cu", "B.Cu");
    bare_hole(&mut scene, [0.8, 50.0]);
    scene.track_of("GND", "F.Cu", at(30.0, 20.0), at(30.0, 30.0));
    scene.pad(surface_pad(round(1.0)), [0.8, 60.0], Side::Front);
    scene.pad(surface_pad(round(1.0)), [0.8, 70.0], Side::Front);
    last_footprint(&mut scene).is_placed = false;
    scene.track_of("GND", "F.Cu", at(1.7, 50.0), at(5.0, 50.0));

    let (state, copper) = state(&scene);
    let found = check(&state, &copper);
    let expected = [
        (BoardRule::ShortingItems, Severity::Error),
        (BoardRule::CopperEdgeClearance, Severity::Error),
        (BoardRule::NotPlaced, Severity::Error),
        (BoardRule::HoleToHole, Severity::Warning),
    ];
    let order: Vec<_> = found.iter().map(|problem| (problem.severity, problem.rule)).collect();
    let mut sorted = order.clone();
    sorted.sort();
    assert_eq!(order, sorted);
    for (rule, severity) in expected {
        assert!(order.contains(&(severity, rule)), "{rule:?} in {order:?}");
    }
    assert_eq!(found, check(&state, &scene.copper()), "the same board gives the same list");
}

#[test]
fn only_five_hundred_of_a_kind_are_listed() {
    let mut scene = board();
    let component = placed(footprint(Vec::new()), at(120.0, 0.0), 0, Side::Front);
    let lying_around = |count: usize| {
        (0..count).map(|_| {
            let owner = FootprintOwner::Component(ComponentId::new());
            PlacedFootprint { owner, is_placed: false, ..component.clone() }
        })
    };
    for (count, last) in [
        (500, "X1 has no place on the board"),
        (501, "X1 has no place on the board, and 1 more of this kind"),
        (1_734, "X1 has no place on the board, and 1,234 more of this kind"),
    ] {
        scene.footprints = lying_around(count).map(Into::into).collect();
        let found = problems(&scene);
        assert_eq!((found.len(), &*found[499].text), (500, last));
        assert_eq!(found[498].text, "X1 has no place on the board");
    }
}

#[test]
fn a_search_among_very_many_mistakes_ends_early() {
    let mut scene = board();
    for step in 0..150 {
        let along = 10.0 + f64::from(step) * 0.5;
        scene.track_of("GND", "F.Cu", at(10.0, along), at(90.0, along));
        scene.track_of("VCC", "F.Cu", at(along, 10.0), at(along, 90.0));
    }
    let found = problems(&scene);
    assert_eq!((found.len(), rules(&found[..1])), (500, vec![BoardRule::TracksCrossing]));
    let last = &found[499].text;
    assert!(last.ends_with(", and at least 9,500 more of this kind"), "{last}");
}
