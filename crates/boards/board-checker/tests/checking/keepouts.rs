//! T-DRC-05: things in keep-out areas.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{
    Scene, footprint, layers, long, mm, placed, points, rectangle, round, size, surface_pad,
};
use allsmith_electronics_model::{AreaKind, Forbidden, Keepout, Layer, LayerDrawing, PadShape, Shape, Side};
use allsmith_electronics_state::{BoardItem, BoardRule, PlacedFootprint, Severity};

use crate::support::{at, bare_hole, board, problems, texts};

const NOTHING: Forbidden = Forbidden { tracks: false, vias: false, pads: false, areas: false, components: false };

/// From 20 to 40 mm along both axes.
fn keepout(scene: &mut Scene, names: &[&str], forbids: Forbidden) -> BoardItem {
    let area = scene.area(names, &rectangle([20.0, 20.0], [40.0, 40.0]));
    area.name = "Antenna".into();
    area.kind = AreaKind::Keepout { forbids };
    BoardItem::Area(area.id)
}

/// With a courtyard of 4 x 2 mm.
fn component(at: [f64; 2]) -> PlacedFootprint {
    let mut own = footprint(vec![surface_pad(round(0.5))]);
    own.drawings.push(LayerDrawing {
        layer: Layer::Courtyard(Side::Front),
        shape: Shape::Rectangle { from: mm(-2.0, -1.0), to: mm(2.0, 1.0) },
        width: long(0.05),
        filled: false,
    });
    placed(own, mm(at[0], at[1]), 0, Side::Front)
}

#[test]
fn t_drc_05_only_what_a_keep_out_area_forbids_is_an_error() {
    let mut scene = board();
    let area = keepout(&mut scene, &["F.Cu", "B.Cu"], NOTHING);
    let track = scene.track("B.Cu", [22.0, 30.0], [25.0, 30.0]);
    let via = scene.via([28.0, 30.0], "F.Cu", "B.Cu");
    let pad = scene.footprint(component([35.0, 30.0]))[0];
    let owner = BoardItem::Footprint(scene.footprints[0].owner);
    // It gives way by itself, whether the keep-out area asks for that or not.
    scene.area(&["F.Cu"], &rectangle([10.0, 10.0], [30.0, 30.0]));

    let cases = [
        (NOTHING, None, ""),
        (Forbidden { areas: true, ..NOTHING }, None, ""),
        (
            Forbidden { tracks: true, ..NOTHING },
            Some((track, at(22.0, 30.0))),
            "the track of SDA lies in the keep-out area Antenna, where no tracks are allowed",
        ),
        (
            Forbidden { vias: true, ..NOTHING },
            Some((via, at(28.0, 30.0))),
            "the via of SDA lies in the keep-out area Antenna, where no vias are allowed",
        ),
        (
            Forbidden { pads: true, ..NOTHING },
            Some((pad, at(35.0, 30.0))),
            "pad 1 of X1 (SDA) lies in the keep-out area Antenna, where no pads are allowed",
        ),
        (
            Forbidden { components: true, ..NOTHING },
            Some((owner, at(35.0, 30.0))),
            "X1 lies in the keep-out area Antenna, where no components are allowed",
        ),
    ];
    for (forbids, expected, text) in cases {
        Arc::make_mut(&mut scene.board.areas[0]).kind = AreaKind::Keepout { forbids };
        let found = problems(&scene);
        let places: Vec<_> = found.iter().map(|problem| (problem.items.clone(), problem.at)).collect();
        let expected: Vec<_> = expected.into_iter().map(|(item, place)| (vec![item, area], place)).collect();
        assert_eq!(places, expected, "{forbids:?}");
        for problem in found {
            assert_eq!((problem.rule, problem.severity), (BoardRule::ItemsNotAllowed, Severity::Error));
            assert_eq!(problem.text, text);
        }
    }
}

#[test]
fn t_drc_05_an_area_forbids_only_on_its_own_layers_and_not_in_its_cutouts() {
    let all = Forbidden { tracks: true, vias: true, pads: true, areas: true, components: true };
    let mut scene = board();
    keepout(&mut scene, &["B.Cu"], all);
    scene.track("F.Cu", [22.0, 30.0], [25.0, 30.0]);
    scene.footprint(component([35.0, 30.0]));
    assert_eq!(problems(&scene), [], "all of it lies on the front");

    let mut scene = board();
    keepout(&mut scene, &["F.Cu"], all);
    let area = Arc::make_mut(&mut scene.board.areas[0]);
    area.cutouts.push(points(&rectangle([25.0, 25.0], [38.0, 35.0])));
    scene.track("F.Cu", [26.0, 30.0], [30.0, 30.0]);
    scene.via([31.0, 30.0], "F.Cu", "B.Cu");
    scene.footprint(component([35.0, 30.0]));
    assert_eq!(problems(&scene), [], "all of it lies in the cutout");
}

#[test]
fn t_drc_05_things_may_reach_up_to_an_area() {
    let all = Forbidden { tracks: true, vias: true, pads: true, areas: true, components: true };
    let count = |deeper: f64| {
        let mut scene = board();
        keepout(&mut scene, &["F.Cu"], all);
        scene.track("F.Cu", [10.0, 30.0], [19.9 + deeper, 30.0]);
        scene.via([30.0, 19.7 + deeper], "F.Cu", "B.Cu");
        problems(&scene).len()
    };
    assert_eq!([0.0, 0.001, 0.002].map(count), [0, 0, 2]);
}

#[test]
fn t_drc_05_footprints_can_forbid_things_around_them() {
    let mut scene = board();
    let mut module = component([30.0, 30.0]);
    let mut own = (*module.footprint).clone();
    own.keepouts.push(Keepout {
        layers: layers(&["B.Cu"]),
        outline: points(&rectangle([5.0, -2.0], [10.0, 2.0])),
        forbids: Forbidden { tracks: true, components: true, ..NOTHING },
    });
    module.footprint = own.into();
    (module.side, module.reference) = (Side::Back, "U1".into());
    scene.footprint(module);
    // On the back of the board, the area moves to the front.
    scene.track("B.Cu", [36.0, 30.0], [38.0, 30.0]);
    assert_eq!(problems(&scene), []);
    scene.track("F.Cu", [36.0, 30.0], [38.0, 30.0]);
    let expected = "the track of SDA lies in the keep-out area of U1, where no tracks are allowed";
    assert_eq!(texts(&problems(&scene)), [expected]);
}

#[test]
fn a_component_may_lie_in_its_own_keep_out_area() {
    let mut module = component([30.0, 30.0]);
    let mut own = (*module.footprint).clone();
    own.keepouts.push(Keepout {
        layers: layers(&["F.Cu"]),
        outline: points(&rectangle([-5.0, -5.0], [5.0, 5.0])),
        forbids: Forbidden { components: true, ..NOTHING },
    });
    module.footprint = own.into();
    let mut scene = board();
    scene.footprint(module);
    assert_eq!(problems(&scene), []);
    scene.footprint(PlacedFootprint { reference: "C1".into(), ..component([34.0, 30.0]) });
    let expected = "C1 lies in the keep-out area of X1, where no components are allowed";
    assert_eq!(texts(&problems(&scene)), [expected]);
}

#[test]
fn a_pad_with_corners_may_reach_up_to_an_area() {
    let count = |deeper: f64| {
        let mut scene = board();
        keepout(&mut scene, &["F.Cu"], Forbidden { pads: true, ..NOTHING });
        scene.pad(surface_pad(PadShape::Rectangle { size: size(1.0, 1.0) }), [19.5 + deeper, 30.0], Side::Front);
        problems(&scene).len()
    };
    assert_eq!([0.0, 0.001, 0.002].map(count), [0, 0, 1]);
}

#[test]
fn a_bare_hole_counts_as_a_pad() {
    let mut scene = board();
    keepout(&mut scene, &["F.Cu"], Forbidden { pads: true, ..NOTHING });
    let hole = bare_hole(&mut scene, [30.0, 30.0]);
    let found = problems(&scene);
    assert_eq!(texts(&found), ["pad 1 of X1 lies in the keep-out area Antenna, where no pads are allowed"]);
    assert_eq!((found[0].items[0], found[0].at), (hole, at(30.0, 30.0)));
}
