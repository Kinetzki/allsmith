use std::{f64::consts::PI, sync::Arc};

use allsmith_electronics_model::{testing::via, *};
use allsmith_electronics_state::BoardItem;
use allsmith_flat_view::board;

use crate::support::{
    area, assert_near,
    boards::{empty_state, layers, pad_item, showing, with_pad},
    items, mm, names, piece, strokes,
};

#[test]
fn openings_are_as_large_as_their_margins_say() {
    let um = Length::from_um;
    let ratio = |factor: f64| Ratio::try_from(factor).unwrap();
    let round_corners = |radius: f64| PI * radius * radius;
    // The pad is 2 mm wide and 1 mm high, so it has 2 mm² and an edge of 6 mm.
    let cases: [(&str, &str, Openings, PadRules, f64); 9] = [
        ("as the pad", "F.Mask", Openings::default(), PadRules::default(), 2.0),
        ("as the pad", "F.Paste", Openings::default(), PadRules::default(), 2.0),
        (
            "larger, with round corners",
            "F.Mask",
            Openings { mask_margin: um(100), ..Openings::default() },
            PadRules::default(),
            2.0 + 0.6 + round_corners(0.1),
        ),
        (
            "the pad's own margin counts",
            "F.Mask",
            Openings { mask_margin: um(100), ..Openings::default() },
            PadRules { mask_margin: Some(um(-100)), ..PadRules::default() },
            1.8 * 0.8,
        ),
        (
            "less paste",
            "F.Paste",
            Openings { paste_margin: um(-100), ..Openings::default() },
            PadRules::default(),
            1.8 * 0.8,
        ),
        (
            "less by a part of the size",
            "F.Paste",
            Openings { paste_ratio: ratio(-0.1), ..Openings::default() },
            PadRules::default(),
            1.6 * 0.8,
        ),
        (
            "both",
            "F.Paste",
            Openings { paste_margin: um(-50), ..Openings::default() },
            PadRules { paste_ratio: Some(ratio(-0.1)), ..PadRules::default() },
            1.5 * 0.7,
        ),
        (
            "margins of paste leave the mask alone",
            "F.Mask",
            Openings { paste_margin: um(-100), paste_ratio: ratio(-0.1), ..Openings::default() },
            PadRules::default(),
            2.0,
        ),
        (
            "nothing left",
            "F.Paste",
            Openings { paste_margin: um(-500), ..Openings::default() },
            PadRules::default(),
            0.0,
        ),
    ];
    for (name, layer, openings, rules, expected) in cases {
        let mut state = with_pad(|pad| pad.rules = rules);
        Arc::make_mut(&mut state.board).openings = openings;
        let scene = board(&state, &showing(&[layer]));
        let found = scene.pieces.first().map_or(0.0, |piece| area(piece));
        assert!((found - expected).abs() < 1.5e-3, "{name} on {layer}: {found} mm² instead of {expected}");
    }
}

#[test]
fn openings_lie_where_their_pads_lie() {
    let um = Length::from_um;
    // The copper is 2 mm wide and 1 mm high, 0.5 mm away from the middle of the pad at (10, 10). A tenth of each size
    // is taken away on every side.
    let cases = [
        ("as drawn", Side::Front, 0, 0, [9.7, 9.6, 11.3, 10.4]),
        ("a turned pad", Side::Front, 0, 90, [9.6, 9.7, 10.4, 11.3]),
        ("a turned footprint", Side::Front, 90, 0, [9.6, 9.7, 10.4, 11.3]),
        // On the back, y is mirrored before the turn, so x and y change places.
        ("on the back", Side::Back, 90, 0, [9.6, 9.7, 10.4, 11.3]),
        ("a turned pad on the back", Side::Back, 90, 90, [9.7, 9.6, 11.3, 10.4]),
    ];
    for (name, side, of_footprint, of_pad, [left, bottom, right, top]) in cases {
        let mut state = with_pad(|pad| {
            pad.angle = Angle::from_degrees(of_pad);
            pad.offset = Point::nm(um(500).nm(), 0);
        });
        let placed = Arc::make_mut(&mut state.footprints[0]);
        (placed.side, placed.angle) = (side, Angle::from_degrees(of_footprint));
        let ratio = Ratio::try_from(-0.1).unwrap();
        Arc::make_mut(&mut state.board).openings = Openings { paste_ratio: ratio, ..Openings::default() };
        let scene = board(&state, &showing(&["*.Paste"]));
        let layer = if side == Side::Front { "F.Paste/openings" } else { "B.Paste/openings" };
        let mut corners: Vec<[f64; 2]> =
            piece(&scene, layer).corners.iter().map(|corner| corner.map(f64::from)).collect();
        corners.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        println!("{name}");
        assert_near(&corners, &[[left, bottom], [left, top], [right, bottom], [right, top]]);
    }
}

/// Shrinking it would take what lies on its edge apart, and what is shown would then be less than what is made.
#[test]
fn a_pad_with_an_own_shape_grows_but_is_never_drawn_narrower() {
    let um = Length::from_um;
    let drawing = PadDrawing {
        shape: Shape::Rectangle { from: mm(0.0, 0.0), to: mm(3.0, 0.5) },
        width: Length::ZERO,
        filled: true,
    };
    let shape = PadShape::Custom { base: PadBase::Rectangle, size: Size::square(um(1000)), drawings: vec![drawing] };
    // The base has 1 mm², and the drawing adds 2.5 mm by 0.5 mm.
    let whole = 1.0 + 2.5 * 0.5;
    // Its edge is 9 mm long. At the corners a little less is added than their squares.
    for (margin, least, most) in [(0, whole, whole), (-100, whole, whole), (100, whole + 0.9, whole + 0.96)] {
        let mut state = with_pad(|pad| pad.shape = shape.clone());
        Arc::make_mut(&mut state.board).openings = Openings { mask_margin: um(margin), ..Openings::default() };
        let scene = board(&state, &showing(&["F.Mask"]));
        let found = area(&scene.pieces[0]);
        assert!(found > least - 1e-3 && found < most + 1e-3, "{margin}: {found} mm²");
    }
}

#[test]
fn round_openings_stay_round() {
    let um = Length::from_um;
    let mut state = with_pad(|pad| pad.shape = PadShape::Circle { diameter: um(1000) });
    let openings = Openings { mask_margin: um(100), paste_margin: um(-100), ..Openings::default() };
    Arc::make_mut(&mut state.board).openings = openings;
    let scene = board(&state, &showing(&["F.Mask", "F.Paste"]));
    let item = pad_item(&state);
    assert_near(&strokes(piece(&scene, "F.Mask/openings"), &item), &[[10.0, 10.0, 10.0, 10.0, 1.2]]);
    assert_near(&strokes(piece(&scene, "F.Paste/openings"), &item), &[[10.0, 10.0, 10.0, 10.0, 0.8]]);
}

#[test]
fn a_pad_without_copper_layers_is_itself_the_opening() {
    let mut state = with_pad(|pad| pad.layers = layers(&["F.Paste"]));
    let openings = Openings { paste_margin: Length::from_um(-100), ..Openings::default() };
    Arc::make_mut(&mut state.board).openings = openings;
    let scene = board(&state, &showing(&["F.Cu", "F.Paste"]));
    assert_eq!(names(&scene), ["F.Paste/openings"]);
    assert!((area(&scene.pieces[0]) - 2.0).abs() < 1e-3);
}

#[test]
fn vias_without_a_cover_open_the_mask() {
    let mut state = empty_state();
    let inner = CopperLayer::inner(1).unwrap();
    let through = via("SDA", mm(10.0, 5.0));
    let blind = Arc::new(Via { to: inner, ..Via::clone(&via("SDA", mm(20.0, 5.0))) });
    let board_model = Arc::make_mut(&mut state.board);
    board_model.vias = vec![through.clone(), blind.clone()];
    let item = |via: &Via| BoardItem::Via(via.id).to_string();
    let view = showing(&["*.Mask"]);
    assert!(names(&board(&state, &view)).is_empty(), "covered unless the board says otherwise");

    let openings = Openings { covers_vias: [false, false], mask_margin: Length::from_um(50), ..Openings::default() };
    Arc::make_mut(&mut state.board).openings = openings;
    let scene = board(&state, &view);
    let front = piece(&scene, "F.Mask/openings");
    assert_near(&strokes(front, &item(&through)), &[[10.0, 5.0, 10.0, 5.0, 0.7]]);
    assert_near(&strokes(front, &item(&blind)), &[[20.0, 5.0, 20.0, 5.0, 0.7]]);
    assert_eq!(items(piece(&scene, "B.Mask/openings")), [item(&through)], "the other one does not reach the back");
}
