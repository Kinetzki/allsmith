//! How things are called. Every name can be missing.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{Scene, mm, pad, points, rectangle, round, surface_pad};
use allsmith_electronics_model::{
    Angle, AreaKind, BoardText, Forbidden, LayerText, MarkId, PadKind, Point, Shape, Side, TextPlace, TextStyle,
};

use crate::support::{at, bare_hole, board, last_footprint, last_track, problems, texts};

#[test]
fn a_distance_is_told_in_plain_words() {
    let mut scene = board();
    scene.pad_of("VCC", surface_pad(round(1.0)), [10.0, 10.0], Side::Front);
    last_footprint(&mut scene).reference = "R5".into();
    scene.track_of("GND", "F.Cu", at(5.0, 10.0), at(9.2803, 10.0));
    let expected = "the track of GND is 0.12 mm away from pad 1 of R5 (VCC), but 0.2 mm are needed";
    assert_eq!(texts(&problems(&scene)), [expected]);
}

#[test]
fn what_has_no_name_is_still_described() {
    let nameless = |scene: &mut Scene, number: &str, reference: &str, name: &str| {
        let placed = last_footprint(scene);
        let mut own = (*placed.footprint).clone();
        own.pads[0].number = number.into();
        own.name = name.into();
        placed.footprint = own.into();
        placed.reference = reference.into();
        placed.nets = vec![None];
    };
    let cases = [
        ("7", "U1", "SOT-23", "pad 7 of U1"),
        ("", "U1", "SOT-23", "a pad of U1"),
        ("7", "", "SOT-23", "pad 7 of a SOT-23"),
        ("", "", "", "a pad of a component without a reference"),
    ];
    for (number, reference, name, expected) in cases {
        let mut scene = board();
        scene.pad(surface_pad(round(1.0)), [10.0, 10.0], Side::Front);
        nameless(&mut scene, number, reference, name);
        scene.track_of("GND", "F.Cu", at(5.0, 10.0), at(10.0, 10.0));
        assert_eq!(texts(&problems(&scene)), [format!("the track of GND touches {expected}")]);
    }

    let mut scene = board();
    bare_hole(&mut scene, [10.0, 10.0]);
    nameless(&mut scene, "", "", "MountingHole");
    scene.track("F.Cu", [5.0, 10.0], [9.3, 10.0]);
    last_track(&mut scene).net = None;
    let expected = "the track without a net is 0.1 mm away from a hole of a MountingHole, but 0.25 mm are needed";
    assert_eq!(texts(&problems(&scene)), [expected]);
}

#[test]
fn holes_edges_and_sizes_are_told_in_plain_words() {
    let mut scene = board();
    let hole = pad(PadKind::Through, Point::ORIGIN, round(1.1), &["F.Cu", "B.Cu"]);
    scene.pad_of("VCC", hole, [10.0, 10.0], Side::Front);
    scene.via_of("VCC", [10.7, 10.0], "F.Cu", "B.Cu");
    scene.via_of("VCC", [50.0, 50.0], "F.Cu", "B.Cu");
    scene.via_of("VCC", [50.0, 50.0], "F.Cu", "B.Cu");
    scene.track_of("GND", "F.Cu", at(80.0, 0.3), at(90.0, 0.3));
    scene.track_of("GND", "F.Cu", at(80.0, 5.0), at(80.0, -1.0));
    let expected = [
        "the track of GND is 0.2 mm away from the edge of the board, but 0.5 mm are needed",
        "the track of GND reaches over the edge of the board",
        "pad 1 of X1 (VCC) has 0.05 mm of copper around its hole, but at least 0.1 mm are needed",
        "the hole of the via of VCC is 0.05 mm away from the hole of pad 1 of X1 (VCC), but 0.25 mm are needed",
        "the via of VCC and the via of VCC have their holes in the same place",
    ];
    assert_eq!(texts(&problems(&scene)), expected);
}

#[test]
fn texts_and_areas_are_called_by_what_they_say() {
    let mut scene = board();
    let place = TextPlace { at: mm(50.0, 10.0), angle: Angle::ZERO, hidden: false, style: TextStyle::BOARD };
    let text =
        LayerText { layer: "F.Cu".parse().unwrap(), text: "Made with care, and with copper all over".into(), place };
    scene.board.texts.push(Arc::new(BoardText { id: MarkId::new(), text }));
    scene.track("F.Cu", [40.0, 10.0], [60.0, 10.0]);
    assert_eq!(texts(&problems(&scene)), ["the track of SDA touches the text \"Made with care, and with coppe…\""]);

    let mut scene = board();
    let forbids = Forbidden { tracks: true, ..Default::default() };
    scene.area(&["F.Cu"], &rectangle([20.0, 20.0], [40.0, 40.0])).kind = AreaKind::Keepout { forbids };
    scene.track("F.Cu", [30.0, 30.0], [35.0, 30.0]);
    let expected = "the track of SDA lies in a keep-out area without a name, where no tracks are allowed";
    assert_eq!(texts(&problems(&scene)), [expected]);
}

#[test]
fn drawings_on_copper_are_named_by_their_net() {
    let mut scene = board();
    scene.drawing("F.Cu", Shape::Lines { points: points(&[[10.0, 10.0], [20.0, 10.0]]) }, 0.2, false);
    scene.track_of("GND", "F.Cu", at(15.0, 5.0), at(15.0, 10.0));
    assert_eq!(texts(&problems(&scene)), ["the track of GND touches the drawing of SDA"]);
}
