use std::{f64::consts::PI, sync::Arc};

use allsmith_electronics_model::{testing::via, *};
use allsmith_electronics_state::BoardItem;
use allsmith_flat_view::board;

use crate::support::{
    area, assert_near,
    boards::{empty_state, lay, layers, pad_item, showing, with_footprints, with_pad},
    items, mm, names, piece, strokes,
};

#[test]
fn holes_look_as_in_kicad() {
    let mut state = with_footprints([lay(testing::header("Pins_1x02"), mm(20.0, 15.0))]);
    let slot = Size::new(Length::from_um(1000), Length::from_um(2000));
    let mut footprint = Footprint::clone(&state.footprints[0].footprint);
    footprint.pads[1].hole = Some(slot);
    let mount = PadShape::Circle { diameter: Length::from_um(4000) };
    let bare = Pad {
        kind: PadKind::Hole,
        at: mm(5.0, 0.0),
        shape: mount,
        hole: Some(Size::square(Length::from_um(3200))),
        ..footprint.pads[0].clone()
    };
    footprint.pads.push(bare);
    Arc::make_mut(&mut state.footprints[0]).footprint = Arc::new(footprint);
    Arc::make_mut(&mut state.board).vias = vec![via("SDA", mm(10.0, 5.0))];

    let owner = state.footprints[0].owner;
    let [round, long, bare] = [0, 1, 2].map(|index| BoardItem::Pad { owner, index }.to_string());
    let expected = [
        ("holes/unplated", [26, 196, 210, 255], vec![(bare.as_str(), [25.0, 15.0, 25.0, 15.0, 3.2])]),
        (
            "holes/pad walls",
            [227, 183, 46, 255],
            vec![(round.as_str(), [20.0, 16.27, 20.0, 16.27, 1.06]), (long.as_str(), [20.0, 13.23, 20.0, 14.23, 1.06])],
        ),
        (
            "holes/pads",
            [0, 16, 35, 255],
            vec![(round.as_str(), [20.0, 16.27, 20.0, 16.27, 1.0]), (long.as_str(), [20.0, 13.23, 20.0, 14.23, 1.0])],
        ),
        ("holes/via walls", [236, 236, 236, 255], vec![("", [10.0, 5.0, 10.0, 5.0, 0.36])]),
        ("holes/vias", [227, 183, 46, 255], vec![("", [10.0, 5.0, 10.0, 5.0, 0.3])]),
    ];
    for shown in ["F.Cu", "In2.Cu", "B.Cu"] {
        let scene = board(&state, &showing(&[shown]));
        let holes: Vec<_> = scene.pieces.iter().filter(|piece| piece.name.starts_with("holes")).collect();
        assert_eq!(
            holes.iter().map(|piece| piece.name.as_str()).collect::<Vec<_>>(),
            expected.clone().map(|(name, ..)| name)
        );
        for (piece, (name, color, drawn)) in holes.iter().zip(&expected) {
            assert_eq!((&piece.color, piece.strokes.len()), (color, drawn.len()), "{name} on {shown}");
            for (item, hole) in drawn {
                assert_near(&strokes(piece, item), &[*hole]);
            }
        }
        // What a click on the hole of a via finds lies beneath it, all over.
        let copper = piece(&scene, &format!("{shown}/vias"));
        assert_near(
            &strokes(copper, &BoardItem::Via(state.board.vias[0].id).to_string()),
            &[[10.0, 5.0, 10.0, 5.0, 0.6]],
        );
        assert_eq!(items(piece(&scene, &format!("{shown}/pads"))).len(), 3);
    }
    assert_eq!(names(&board(&state, &showing(&["F.SilkS", "F.Mask"]))), ["F.SilkS/texts", "F.Mask/openings"]);
}

#[test]
fn t_fab_07_a_layer_without_the_ring_of_a_via_shows_its_hole() {
    let mut state = empty_state();
    Arc::make_mut(&mut state.board).vias = vec![via("SDA", mm(10.0, 5.0))];
    let id = state.board.vias[0].id;
    state.bare_vias = [(id, layers(&["In1.Cu"]))].into();
    for (shown, width) in [("F.Cu", 0.6), ("In1.Cu", 0.3), ("In2.Cu", 0.6)] {
        let scene = board(&state, &showing(&[shown]));
        // Below the hole lies what a click on it finds.
        let copper = piece(&scene, &format!("{shown}/vias"));
        assert_near(&strokes(copper, &BoardItem::Via(id).to_string()), &[[10.0, 5.0, 10.0, 5.0, width]]);
        assert_near(&strokes(piece(&scene, "holes/vias"), ""), &[[10.0, 5.0, 10.0, 5.0, 0.3]]);
    }
}

#[test]
fn a_thin_ring_leaves_no_room_for_a_whole_wall() {
    let mut state = with_pad(|pad| {
        pad.kind = PadKind::Through;
        pad.shape = PadShape::Circle { diameter: Length::from_um(40) };
        pad.hole = Some(Size::square(Length::from_um(30)));
        pad.layers = LayerSet::ALL_COPPER;
    });
    let thin = Via { diameter: Length::from_um(320), ..Via::clone(&via("SDA", mm(5.0, 5.0))) };
    Arc::make_mut(&mut state.board).vias = vec![Arc::new(thin)];
    let scene = board(&state, &showing(&["F.Cu"]));
    assert_near(&strokes(piece(&scene, "holes/pad walls"), &pad_item(&state)), &[[10.0, 10.0, 10.0, 10.0, 0.07]]);
    assert_near(&strokes(piece(&scene, "holes/via walls"), ""), &[[5.0, 5.0, 5.0, 5.0, 0.32]]);
}

#[test]
fn a_hole_belongs_to_its_pad_with_and_without_copper() {
    let hole = |diameter: i64, hole: i64| {
        with_pad(move |pad| {
            pad.kind = PadKind::Hole;
            pad.shape = PadShape::Circle { diameter: Length::from_um(diameter) };
            pad.hole = Some(Size::square(Length::from_um(hole)));
            pad.layers = layers(&["*.Cu", "*.Mask"]);
        })
    };
    let state = hole(3200, 3200);
    let scene = board(&state, &showing(&["F.Cu", "F.Mask"]));
    assert_eq!(names(&scene), ["F.Mask/openings", "holes/unplated"]);
    assert_near(&strokes(piece(&scene, "holes/unplated"), &pad_item(&state)), &[[10.0, 10.0, 10.0, 10.0, 3.2]]);

    let state = hole(5000, 3200);
    let scene = board(&state, &showing(&["F.Cu"]));
    assert_eq!(names(&scene), ["F.Cu/pads", "holes/unplated"]);
    assert_eq!(items(piece(&scene, "holes/unplated")), [pad_item(&state)]);

    // The copper of this pad lies on another layer than the one that is shown.
    let state = with_pad(|pad| {
        pad.kind = PadKind::Through;
        pad.hole = Some(Size::square(Length::from_um(500)));
        pad.layers = layers(&["F&B.Cu"]);
    });
    let scene = board(&state, &showing(&["In1.Cu"]));
    assert_eq!(items(piece(&scene, "holes/pad walls")), [pad_item(&state)]);
}

#[test]
fn a_via_that_ends_inside_shows_the_colors_of_both_ends() {
    let mut state = empty_state();
    let inner = CopperLayer::inner(1).unwrap();
    let blind = Via { from: inner, to: CopperLayer::FRONT, ..Via::clone(&via("SDA", mm(10.0, 5.0))) };
    Arc::make_mut(&mut state.board).vias = vec![Arc::new(blind)];
    let scene = board(&state, &showing(&["*.Cu"]));
    let expected = ["In1.Cu/vias", "F.Cu/vias", "holes/via walls", "holes/blind vias F.Cu", "holes/blind vias In1.Cu"];
    assert_eq!(names(&scene), expected);
    let half_disc = PI * 0.15 * 0.15 / 2.0;
    for (name, color, is_upper) in
        [("holes/blind vias F.Cu", [200, 52, 52, 255], true), ("holes/blind vias In1.Cu", [127, 200, 127, 255], false)]
    {
        let half = piece(&scene, name);
        assert_eq!((half.color, items(half)), (color, vec![]));
        assert!(half.corners.iter().all(|[_, y]| if is_upper { *y >= 5.0 } else { *y <= 5.0 }), "{name}");
        assert!(area(half) < half_disc && area(half) > 0.93 * half_disc, "{name}: {}", area(half));
    }
    assert!(names(&board(&state, &showing(&["B.Cu"]))).is_empty(), "it does not reach the back");
}
