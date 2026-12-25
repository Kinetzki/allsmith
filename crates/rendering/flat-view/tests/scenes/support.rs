//! Looks at scenes.

pub mod boards;
pub mod pages;
pub mod sheets;

use std::collections::BTreeMap;

use allsmith_electronics_model::{Angle, Bounds, Patch, Point, TextPlace, TextStyle};
use allsmith_flat_scene::{FlatScene, Piece};

pub fn mm(x: f64, y: f64) -> Point {
    Point::try_from([x, y]).unwrap()
}

pub fn names(scene: &FlatScene) -> Vec<&str> {
    scene.pieces.iter().map(|piece| piece.name.as_str()).collect()
}

pub fn piece<'a>(scene: &'a FlatScene, name: &str) -> &'a Piece {
    let found = scene.pieces.iter().find(|piece| piece.name == name);
    found.unwrap_or_else(|| panic!("there is no {name:?} among {:?}", names(scene)))
}

pub fn items(piece: &Piece) -> Vec<&str> {
    piece.items.iter().map(String::as_str).collect()
}

/// How many strokes and triangles every item has in every piece. What has no item is counted for "".
pub fn counted(scene: &FlatScene) -> BTreeMap<(String, String), (usize, usize)> {
    let mut counts: BTreeMap<_, (usize, usize)> = BTreeMap::new();
    for piece in &scene.pieces {
        let key = |item: u32| (piece.name.clone(), piece.item(item).unwrap_or_default().to_owned());
        piece.stroke_items.iter().for_each(|[item]| counts.entry(key(*item)).or_default().0 += 1);
        piece.triangle_items.iter().for_each(|[item]| counts.entry(key(*item)).or_default().1 += 1);
    }
    counts
}

/// The strokes that belong to an item, or to none for "".
pub fn strokes(piece: &Piece, item: &str) -> Vec<[f64; 5]> {
    let of_item = |[index]: &[u32; 1]| piece.item(*index).unwrap_or_default() == item;
    let all = piece.strokes.iter().zip(&piece.stroke_items);
    all.filter(|(_, index)| of_item(index)).map(|(stroke, _)| stroke.map(f64::from)).collect()
}

/// The area of all triangles.
pub fn area(piece: &Piece) -> f64 {
    let corner = |index: u32| piece.corners[index as usize].map(f64::from);
    let areas = piece.triangles.iter().map(|triangle| {
        let [a, b, c] = triangle.map(corner);
        ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0
    });
    areas.sum()
}

/// Whether any triangle lies there.
pub fn covers(piece: &Piece, [x, y]: [f64; 2]) -> bool {
    piece.triangles.iter().any(|triangle| {
        let corners = triangle.map(|index| piece.corners[index as usize].map(f64::from));
        let sides = [[0, 1], [1, 2], [2, 0]].map(|[from, to]| {
            let ([x1, y1], [x2, y2]) = (corners[from], corners[to]);
            (x2 - x1) * (y - y1) - (y2 - y1) * (x - x1)
        });
        sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
    })
}

/// Compares numbers as they come out of a scene, which knows about seven digits.
#[track_caller]
pub fn assert_near<const N: usize>(found: &[[f64; N]], expected: &[[f64; N]]) {
    let is_near = |(a, b): (&[f64; N], &[f64; N])| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 2e-5);
    let are_near = found.len() == expected.len() && found.iter().zip(expected).all(is_near);
    assert!(are_near, "found {found:?}\nexpected {expected:?}");
}

/// The box around strokes: left, bottom, right and top.
pub fn around(strokes: &[[f64; 5]]) -> [f64; 4] {
    let places = strokes.iter().flat_map(|[x1, y1, x2, y2, width]| {
        let radius = width / 2.0;
        [[x1 - radius, y1 - radius, x1 + radius, y1 + radius], [x2 - radius, y2 - radius, x2 + radius, y2 + radius]]
    });
    let wider = |a: [f64; 4], b: [f64; 4]| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])];
    places.reduce(wider).expect("there are strokes")
}

/// Compares what is written and at which angle, wherever it stands.
#[track_caller]
pub fn assert_reads(drawn: &[[f64; 5]], text: &str, angle: Angle, style: TextStyle) {
    let [left, bottom, ..] = around(drawn);
    let moved = drawn.iter().map(|[x1, y1, x2, y2, pen]| [x1 - left, y1 - bottom, x2 - left, y2 - bottom, *pen]);
    let expected = TextPlace { at: Point::ORIGIN, angle, style, hidden: false }.patches(text);
    let corner = Bounds::around(&expected).expect("something is written").min;
    let stroke = |patch: &Patch| {
        let ends = [patch.core[0], patch.core[patch.core.len() - 1]].map(|end| (end - corner).mm());
        [ends[0][0], ends[0][1], ends[1][0], ends[1][1], patch.radius as f64 * 2e-6]
    };
    assert_near(&moved.collect::<Vec<_>>(), &expected.iter().map(stroke).collect::<Vec<_>>());
}
