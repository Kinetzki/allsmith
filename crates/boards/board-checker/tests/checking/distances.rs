//! T-DRC-01 and T-DRC-04: widths and distances.

use allsmith_copper_geometry::testing::{NET, Scene, long, pad, polygon, round, size, surface_pad};
use allsmith_electronics_model::{Layer, PadKind, PadShape, Point, Side};
use allsmith_electronics_state::{BoardItem, BoardRule, Severity};

use crate::support::{at, bare_hole, bare_slot, board, last_track, last_via, problems, rules, sizes};

struct Probe {
    name: &'static str,
    /// Puts something on the board that lacks this much, in millimetres.
    build: fn(&mut Scene, f64) -> Vec<BoardItem>,
    rule: BoardRule,
    /// Where the problem is shown when it lacks 2 µm.
    at: [f64; 2],
    needed: f64,
    layer: Option<&'static str>,
}

fn copper(scene: &mut Scene, missing: f64) -> Vec<BoardItem> {
    let pad = scene.pad(surface_pad(round(1.0)), [10.0, 10.0], Side::Front);
    // The pad ends at 9.5 mm, the track 0.1 mm after its last point.
    let track = scene.track_of("GND", "F.Cu", at(5.0, 10.0), at(9.2 + missing, 10.0));
    vec![track, pad]
}

fn edge(scene: &mut Scene, missing: f64) -> Vec<BoardItem> {
    vec![scene.pad(surface_pad(round(1.0)), [1.0 - missing, 50.0], Side::Front)]
}

fn cutout(scene: &mut Scene, missing: f64) -> Vec<BoardItem> {
    scene.edge(
        &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]],
        &[&[[40.0, 40.0], [50.0, 40.0], [45.0, 60.0]]],
    );
    vec![scene.pad(surface_pad(round(1.0)), [45.0, 61.0 - missing], Side::Front)]
}

fn hole(scene: &mut Scene, missing: f64) -> Vec<BoardItem> {
    let hole = bare_hole(scene, [20.0, 20.0]);
    let track = scene.track("B.Cu", [15.0, 20.0], [19.15 + missing, 20.0]);
    vec![track, hole]
}

fn slot(scene: &mut Scene, missing: f64) -> Vec<BoardItem> {
    let hole = bare_slot(scene);
    let track = scene.track("B.Cu", [15.0, 20.0], [18.9 + missing, 20.0]);
    vec![track, hole]
}

fn holes(scene: &mut Scene, missing: f64) -> Vec<BoardItem> {
    let mut vias = vec![scene.via([30.0, 30.0], "F.Cu", "B.Cu"), scene.via([30.55 - missing, 30.0], "F.Cu", "B.Cu")];
    vias.sort();
    vias
}

fn width(scene: &mut Scene, missing: f64) -> Vec<BoardItem> {
    let track = scene.track("F.Cu", [10.0, 10.0], [20.0, 10.0]);
    last_track(scene).width = long(0.1 - missing);
    vec![track]
}

fn ring(scene: &mut Scene, missing: f64) -> Vec<BoardItem> {
    let via = scene.via([10.0, 10.0], "F.Cu", "B.Cu");
    last_via(scene).hole = long(0.4 + 2.0 * missing);
    vec![via]
}

fn ring_of_pad(scene: &mut Scene, missing: f64) -> Vec<BoardItem> {
    // The hole is 1 mm wide. The rectangle has the least copper to the left and right of it.
    let shape = PadShape::Rectangle { size: size(1.2 - 2.0 * missing, 3.0) };
    vec![scene.pad(pad(PadKind::Through, Point::ORIGIN, shape, &["F.Cu", "B.Cu"]), [10.0, 10.0], Side::Front)]
}

fn drill(scene: &mut Scene, missing: f64) -> Vec<BoardItem> {
    let via = scene.via([10.0, 10.0], "F.Cu", "B.Cu");
    last_via(scene).hole = long(0.3 - missing);
    vec![via]
}

fn diameter(scene: &mut Scene, missing: f64) -> Vec<BoardItem> {
    let via = scene.via([10.0, 10.0], "F.Cu", "B.Cu");
    // Two less than needed only leave the ring one short, which is no mistake.
    last_via(scene).diameter = long(0.5 - missing);
    vec![via]
}

const PROBES: [Probe; 11] = [
    Probe {
        name: "distance",
        build: copper,
        rule: BoardRule::Clearance,
        at: [9.401, 10.0],
        needed: 0.2,
        layer: Some("F.Cu"),
    },
    Probe {
        name: "edge",
        build: edge,
        rule: BoardRule::CopperEdgeClearance,
        at: [0.249, 50.0],
        needed: 0.5,
        layer: Some("F.Cu"),
    },
    Probe {
        name: "cutout",
        build: cutout,
        rule: BoardRule::CopperEdgeClearance,
        at: [45.0, 60.249],
        needed: 0.5,
        layer: Some("F.Cu"),
    },
    Probe {
        name: "copper to hole",
        build: hole,
        rule: BoardRule::HoleClearance,
        at: [19.376, 20.0],
        needed: 0.25,
        layer: Some("B.Cu"),
    },
    Probe {
        name: "slot",
        build: slot,
        rule: BoardRule::CopperEdgeClearance,
        at: [19.251, 20.0],
        needed: 0.5,
        layer: Some("B.Cu"),
    },
    Probe {
        name: "hole to hole",
        build: holes,
        rule: BoardRule::HoleToHole,
        at: [30.274, 30.0],
        needed: 0.25,
        layer: None,
    },
    Probe {
        name: "width",
        build: width,
        rule: BoardRule::TrackWidth,
        at: [15.0, 10.0],
        needed: 0.1,
        layer: Some("F.Cu"),
    },
    Probe { name: "ring", build: ring, rule: BoardRule::AnnularWidth, at: [10.0, 10.0], needed: 0.1, layer: None },
    Probe {
        name: "ring of a pad",
        build: ring_of_pad,
        rule: BoardRule::AnnularWidth,
        at: [10.0, 10.0],
        needed: 0.1,
        layer: None,
    },
    Probe { name: "drill", build: drill, rule: BoardRule::DrillOutOfRange, at: [10.0, 10.0], needed: 0.3, layer: None },
    Probe {
        name: "diameter",
        build: diameter,
        rule: BoardRule::ViaDiameter,
        at: [10.0, 10.0],
        needed: 0.5,
        layer: None,
    },
];

#[test]
fn t_drc_01_a_rule_missed_by_two_micrometres_is_a_problem() {
    for Probe { name, build, rule, at: [x, y], needed, layer } in PROBES {
        let mut scene = board();
        let items = build(&mut scene, 0.002);
        let found = problems(&scene);
        let [problem] = &found[..] else { panic!("{name}: {found:?}") };
        assert_eq!((problem.rule, &problem.items), (rule, &items), "{name}");
        assert_eq!(problem.at, at(x, y), "{name}");
        assert_eq!(problem.sizes, Some(sizes(needed - 0.002, needed)), "{name}");
        assert_eq!(problem.layer, layer.map(|layer| layer.parse::<Layer>().unwrap()), "{name}");
        let severity = if rule == BoardRule::HoleToHole { Severity::Warning } else { Severity::Error };
        assert_eq!((problem.severity, &problem.note), (severity, &None), "{name}");
    }
}

#[test]
fn t_drc_01_a_rule_that_is_just_met_is_no_problem() {
    // One micrometre is what drawing and rounding may cost (A126).
    for missing in [0.0, 0.001] {
        for Probe { name, build, .. } in PROBES {
            let mut scene = board();
            build(&mut scene, missing);
            assert_eq!(problems(&scene), [], "{name} with {missing} mm less");
        }
    }
}

#[test]
fn t_drc_04_between_two_net_classes_the_larger_distance_counts() {
    let cases = [("FAST", "HIGH", 0.5), ("HIGH", "FAST", 0.5), ("FAST", "GND", 0.3), ("GND", "VCC", 0.2)];
    for (first, second, needed) in cases {
        for missing in [0.0, 0.002] {
            let mut scene = board();
            scene.class(0.3, &["FAST"]);
            scene.class(0.5, &["HIGH"]);
            scene.pad_of(first, surface_pad(round(1.0)), [10.0, 10.0], Side::Front);
            scene.pad_of(second, surface_pad(round(1.0)), [11.0 + needed - missing, 10.0], Side::Front);
            let found: Vec<_> = problems(&scene).iter().map(|problem| (problem.rule, problem.sizes)).collect();
            let expected = [(BoardRule::Clearance, Some(sizes(needed - missing, needed)))];
            assert_eq!(found, expected[..usize::from(missing > 0.0)], "{first} and {second}");
        }
    }
}

#[test]
fn a_milled_slot_is_both_an_edge_and_a_hole() {
    let beside_with = |kind: PadKind, own: Option<f64>, gap: f64, to_hole: f64| {
        let mut scene = board();
        scene.board.rules.minimum.copper_to_hole = long(to_hole);
        bare_slot(&mut scene);
        let mut pad = pad(kind, Point::ORIGIN, round(1.0), &["F.Cu", "F.Mask"]);
        pad.rules.clearance = own.map(long);
        scene.pad(pad, [19.0 - gap, 20.0], Side::Front);
        problems(&scene).iter().map(|problem| (problem.rule, problem.sizes)).collect::<Vec<_>>()
    };
    let beside = |kind: PadKind, gap: f64, to_hole: f64| beside_with(kind, None, gap, to_hole);
    let (edge, hole) = (BoardRule::CopperEdgeClearance, BoardRule::HoleClearance);
    assert_eq!(beside(PadKind::Surface, 0.3, 0.25), [(edge, Some(sizes(0.3, 0.5)))]);
    assert_eq!(beside(PadKind::Surface, 0.55, 0.6), [(hole, Some(sizes(0.55, 0.6)))], "the larger one counts");
    assert_eq!(beside(PadKind::Contact, 0.3, 0.25), [], "contacts belong at the edge");
    assert_eq!(beside(PadKind::Contact, 0.2, 0.25), [(hole, Some(sizes(0.2, 0.25)))]);
    let own = beside_with(PadKind::Contact, Some(0.35), 0.3, 0.25);
    assert_eq!(own, [(hole, Some(sizes(0.3, 0.35)))], "a pad may ask for more itself");
}

#[test]
fn touching_is_wrong_even_where_no_distance_is_needed() {
    let beside = |gap: f64| {
        let mut scene = board();
        scene.board.rules.default.clearance = long(0.0);
        scene.board.rules.minimum.clearance = long(0.0);
        scene.track_of("GND", "F.Cu", at(10.0, 10.0), at(20.0, 10.0));
        scene.track_of("VCC", "F.Cu", at(10.0, 10.2 + gap), at(20.0, 10.2 + gap));
        rules(&problems(&scene))
    };
    assert_eq!(beside(0.0), [BoardRule::ShortingItems]);
    assert_eq!(beside(0.002), []);
}

#[test]
fn a_pad_within_a_drawing_is_shown_where_it_lies() {
    let mut scene = board();
    // To the right of the pad, at the same height, is a corner.
    let diamond = polygon(&[[10.0, 15.0], [15.0, 10.0], [20.0, 15.0], [15.0, 20.0]]);
    let drawing = scene.drawing("F.Cu", diamond, 0.1, true);
    let pad = scene.pad_of("VCC", surface_pad(round(1.0)), [14.0, 15.0], Side::Front);
    let found = problems(&scene);
    let [problem] = &found[..] else { panic!("{found:?}") };
    assert_eq!((problem.rule, problem.at), (BoardRule::ShortingItems, at(14.0, 15.0)));
    assert_eq!(problem.items, [drawing, pad]);
}

#[test]
fn a_distance_set_at_a_pad_counts_instead_of_the_class() {
    let mut scene = board();
    let mut own = surface_pad(round(1.0));
    own.rules.clearance = Some(long(0.1));
    scene.pad_of("GND", own, [10.0, 10.0], Side::Front);
    let other = scene.pad(surface_pad(round(1.0)), [11.15, 10.0], Side::Front);
    assert_eq!(problems(&scene), []);
    // The second pad ends at 11.65 mm. The track belongs to the same net as the first one, but not to that pad.
    let track = scene.track_of("GND", "F.Cu", at(20.0, 10.0), at(11.9, 10.0));
    let found = problems(&scene);
    let [problem] = &found[..] else { panic!("{found:?}") };
    assert_eq!((problem.sizes, &problem.items), (Some(sizes(0.15, 0.2)), &vec![track, other]));
}

#[test]
fn copper_of_one_net_may_touch() {
    let mut scene = board();
    scene.pad(surface_pad(round(1.0)), [10.0, 10.0], Side::Front);
    scene.track_of(NET, "F.Cu", at(10.0, 10.0), at(20.0, 10.0));
    scene.track("F.Cu", [20.0, 10.0], [20.0, 20.0]);
    scene.track("B.Cu", [15.0, 5.0], [15.0, 15.0]);
    assert_eq!(problems(&scene), []);
}
