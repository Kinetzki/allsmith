//! Areas of copper and areas in which something is forbidden (A133). How copper fills them is found out again.

use std::collections::BTreeSet;

use allsmith_electronics_model::{
    Area, AreaFill, AreaJoin, AreaKind, CopperLayer, Forbidden, Islands, Layer, LayerDrawing, LayerSet, Length, Shape,
    Side,
};

use super::support::{length, mm, net, read};

const FRONT: Layer = Layer::Copper(CopperLayer::FRONT);
const BACK: Layer = Layer::Copper(CopperLayer::BACK);
const TRIANGLE: &str = "(polygon (pts (xy 110 90) (xy 120 90) (xy 120 80)))";

fn area(contents: &str) -> Area {
    let read = read(&format!("(zone {contents})"));
    assert_eq!((read.board.areas.len(), read.left_out.len()), (1, 0), "{contents}: {:?}", read.left_out);
    (*read.board.areas[0]).clone()
}

#[test]
fn copper_areas_have_the_values_of_kicad() {
    let found = area(&format!(
        "(net \"GND\") (layers \"F.Cu\" \"B.Cu\") (name \"Ground\") (hatch edge 0.5) (priority 3)
        (connect_pads thru_hole_only (clearance 0.3)) (min_thickness 0.2)
        (fill yes (thermal_gap 0.4) (thermal_bridge_width 0.35) (island_removal_mode 1)) {TRIANGLE}
        (polygon (pts (xy 118 89) (xy 119 89) (xy 119 88) (xy 118 88)))
        (filled_polygon (layer \"F.Cu\") (pts (xy 111 89) (xy 119 89) (xy 119 81)))"
    ));
    let fill = AreaFill {
        clearance: length(0.3),
        min_width: length(0.2),
        pads: AreaJoin::SpokesForHoles,
        spoke_gap: length(0.4),
        spoke_width: length(0.35),
        islands: Islands::Keep,
    };
    let expected = Area {
        id: found.id,
        name: "Ground".into(),
        layers: LayerSet::from_iter([FRONT, BACK]),
        outline: vec![mm(10.0, 10.0), mm(20.0, 10.0), mm(20.0, 20.0)],
        cutouts: vec![vec![mm(18.0, 11.0), mm(19.0, 11.0), mm(19.0, 12.0), mm(18.0, 12.0)]],
        kind: AreaKind::Copper { net: net("GND"), priority: 3, fill },
    };
    assert_eq!(found, expected);
}

#[test]
fn areas_keep_their_ids_because_kicad_ranks_equal_ones_by_them() {
    let id = "78f397fb-f307-43cf-b0c9-9721fb35773a";
    let area = |id: &str| format!("(zone (net \"GND\") (layer \"F.Cu\") {id} {TRIANGLE})");
    let ids = |areas: &[String]| -> Vec<String> {
        let read = read(&areas.concat());
        assert_eq!(read.left_out, []);
        read.board.areas.iter().map(|area| area.id.to_string()).collect()
    };
    let (new, old) = (area(&format!("(uuid \"{id}\")")), area(&format!("(tstamp {id})")));
    assert_eq!((ids(std::slice::from_ref(&new)), ids(&[old])), (vec![id.to_owned()], vec![id.to_owned()]));
    let twice = ids(&[new.clone(), new, area("(uuid \"5D03F45A\")"), area("")]);
    assert_eq!(twice[0], id);
    assert_eq!(BTreeSet::from_iter(&twice).len(), 4, "{twice:?}");
}

#[test]
fn copper_areas_join_pads_and_keep_islands_as_in_kicad() {
    let cases = [
        ("", AreaJoin::Spokes, Islands::Remove),
        ("(connect_pads (clearance 0.5))", AreaJoin::Spokes, Islands::Remove),
        ("(connect_pads yes (clearance 0.5))", AreaJoin::Solid, Islands::Remove),
        ("(connect_pads no (clearance 0.5))", AreaJoin::None, Islands::Remove),
        ("(fill yes (island_removal_mode 0))", AreaJoin::Spokes, Islands::Remove),
        ("(fill (island_removal_mode 1))", AreaJoin::Spokes, Islands::Keep),
    ];
    for (contents, pads, islands) in cases {
        let AreaKind::Copper { net, priority, fill } = area(&format!("(layer \"F.Cu\") {contents} {TRIANGLE}")).kind
        else {
            panic!("{contents}")
        };
        assert_eq!((net, priority, fill.pads, fill.islands), (None, 0, pads, islands), "{contents}");
    }
}

#[test]
fn keepouts_forbid_the_same_as_in_kicad() {
    let none = Forbidden::default();
    let cases = [
        ("(tracks not_allowed)", Forbidden { tracks: true, ..none }),
        ("(vias not_allowed) (tracks allowed)", Forbidden { vias: true, ..none }),
        ("(pads not_allowed)", Forbidden { pads: true, ..none }),
        ("(copperpour not_allowed)", Forbidden { areas: true, ..none }),
        ("(footprints not_allowed)", Forbidden { components: true, ..none }),
    ];
    for (bans, forbids) in cases {
        let found =
            area(&format!("(net 0) (net_name \"\") (layers \"F.Cu\") (name \"antenna\") (keepout {bans}) {TRIANGLE}"));
        assert_eq!((found.name.as_str(), found.kind), ("antenna", AreaKind::Keepout { forbids }), "{bans}");
        assert_eq!(found.outline, [mm(10.0, 10.0), mm(20.0, 10.0), mm(20.0, 20.0)]);
    }
}

/// Curved outlines become straight pieces, and a corner that is named twice stays one.
#[test]
fn outlines_can_have_curves() {
    let found = area(
        "(layer \"F.Cu\") (polygon (pts (xy 110 90) (arc (start 120 90) (mid 125 85) (end 120 80)) (xy 110 80)
        (xy 110 90)))",
    );
    assert_eq!((found.outline[0], found.outline[1]), (mm(10.0, 10.0), mm(20.0, 10.0)));
    assert_eq!(*found.outline.last().unwrap(), mm(10.0, 20.0));
    assert!(found.outline.contains(&mm(20.0, 20.0)));
    let furthest = found.outline.iter().map(|corner| corner.x).max().unwrap();
    assert!((24_995_000..=25_000_000).contains(&furthest), "{furthest}");
}

/// Ours know areas only on copper. What KiCad has filled last on another layer stays there as a drawing.
#[test]
fn an_area_without_copper_becomes_a_drawing() {
    let read = read(&format!(
        "(zone (net \"\") (layer \"F.SilkS\") (fill yes) {TRIANGLE}
        (filled_polygon (layer \"F.SilkS\") (pts (xy 111 89) (xy 119 89) (xy 119 81))))"
    ));
    let drawing = LayerDrawing {
        layer: Layer::Print(Side::Front),
        shape: Shape::Polygon { points: vec![mm(11.0, 11.0), mm(19.0, 11.0), mm(19.0, 19.0)] },
        width: Length::ZERO,
        filled: true,
    };
    let [found] = &read.board.drawings[..] else { panic!("{:?}", read.board.drawings) };
    assert_eq!((&found.drawing, read.board.areas.len()), (&drawing, 0));
    assert_eq!(read.summary(), [("areas on layers without copper", 1, 2)]);
}

/// In a footprint, KiCad gives the places of areas on the board.
#[test]
fn areas_in_a_footprint_turn_and_move_with_it() {
    let read = read(&format!(
        "(footprint \"F\" (layer \"F.Cu\") (at 110 90 90)
        (zone (layers \"F.Cu\") (keepout (tracks not_allowed)) (polygon (pts (xy 110 90) (xy 110 80) (xy 105 80))))
        (zone (net \"GND\") (layer \"B.Cu\") {TRIANGLE}))"
    ));
    // Ten to the right of the footprint before it was turned, and then five up.
    let [keepout] = &read.footprints[0].keepouts[..] else { panic!("{:?}", read.footprints) };
    assert_eq!(keepout.outline, [mm(0.0, 0.0), mm(10.0, 0.0), mm(10.0, 5.0)]);
    assert_eq!((keepout.layers, keepout.forbids.tracks), (LayerSet::from_iter([FRONT]), true));
    let [copper] = &read.board.areas[..] else { panic!("{:?}", read.board.areas) };
    assert_eq!(copper.outline, [mm(10.0, 10.0), mm(20.0, 10.0), mm(20.0, 20.0)]);
    assert_eq!((copper.layers, copper.kind.net()), (LayerSet::from_iter([BACK]), net("GND").as_ref()));
    assert_eq!(read.summary(), [("copper areas that belong to a footprint", 1, 4)]);
}
