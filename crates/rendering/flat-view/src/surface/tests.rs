use std::sync::Arc;

use allsmith_electronics_model::{Bounds, Patch, Point, Region};
use allsmith_flat_scene::{Pen, Piece};

use super::*;

/// Millimetres.
fn ring(corners: &[[i64; 2]]) -> Vec<Point> {
    corners.iter().map(|[x, y]| Point::um(x * 1000, y * 1000)).collect()
}

fn square(from: i64, to: i64) -> Vec<Point> {
    ring(&[[from, from], [to, from], [to, to], [from, to]])
}

fn covered(patches: &[Patch]) -> Arc<Piece> {
    let mut pen = Pen::new("test", [0, 0, 0, 255]);
    cover(&mut pen, patches);
    pen.finish().expect("something is drawn")
}

fn covered_once(parts: &[(&str, Vec<Patch>)]) -> Option<Arc<Piece>> {
    let mut pen = Pen::new("test", [0, 0, 0, 100]);
    let parts: Vec<_> = parts.iter().map(|(item, patches)| (Some(*item), patches.clone())).collect();
    cover_once(&mut pen, &parts);
    pen.finish()
}

fn area(piece: &Piece) -> f64 {
    let corner = |index: u32| piece.corners[index as usize].map(f64::from);
    let areas = piece.triangles.iter().map(|triangle| {
        let [a, b, c] = triangle.map(corner);
        ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0
    });
    areas.sum()
}

/// The items of all triangles and strokes that cover a place.
fn found_at(piece: &Piece, place: [f64; 2]) -> Vec<Option<&str>> {
    let corner = |index: u32| piece.corners[index as usize].map(f64::from);
    let triangles = piece.triangles.iter().zip(&piece.triangle_items).filter(|(triangle, _)| {
        let [a, b, c] = triangle.map(corner);
        let side = |from: [f64; 2], to: [f64; 2]| {
            (to[0] - from[0]) * (place[1] - from[1]) - (to[1] - from[1]) * (place[0] - from[0]) > 0.0
        };
        let sides = [side(a, b), side(b, c), side(c, a)];
        sides == [true; 3] || sides == [false; 3]
    });
    let strokes = piece.strokes.iter().zip(&piece.stroke_items).filter(|(stroke, _)| {
        let [x1, y1, x2, y2, width] = stroke.map(f64::from);
        let (dx, dy) = (x2 - x1, y2 - y1);
        let length = (dx * dx + dy * dy).max(1e-12);
        let along = (((place[0] - x1) * dx + (place[1] - y1) * dy) / length).clamp(0.0, 1.0);
        (x1 + along * dx - place[0]).hypot(y1 + along * dy - place[1]) < width / 2.0
    });
    triangles.map(|(_, [item])| piece.item(*item)).chain(strokes.map(|(_, [item])| piece.item(*item))).collect()
}

/// How often a ring goes around a place.
fn winding(ring: &[Point], [x, y]: [f64; 2]) -> i32 {
    let next = ring.iter().cycle().skip(1);
    let sides = ring.iter().zip(next).map(|(from, to)| {
        let ([x1, y1], [x2, y2]) = (from.mm(), to.mm());
        let is_right = || x1 + (y - y1) / (y2 - y1) * (x2 - x1) > x;
        match (y1 <= y, y2 <= y) {
            (true, false) if is_right() => 1,
            (false, true) if is_right() => -1,
            _ => 0,
        }
    });
    sides.sum()
}

/// Always the same numbers, so that a failure can be repeated.
struct Dice(u64);

impl Dice {
    fn below(&mut self, limit: u64) -> i64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % limit) as i64
    }

    fn ring(&mut self, corners: u64, size: u64) -> Vec<Point> {
        (0..corners).map(|_| Point::um(self.below(size) * 1000, self.below(size) * 1000)).collect()
    }
}

#[test]
fn surfaces_have_the_area_of_their_outline() {
    let pentagram: Vec<Point> = (0..5)
        .map(|step| {
            let (sin, cos) = (f64::from(step) * 0.8 * std::f64::consts::PI).sin_cos();
            Point::nm((cos * 1e7).round() as i64, (sin * 1e7).round() as i64)
        })
        .collect();
    let teeth = (0..50).flat_map(|tooth| [[2 * tooth, 0], [2 * tooth + 1, 10]]);
    let comb = ring(&teeth.chain([[100, 0], [100, -1], [0, -1]]).collect::<Vec<_>>());
    let cases = [
        ("a square", square(0, 10), 100.0),
        ("clockwise", ring(&[[0, 0], [0, 4], [3, 0]]), 6.0),
        ("an angle", ring(&[[0, 0], [2, 0], [2, 1], [1, 1], [1, 2], [0, 2]]), 3.0),
        ("a bow tie", ring(&[[0, 0], [4, 4], [4, 0], [0, 4]]), 8.0),
        // The star of radius 10, with its middle: five times radius² · sin 36° · sin 18° / sin 126°.
        ("a star", pentagram, 5.0 * 100.0 * 0.587_785_252 * 0.309_016_994 / 0.809_016_994),
        ("a comb", comb, 100.0 + 50.0 * 10.0),
        (
            "a hole with a way to it",
            [square(0, 10), ring(&[[0, 0], [2, 2], [2, 8], [8, 8], [8, 2], [2, 2]])].concat(),
            64.0,
        ),
        ("once around twice", [square(0, 10), square(0, 10)].concat(), 100.0),
        ("a spike", ring(&[[0, 0], [10, 0], [15, 0], [10, 0], [10, 10], [0, 10]]), 100.0),
    ];
    for (name, outline, expected) in cases {
        let piece = covered(&[Patch::polygon(outline)]);
        assert!((area(&piece) - expected).abs() < 1e-3, "{name}: {} instead of {expected}", area(&piece));
    }
}

#[test]
fn a_convex_surface_takes_as_few_triangles_as_possible() {
    let piece = covered(&[Patch::polygon(square(0, 10))]);
    assert_eq!((piece.corners.len(), piece.triangles.len(), piece.strokes.len()), (4, 2, 0));
}

#[test]
fn rounded_surfaces_get_strokes_along_their_edge() {
    let piece = covered(&[Patch { core: square(0, 10), radius: 500_000 }]);
    let strokes = [[0, 0, 10, 0, 1], [10, 0, 10, 10, 1], [10, 10, 0, 10, 1], [0, 10, 0, 0, 1]];
    assert_eq!(piece.strokes, strokes.map(|stroke| stroke.map(|value| value as f32)));
    assert_eq!(area(&piece), 100.0);
}

#[test]
fn outlines_without_an_inside_draw_nothing() {
    let point = Point::um(3000, 4000);
    let level = ring(&[[0, 0], [10, 0], [5, 0]]);
    for core in [vec![], vec![point; 4], level, ring(&[[0, 0], [3, 4], [6, 8], [3, 4]])] {
        let mut pen = Pen::new("test", [0, 0, 0, 255]);
        cover(&mut pen, &[Patch::polygon(core.clone())]);
        assert_eq!(pen.finish(), None, "{core:?}");
        assert_eq!(covered_once(&[("a", vec![Patch::polygon(core.clone())])]), None, "{core:?}");
    }
}

#[test]
fn tangled_rings_are_filled_where_they_go_around_something() {
    let mut dice = Dice(7);
    for round in 0..400 {
        let count = 1 + dice.below(3) as usize;
        let rings: Vec<Vec<Point>> = (0..count)
            .map(|_| {
                let corners = 3 + dice.below(9) as u64;
                dice.ring(corners, 8)
            })
            .collect();
        let slices = cut::slices(&rings).expect("these are not too tangled");
        let mut pen = Pen::new("test", [0, 0, 0, 255]);
        for slice in &slices {
            pen.item(slice.ring).surface(&slice.corners, slice.triangles());
        }
        let piece = pen.finish();
        for x in 0..8 {
            for y in 0..8 {
                let place = [f64::from(x) + 0.371_3, f64::from(y) + 0.618_7];
                let expected = rings.iter().position(|ring| winding(ring, place) != 0).map(|ring| ring.to_string());
                let found = piece.as_ref().map_or(Vec::new(), |piece| found_at(piece, place));
                let expected: Vec<Option<&str>> = expected.iter().map(|ring| Some(ring.as_str())).collect();
                assert_eq!(found, expected, "round {round} at {place:?}: {rings:?}");
            }
        }
    }
}

/// Those of the filler never cross, but nothing else may do harm either.
#[test]
fn a_region_of_tangled_rings_is_covered_once_where_they_go_around_something() {
    let mut dice = Dice(11);
    for round in 0..400 {
        let mut ring = || {
            let corners = dice.below(12) as u64;
            dice.ring(corners, 8)
        };
        let region = Region { outline: ring(), holes: vec![ring(), ring()] };
        let mut pen = Pen::new("test", [0, 0, 0, 100]);
        cover_region(&mut pen, &region);
        let piece = pen.finish();
        for x in 0..8 {
            for y in 0..8 {
                let place = [f64::from(x) + 0.371_3, f64::from(y) + 0.618_7];
                let is_inside = region.rings().map(|ring| winding(ring, place)).sum::<i32>() != 0;
                let found = piece.as_ref().map_or(0, |piece| found_at(piece, place).len());
                assert_eq!(found, usize::from(is_inside), "round {round} at {place:?}: {region:?}");
            }
        }
    }
}

#[test]
#[ignore = "slow"]
fn translucent_patches_never_overlap() {
    let mm = |x: i64, y: i64| Point::um(x * 1000, y * 1000);
    let angle = ring(&[[20, 0], [26, 0], [26, 2], [22, 2], [22, 6], [20, 6]]);
    let parts = [
        ("disc", vec![Patch::disc(mm(4, 4), 3_000_000)]),
        ("bar", vec![Patch::line(mm(4, 4), mm(12, 4), 2_000_000)]),
        ("cross", vec![Patch::line(mm(10, 0), mm(10, 9), 1_000_000), Patch::line(mm(8, 6), mm(14, 6), 1_000_000)]),
        ("angle", vec![Patch { core: angle, radius: 700_000 }]),
        ("plate", vec![Patch { core: square(30, 36), radius: 1_000_000 }]),
        ("alone", vec![Patch::disc(mm(45, 4), 1_000_000)]),
    ];
    let piece = covered_once(&parts).unwrap();
    // Curves are drawn in straight pieces that stray by up to 0.005 mm, so places that near to an edge do not count.
    let grown = |by: i64| {
        parts.clone().map(|(name, mut patches)| {
            patches.iter_mut().for_each(|patch| patch.radius += by);
            (name, covered(&patches))
        })
    };
    let (smaller, larger) = (grown(-6_000), grown(6_000));
    for x in 0..250 {
        for y in 0..80 {
            let place = [f64::from(x) * 0.2 - 1.963, f64::from(y) * 0.2 - 2.037];
            let first_in = |drawn: &[(&'static str, Arc<Piece>)]| {
                drawn.iter().find(|(_, piece)| !found_at(piece, place).is_empty()).map(|(name, _)| *name)
            };
            let expected = first_in(&smaller);
            if expected == first_in(&larger) {
                assert_eq!(found_at(&piece, place), Vec::from_iter(expected.map(Some)), "{place:?}");
            }
        }
    }
}

#[test]
fn a_patch_alone_stays_a_simple_stroke() {
    let far = Patch::line(Point::um(0, 0), Point::um(5000, 0), 200_000);
    let thin = Patch::line(Point::um(1000, -1000), Point::um(1000, 1000), 0);
    let piece =
        covered_once(&[("a", vec![far]), ("b", vec![Patch::disc(Point::um(9000, 0), 300_000)]), ("c", vec![thin])]);
    let piece = piece.unwrap();
    assert!(piece.triangles.is_empty());
    let strokes = [[1.0, -1.0, 1.0, 1.0, 0.0], [0.0, 0.0, 5.0, 0.0, 0.2], [9.0, 0.0, 9.0, 0.0, 0.6]];
    assert_eq!(piece.strokes, strokes);
    assert_eq!(piece.stroke_items.iter().map(|[item]| piece.item(*item).unwrap()).collect::<String>(), "cab");
}

#[test]
#[ignore = "slow"]
fn an_outline_that_is_too_tangled_is_traced_instead_of_filled() {
    let outline = Dice(1).ring(20_000, 1_000);
    let piece = covered(&[Patch::polygon(outline.clone())]);
    assert_eq!((piece.triangles.len(), piece.strokes.len()), (0, outline.len()));
    assert!(piece.strokes.iter().all(|[.., width]| *width == 0.0));
    let piece = covered_once(&[("a", vec![Patch { core: outline, radius: 1000 }])]).unwrap();
    assert!(piece.triangles.is_empty());
}

#[test]
fn a_long_outline_that_makes_sense_is_filled() {
    let teeth = (0..25_000).flat_map(|tooth| [[2 * tooth, 0], [2 * tooth + 1, 10]]);
    let comb: Vec<[i64; 2]> = teeth.chain([[50_000, 0], [50_000, -1], [0, -1]]).collect();
    for corners in [comb.clone(), comb.iter().map(|[x, y]| [*y, *x]).collect()] {
        let corners = corners.iter().map(|[x, y]| Point::um(x * 10, y * 10)).collect();
        let piece = covered(&[Patch::polygon(corners)]);
        assert!((area(&piece) - 0.01 * 0.01 * 300_000.0).abs() < 0.1, "{}", area(&piece));
    }
}

#[test]
fn only_what_may_overlap_forms_a_group() {
    let boxes = [square(0, 10), square(20, 30), square(9, 21), square(30, 40), square(50, 60)];
    let boxes = boxes.map(|corners| Bounds::of(corners).unwrap());
    assert_eq!(groups::overlapping(&boxes), [vec![0, 1, 2], vec![3], vec![4]]);
}
