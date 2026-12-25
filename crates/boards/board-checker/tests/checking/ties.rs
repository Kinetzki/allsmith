//! Footprints that join nets on purpose, such as a bridge between two grounds (A176).

use allsmith_copper_geometry::testing::{footprint, long, mm, placed, round, size, surface_pad};
use allsmith_electronics_model::{LayerDrawing, NetName, Pad, PadKind, PadShape, Shape, Side, Size};
use allsmith_electronics_state::{BoardItem, BoardRule, PlacedFootprint};

use crate::support::{at, board, problems, rules, swap_owners, texts};

/// Two pads 0.1 mm apart that a bridge joins, with the pads' nets.
fn bridge(is_tie: bool, nets: [&str; 2]) -> PlacedFootprint {
    let square = |x: f64, number: &str| Pad {
        number: number.into(),
        at: mm(x, 0.0),
        ..surface_pad(PadShape::Rectangle { size: size(1.0, 1.0) })
    };
    let mut bridge = footprint(vec![square(-0.55, "1"), square(0.55, "2")]);
    bridge.drawings.push(LayerDrawing {
        layer: "F.Cu".parse().unwrap(),
        shape: Shape::Lines { points: vec![mm(-0.55, 0.0), mm(0.55, 0.0)] },
        width: long(0.5),
        filled: false,
    });
    if is_tie {
        bridge.net_ties.push(vec!["1".into(), "2".into()]);
    }
    let nets = nets.iter().map(|net| Some(NetName::new(net))).collect();
    PlacedFootprint { nets, ..placed(bridge, mm(10.0, 10.0), 0, Side::Front) }
}

#[test]
fn t_drc_02_a_footprint_may_join_nets_on_purpose() {
    let mut scene = board();
    scene.footprint(bridge(true, ["AGND", "GND"]));
    // Each of them ends 0.15 mm away from the other pad, but within its own.
    scene.track_of("AGND", "F.Cu", at(5.0, 10.0), at(9.8, 10.0));
    scene.track_of("GND", "F.Cu", at(15.0, 10.0), at(10.2, 10.0));
    assert_eq!(problems(&scene), []);

    // The same without the purpose.
    scene.footprints[0] = bridge(false, ["AGND", "GND"]).into();
    let found = problems(&scene);
    let mut gaps: Vec<_> = found.iter().filter_map(|problem| problem.sizes).map(|sizes| sizes.measured).collect();
    gaps.sort();
    // The bridge touches both pads and both tracks.
    assert_eq!(gaps, [0.0, 0.0, 0.0, 0.0, 0.1, 0.15, 0.15].map(long));
    assert!(found.iter().all(|problem| problem.rule == BoardRule::Clearance));
}

#[test]
fn t_drc_02_a_joined_footprint_keeps_other_nets_away() {
    let mut scene = board();
    let bridge = bridge(true, ["AGND", "GND"]);
    let owner = BoardItem::Footprint(bridge.owner);
    scene.footprint(bridge);
    let track = scene.track_of("VCC", "F.Cu", at(10.0, 5.0), at(10.0, 9.8));
    let found = problems(&scene);
    let expected = [
        "the track of VCC touches a drawing of X1",
        "the track of VCC touches pad 1 of X1 (AGND)",
        "the track of VCC touches pad 2 of X1 (GND)",
    ];
    assert_eq!((texts(&found), &found[0].items), (expected.to_vec(), &vec![track, owner]));
    assert_eq!(rules(&found), [BoardRule::Clearance, BoardRule::ShortingItems, BoardRule::ShortingItems]);
}

#[test]
fn a_joined_footprint_keeps_its_other_pads_away() {
    let with_third = |x: f64, hole: Option<Size>| {
        let mut bridge = bridge(true, ["AGND", "GND"]);
        let mut own = (*bridge.footprint).clone();
        own.pads.push(Pad { number: "3".into(), at: mm(x, 0.0), ..own.pads[1].clone() });
        if hole.is_some() {
            own.pads[1] = Pad { kind: PadKind::Through, hole, ..own.pads[1].clone() };
        }
        bridge.footprint = own.into();
        bridge.nets.push(Some("VCC".into()));
        let mut scene = board();
        scene.class(0.05, &["GND", "VCC"]);
        scene.footprint(bridge);
        texts(&problems(&scene)).join("; ")
    };
    // Pad 2 ends 1.05 mm to the right of the middle, and its hole 0.9 mm.
    assert_eq!(with_third(1.6, None), "");
    assert_eq!(with_third(1.5, None), "pad 2 of X1 (GND) touches pad 3 of X1 (VCC)");
    assert_eq!(
        with_third(1.6, Some(size(0.7, 0.7))),
        "pad 3 of X1 (VCC) is 0.2 mm away from the hole of pad 2 of X1 (GND), but 0.25 mm are needed"
    );
}

#[test]
fn a_joined_pad_takes_no_other_net() {
    let mut scene = board();
    scene.footprint(bridge(true, ["AGND", "GND"]));
    scene.track_of("GND", "F.Cu", at(9.4, 5.0), at(9.4, 9.7));
    assert_eq!(texts(&problems(&scene)), ["the track of GND touches pad 1 of X1 (AGND)"]);
}

#[test]
fn a_component_may_lie_on_a_joined_pad() {
    let mut scene = board();
    scene.footprint(bridge(true, ["AGND", "GND"]));
    // Its pad ends 0.15 mm away from the one of GND.
    scene.pad_of("AGND", surface_pad(round(1.0)), [9.4, 10.0], Side::Front);
    assert_eq!(problems(&scene), []);
    swap_owners(&mut scene);
    assert_eq!(problems(&scene), []);
}

#[test]
fn joined_pads_need_no_net() {
    let mut scene = board();
    let mut joined = bridge(true, ["AGND", "GND"]);
    let mut own = (*joined.footprint).clone();
    own.drawings.clear();
    (joined.footprint, joined.nets) = (own.into(), vec![None, None]);
    scene.footprint(joined);
    assert_eq!(problems(&scene), []);
}
