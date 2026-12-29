//! The right thing is seen at every place.

use std::{f64::consts::PI, sync::Arc};

use allsmith_board_surface::{colors, painted};
use allsmith_copper_geometry::testing::{layers, points, rectangle, size, surface_pad};
use allsmith_electronics_model::{AreaId, CopperLayer, Length, PadKind, PadShape, Region, Side};
use allsmith_electronics_state::{BoardState, FilledArea};
use allsmith_mesh_data::{IndexRange, Mesh};

use crate::support::{
    Place, ROUNDED, SIDES, add_pad, add_rectangle, add_text, colors_of, cut_out, index_of, paint, plate, scene, state,
};

#[track_caller]
fn assert_about(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < ROUNDED, "{actual} mm² instead of {expected}");
}

fn two_by_one() -> PadShape {
    PadShape::Rectangle { size: size(2.0, 1.0) }
}

#[test]
fn t_surface_01_each_place_looks_as_on_the_finished_board() {
    let mut scene = scene(2, [30.0, 20.0]);
    scene.track("F.Cu", [3.0, 3.0], [20.0, 3.0]);
    scene.track("B.Cu", [3.0, 5.0], [20.0, 5.0]);
    add_pad(&mut scene, surface_pad(two_by_one()), [8.0, 10.0], Side::Front);
    add_pad(&mut scene, surface_pad(two_by_one()), [20.0, 10.0], Side::Back);
    add_rectangle(&mut scene, "F.SilkS", [11.0, 15.0], [13.0, 17.0]);
    add_text(&mut scene, "B.SilkS", "Rev 2", [15.0, 16.0]);
    let [front, back] = paint(&state(scene));

    let (track, other_track) = ([10.0, 3.0], [10.0, 5.0]);
    let (pad, beside_pad) = ([8.0, 10.0], [9.1, 10.0]);
    let (other_pad, beside_other) = ([20.0, 10.0], [21.1, 10.0]);
    let printed = [12.0, 16.0];
    for (view, places) in [
        (
            &front,
            [
                (track, colors::GREEN_ON_COPPER),
                (pad, colors::BARE_COPPER),
                (beside_pad, colors::BOARD),
                (printed, colors::PRINTING),
                (other_track, colors::GREEN),
                (other_pad, colors::GREEN),
                (beside_other, colors::GREEN),
            ],
        ),
        (
            &back,
            [
                (other_track, colors::GREEN_ON_COPPER),
                (other_pad, colors::BARE_COPPER),
                (beside_other, colors::BOARD),
                (track, colors::GREEN),
                (pad, colors::GREEN),
                (beside_pad, colors::GREEN),
                ([25.0, 2.0], colors::GREEN),
            ],
        ),
    ] {
        for (place, color) in places {
            assert_eq!(view.seen(place), Some(color), "{place:?}");
        }
    }
    assert!(back.area(colors::PRINTING, [10.0, 14.0], [20.0, 18.0]) > 0.5, "the text is there");
    assert_eq!(front.area(colors::PRINTING, [14.0, 0.0], [30.0, 20.0]), 0.0, "it is on the other side");
}

#[test]
fn t_surface_01_an_empty_board_is_green() {
    for view in paint(&state(scene(2, [30.0, 20.0]))) {
        assert!(view.surfaces.iter().all(|surface| surface.color == colors::GREEN));
        assert_about(view.area(colors::GREEN, [0.0, 0.0], [30.0, 20.0]), 600.0);
    }
}

#[test]
fn t_surface_02_what_lies_over_each_other_is_seen_once() {
    let mut scene = scene(2, [60.0, 40.0]);
    scene.board.openings.mask_margin = Length::ZERO;
    add_pad(&mut scene, surface_pad(two_by_one()), [5.0, 5.0], Side::Front);
    scene.track("F.Cu", [5.0, 5.0], [10.0, 5.0]);
    add_text(&mut scene, "F.SilkS", "Rev 2", [20.0, 5.0]);
    add_text(&mut scene, "F.SilkS", "Rev 2", [20.0, 5.0]);
    add_text(&mut scene, "F.SilkS", "Rev 2", [20.0, 15.0]);
    add_rectangle(&mut scene, "F.SilkS", [28.0, 4.5], [32.0, 5.5]);
    add_rectangle(&mut scene, "F.SilkS", [29.5, 3.0], [30.5, 7.0]);
    add_pad(&mut scene, surface_pad(two_by_one()), [40.0, 5.0], Side::Front);
    add_rectangle(&mut scene, "F.SilkS", [38.0, 4.5], [42.0, 5.5]);
    add_rectangle(&mut scene, "F.Mask", [48.5, 4.0], [51.5, 6.0]);
    scene.track("F.Cu", [11.0, 21.0], [19.0, 21.0]);
    scene.track("F.Cu", [14.0, 25.0], [16.0, 25.0]);
    let mut hole = points(&rectangle([12.0, 22.0], [18.0, 28.0]));
    hole.reverse();
    let area = FilledArea {
        area: AreaId::new(),
        layer: CopperLayer::FRONT,
        net: None,
        pieces: vec![Region { outline: points(&rectangle([10.0, 20.0], [20.0, 30.0])), holes: vec![hole] }],
        islands: Vec::new(),
        mark: 0,
    };
    let state = BoardState { areas: vec![Arc::new(area)], ..state(scene) };
    let [front, back] = paint(&state);

    let whole: [Place; 2] = [[0.0, 0.0], [60.0, 40.0]];
    let half_disc = PI * 0.1 * 0.1 / 2.0;
    for (what, color, [from, to], expected) in [
        ("a pad", colors::BARE_COPPER, [[3.0, 3.0], [12.0, 7.0]], 2.0),
        ("the track that ends in it", colors::GREEN_ON_COPPER, [[3.0, 3.0], [12.0, 7.0]], 4.0 * 0.2 + half_disc),
        ("a printed cross", colors::PRINTING, [[27.0, 2.0], [33.0, 8.0]], 7.0),
        ("a pad below printing", colors::BARE_COPPER, [[37.0, 3.0], [43.0, 7.0]], 2.0),
        ("the printing, which ends there", colors::PRINTING, [[37.0, 3.0], [43.0, 7.0]], 2.0),
        ("an opening without copper", colors::BOARD, whole, 6.0),
        (
            "an area with two tracks",
            colors::GREEN_ON_COPPER,
            [[9.0, 19.0], [21.0, 31.0]],
            64.0 + 2.0 * 0.2 + 2.0 * half_disc,
        ),
        ("the green below all", colors::GREEN, whole, 2_400.0),
    ] {
        let actual = front.area(color, from, to);
        assert!((actual - expected).abs() < ROUNDED, "{what}: {actual} mm² instead of {expected}");
    }
    let of_texts = [5.0, 15.0].map(|y| front.area(colors::PRINTING, [15.0, y - 3.0], [25.0, y + 3.0]));
    assert!(of_texts[1] > 0.5, "the text is there");
    assert_about(of_texts[0], of_texts[1]);
    assert!(back.surfaces.iter().all(|surface| surface.color == colors::GREEN), "nothing is on the other side");
}

#[test]
fn t_surface_04_everything_but_the_paint_stays_as_it_is() {
    for thickness in [400, 1_600] {
        let mut scene = scene(2, [40.0, 30.0]);
        scene.board.thickness = Length::from_um(thickness);
        cut_out(&mut scene, [15.0, 10.0], [20.0, 15.0]);
        for side in SIDES {
            let mut slot = surface_pad(PadShape::Oval { size: size(3.0, 1.6) });
            slot.kind = PadKind::Through;
            slot.hole = Some(size(2.0, 0.6));
            slot.layers = layers(&["*.Cu", "*.Mask"]);
            add_pad(&mut scene, slot, if side == Side::Front { [30.0, 5.0] } else { [30.0, 20.0] }, side);
        }
        scene.track("F.Cu", [2.0, 12.0], [38.0, 12.0]);
        scene.track("B.Cu", [2.0, 12.0], [38.0, 12.0]);
        add_text(&mut scene, "F.SilkS", "Rev 2", [8.0, 20.0]);
        add_text(&mut scene, "B.SilkS", "Rev 2", [8.0, 20.0]);
        let state = state(scene);
        let plain = plate(&state);
        let shape = painted(&plain, &state);
        paint(&state);

        let (before, after) = (plain.mesh(), shape.mesh());
        assert_eq!((&before.edges, &before.edge_positions), (&after.edges, &after.edge_positions));
        assert_eq!(before.faces.len(), after.faces.len());
        let colors = colors_of(&shape);
        assert_eq!(colors.len() * 3, after.indices.len());
        let corners = |mesh: &Mesh, face: usize| -> Vec<[[f32; 3]; 2]> {
            let IndexRange { start, count } = mesh.faces[face];
            let range = start as usize..(start + count) as usize;
            let parts = |floats: &[f32], corner: u32| floats.as_chunks::<3>().0[corner as usize];
            let corners = mesh.indices[range].iter();
            corners.map(|corner| [parts(&mesh.positions, *corner), parts(&mesh.normals, *corner)]).collect()
        };
        let mut next = 0;
        for (index, face) in after.faces.iter().enumerate() {
            assert_eq!(face.start, next, "the faces follow each other");
            next += face.count;
            if index > 1 {
                assert_eq!(corners(before, index), corners(after, index), "face {index}");
                let of_face = |mesh: &Mesh, colors: &[[u8; 3]]| -> Vec<[u8; 3]> {
                    let IndexRange { start, count } = mesh.faces[index];
                    colors[start as usize / 3..(start + count) as usize / 3].to_vec()
                };
                assert_eq!(of_face(before, &colors_of(&plain)), of_face(after, &colors), "face {index}");
            }
        }
        for side in SIDES {
            let (up, height) = match side {
                Side::Front => (1.0, thickness as f32 / 1e3),
                Side::Back => (-1.0, 0.0),
            };
            let painted = corners(after, index_of(side));
            assert!(painted.len() > corners(before, index_of(side)).len(), "there is paint");
            for [[_, _, z], normal] in &painted {
                assert_eq!(*normal, [0.0, 0.0, up]);
                let depth = (height - z) * up;
                assert!((-1e-6..=0.020_001).contains(&depth), "{depth} mm below the face");
            }
            for [[a, _], [b, _], [c, _]] in painted.as_chunks::<3>().0 {
                let turn = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                assert!(turn * up > -1e-6, "a triangle faces inwards");
            }
        }
    }
}
