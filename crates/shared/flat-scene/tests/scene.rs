use std::{collections::BTreeMap, sync::Arc};

use allsmith_flat_scene::{FlatScene, Mark, Pen, Piece, SceneUpdate, View};

const VIEW: View = View { min: [0.0, 0.0], max: [100.0, 80.0] };

fn piece(name: &str, width: f64) -> Arc<Piece> {
    let mut pen = Pen::new(name, [200, 52, 52, 255]);
    pen.item("track:1").stroke([0.0, 0.0], [10.0, 0.5], width);
    pen.item("pad:2").surface(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], [[0, 1, 2], [0, 2, 3]]);
    pen.item("track:1").stroke([10.0, 0.5], [20.0, 0.5], width);
    pen.no_item().stroke([5.0, 5.0], [5.0, 5.0], 1.0);
    pen.finish().expect("something was drawn")
}

fn scene(pieces: Vec<Arc<Piece>>) -> FlatScene {
    FlatScene { background: [0, 16, 35, 255], view: VIEW, pieces }
}

fn marks(scene: &FlatScene) -> BTreeMap<String, Mark> {
    scene.pieces.iter().map(|piece| (piece.name.clone(), piece.mark)).collect()
}

#[test]
fn every_stroke_and_triangle_knows_its_item() {
    let piece = piece("F.Cu/tracks", 0.2);
    assert_eq!(piece.items, ["track:1", "pad:2"]);
    assert_eq!(piece.stroke_items, [[0], [0], [Piece::NO_ITEM]]);
    assert_eq!(piece.triangle_items, [[1], [1]]);
    assert_eq!(piece.item(1), Some("pad:2"));
    assert_eq!(piece.item(Piece::NO_ITEM), None);
}

#[test]
fn a_second_surface_refers_to_its_own_corners() {
    let square = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]];
    let mut pen = Pen::new("pads", [0; 4]);
    pen.surface(&square, [[0, 1, 2]]).surface(&square, [[0, 1, 2]]);
    assert_eq!(pen.finish().unwrap().triangles, [[0, 1, 2], [3, 4, 5]]);
}

#[test]
fn nothing_drawn_is_no_piece() {
    let mut pen = Pen::new("empty", [0; 4]);
    pen.item("track:1");
    assert_eq!(pen.finish(), None);
}

#[test]
fn a_viewer_gets_only_the_pieces_it_lacks() {
    let before = scene(vec![piece("a", 0.2), piece("b", 0.2)]);
    let after = scene(vec![piece("b", 0.2), piece("a", 0.3), piece("c", 0.2)]);
    let update = after.update_for(&marks(&before));
    let sent: Vec<&str> = update.pieces.iter().map(|piece| piece.name.as_str()).collect();
    assert_eq!(sent, ["a", "c"]);
    let order: Vec<&str> = update.order.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(order, ["b", "a", "c"]);
    assert!(after.update_for(&marks(&after)).pieces.is_empty());
}

#[test]
fn an_update_survives_the_journey() {
    let update = SceneUpdate::from(scene(vec![piece("a", 0.2), piece("b", 0.0)]));
    assert_eq!(SceneUpdate::decode(&update.encode().unwrap()), Ok(update));
}

#[test]
fn damaged_bytes_are_refused_without_panicking() {
    let bytes = SceneUpdate::from(scene(vec![piece("a", 0.2)])).encode().unwrap();
    for length in 0..bytes.len() {
        assert!(SceneUpdate::decode(&bytes[..length]).is_err(), "length {length}");
    }
    assert!(SceneUpdate::decode(&[0xff; 64]).is_err());
    // An array that claims four billion entries.
    assert!(SceneUpdate::decode(&[0xdd, 0xff, 0xff, 0xff, 0xff]).is_err());
}

#[test]
fn a_mark_survives_as_text() {
    let mark = piece("a", 0.2).mark;
    assert_eq!(mark.to_string().parse(), Ok(mark));
    assert_eq!(mark.to_string().len(), 16);
    assert!("not a mark".parse::<Mark>().is_err());
}
