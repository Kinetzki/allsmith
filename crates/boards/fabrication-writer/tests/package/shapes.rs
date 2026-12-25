//! Shapes of pads and drawings that need more than a round or square stamp.

use allsmith_electronics_model::*;

use crate::bench::{Bench, footprint, long, mm, own_shape, pad, polygon, rectangle, round, size, surface};

/// A single pad of a component at 10, 10 on the front.
fn copper_of(pad: Pad, angle: i32) -> Vec<String> {
    let mut bench = Bench::new(2);
    bench.place("", footprint(vec![pad]), 10.0, 10.0).angle = Angle::from_degrees(angle);
    bench.package().layer("F_Cu").described()
}

#[test]
fn t_fab_01_pads_use_the_simplest_stamp_that_has_their_shape() {
    let oval = PadShape::Oval { size: size(1.0, 2.0) };
    let rounded = |radius| PadShape::Rounded { size: size(1.0, 2.0), radius: long(radius) };
    let cases = [
        (round(1.0), 0, "circle 1"),
        (round(1.0), 30, "circle 1"),
        (oval.clone(), 0, "obround 1x2"),
        (oval.clone(), 90, "obround 2x1"),
        (oval, 30, "shape"),
        (rectangle(1.0, 2.0), 180, "rectangle 1x2"),
        (rectangle(1.0, 2.0), 270, "rectangle 2x1"),
        (rectangle(1.0, 2.0), 45, "shape"),
        (rounded(0.0), 0, "rectangle 1x2"),
        (rounded(0.25), 0, "shape"),
        (rounded(0.5), 0, "obround 1x2"),
    ];
    for (shape, angle, stamp) in cases {
        let expected = format!("SmdPad(CopperDefined): {stamp} at 10,10; not connected");
        assert_eq!(copper_of(surface(shape.clone()), angle), [expected], "{shape:?} turned by {angle}");
    }
}

/// The hole stays in the middle of the footprint, the copper lies beside it.
#[test]
fn t_fab_01_copper_can_lie_beside_the_middle_of_its_hole() {
    let beside = Pad { offset: mm(0.5, 0.25), ..pad(PadKind::Through, rectangle(3.0, 2.0), &["*.Cu"]) };
    let mut bench = Bench::new(2);
    bench.place("", footprint(vec![beside.clone()]), 10.0, 10.0);
    bench.place("", footprint(vec![beside.clone()]), 20.0, 10.0).angle = Angle::from_degrees(90);
    bench.place("", footprint(vec![beside]), 30.0, 10.0).side = Side::Back;
    let package = bench.package();
    let expected = [
        "ComponentPad: rectangle 3x2 at 10.5,10.25; not connected",
        "ComponentPad: rectangle 2x3 at 19.75,10.5; not connected",
        "ComponentPad: rectangle 3x2 at 30.5,9.75; not connected",
    ];
    assert_eq!(package.layer("F_Cu").described(), expected);
    assert_eq!(package.drilled("PTH")[7..], ["T1", "X10.0Y10.0", "X20.0Y10.0", "X30.0Y10.0", "M30"]);
}

/// A bar of 1 by 2 mm. On the back the pad's own angle counts the other way round.
#[test]
fn t_fab_01_turned_pads_are_turned_as_on_the_board() {
    let turned = |angle| footprint(vec![Pad { angle: Angle::from_degrees(angle), ..surface(rectangle(1.0, 2.0)) }]);
    let mut bench = Bench::new(2);
    bench.place("R1", turned(0), 10.0, 10.0).angle = Angle::from_degrees(30);
    bench.place("R2", turned(20), 20.0, 10.0).angle = Angle::from_degrees(30);
    let flipped = bench.place("R3", turned(20), 30.0, 10.0);
    (flipped.angle, flipped.side) = (Angle::from_degrees(30), Side::Back);
    let package = bench.package();
    // The corner at 0.45, 0.95 of the bar, turned by 30, 50 and 10 degrees, and its mirror image.
    let front = package.layer("F_Cu");
    front.check(&[(9.9147, 11.0477, true), (10.0853, 11.0477, false)]);
    front.check(&[(19.5615, 10.9554, true), (20.4385, 10.9554, false)]);
    let back = package.layer("B_Cu");
    back.check(&[(30.2782, 11.0137, true), (29.7218, 11.0137, false), (29.5615, 10.9554, false)]);
}

/// Everything that its line encloses belongs to a polygon, as in KiCad.
#[test]
fn t_fab_01_polygons_that_cross_themselves_are_drawn_as_what_they_enclose() {
    let star: Vec<_> = (0..5)
        .map(|index| f64::from(index * 144 + 90).to_radians())
        .map(|angle| [25.0 + 2.0 * angle.cos(), 5.0 + 2.0 * angle.sin()])
        .collect();
    // An outer square whose line runs along a slit to a square hole and back.
    let slit = [
        [30.0, 0.0],
        [36.0, 0.0],
        [36.0, 6.0],
        [30.0, 6.0],
        [30.0, 3.0],
        [32.0, 3.0],
        [32.0, 4.0],
        [34.0, 4.0],
        [34.0, 2.0],
        [32.0, 2.0],
        [32.0, 3.0],
        [30.0, 3.0],
    ];
    let mut bench = Bench::new(2);
    bench.draw("F.Cu", polygon(&[[0.0, 0.0], [4.0, 4.0], [4.0, 0.0], [0.0, 4.0]]), 0.0, true);
    bench.draw("F.Cu", polygon(&star), 0.0, true);
    bench.draw("F.Cu", polygon(&slit), 0.0, true);
    let copper = bench.package().layer("F_Cu");
    let regions = ["3", "3", "10", "11"].map(|corners| format!("NonConductor: region with {corners} corners; no net"));
    assert_eq!(copper.described(), regions);
    copper.check(&[(1.0, 2.0, true), (3.0, 2.0, true), (2.0, 1.0, false), (2.0, 3.0, false)]);
    // The middle of the star, one of its points, and the gap between two of them.
    copper.check(&[(25.0, 5.0, true), (25.0, 6.8, true), (26.0, 6.4, false)]);
    copper.check(&[(31.0, 3.1, true), (31.0, 1.0, true), (33.0, 3.0, false), (35.0, 3.0, true), (36.1, 3.0, false)]);
    copper.objects.iter().for_each(|object| assert_only_level_cuts(object.border()));
}

/// The model lets shapes reach 1 m from the origin on every side.
#[test]
fn t_fab_01_the_largest_polygon_is_still_exact() {
    let mut bench = Bench::new(2);
    let bow = polygon(&[[-1000.0, -1000.0], [1000.0, 1000.0], [1000.0, -1000.0], [-1000.0, 1000.0]]);
    bench.draw("F.Cu", bow, 0.0, true);
    let copper = bench.package().layer("F_Cu");
    let corners: Vec<_> = copper.objects.iter().flat_map(|object| object.border().to_vec()).collect();
    for corner in [[-1000.0, -1000.0], [-1000.0, 1000.0], [0.0, 0.0], [1000.0, -1000.0], [1000.0, 1000.0]] {
        assert!(corners.contains(&corner), "{corner:?} is not among {corners:?}");
    }
    assert_eq!(corners.len(), 6);
}

/// Two holes at the same height, so that the cut to the second one starts at the first.
#[test]
fn t_fab_01_polygons_can_have_several_holes() {
    let mut corners = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
    for left in [2.0, 6.0] {
        corners.extend([[0.0, 0.0], [left, 2.0], [left, 4.0], [left + 2.0, 4.0], [left + 2.0, 2.0], [left, 2.0]]);
    }
    let mut bench = Bench::new(2);
    bench.draw("F.SilkS", polygon(&corners), 0.0, true);
    let print = bench.package().layer("F_Silkscreen");
    let [object] = print.objects.as_slice() else { panic!("one region holds everything") };
    assert_only_level_cuts(object.border());
    let cases =
        [(1.0, 3.1, true), (3.0, 3.0, false), (5.0, 3.1, true), (7.0, 3.0, false), (9.0, 3.1, true), (1.0, 5.0, true)];
    print.check(&cases);
}

/// The hole to the right touches the border. It still has to be joined after the one to the left, because its cut
/// leads there.
#[test]
fn t_fab_01_holes_of_a_polygon_can_touch_its_border() {
    let outer = [[0.0, 0.0], [10.0, 0.0], [10.0, 3.0]];
    let right = [[9.0, 2.0], [8.0, 3.0], [9.0, 4.0], [10.0, 3.0]];
    let rest = [[10.0, 6.0], [0.0, 6.0], [0.0, 0.0]];
    let left = [[2.0, 2.0], [2.0, 4.0], [4.0, 4.0], [4.0, 2.0], [2.0, 2.0]];
    let mut bench = Bench::new(2);
    bench.draw("F.Cu", polygon(&[&outer[..], &right, &rest, &left].concat()), 0.0, true);
    let copper = bench.package().layer("F_Cu");
    let [object] = copper.objects.as_slice() else { panic!("one region holds everything") };
    assert_only_level_cuts(object.border());
    let cases =
        [(1.0, 3.1, true), (3.0, 3.0, false), (6.0, 3.1, true), (9.0, 3.1, false), (9.8, 1.0, true), (9.8, 5.0, true)];
    copper.check(&cases);
}

/// Lines of a border may only touch where one ends and the next begins. The exception are cuts, which run level and
/// are passed once in each direction.
pub fn assert_only_level_cuts(border: &[[f64; 2]]) {
    let next = border.iter().cycle().skip(1);
    let lines: Vec<_> = border.iter().copied().zip(next.copied()).collect();
    let side = |[a, b]: [[f64; 2]; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    for (index, (a, b)) in lines.iter().enumerate() {
        assert_ne!(a, b, "every line leads somewhere");
        for (c, d) in &lines[index + 1..] {
            if (a, b) == (d, c) {
                assert_eq!(a[1], b[1], "a cut runs level");
                continue;
            }
            let crosses =
                side([*a, *b], *c) * side([*a, *b], *d) < 0.0 && side([*c, *d], *a) * side([*c, *d], *b) < 0.0;
            assert!(!crosses, "{a:?} to {b:?} crosses {c:?} to {d:?}");
            let is_beside = side([*a, *b], *c) == 0.0 && side([*a, *b], *d) == 0.0;
            let has_shared_part = [0, 1].iter().any(|axis| {
                let ends = |p: &[f64; 2], q: &[f64; 2]| (p[*axis].min(q[*axis]), p[*axis].max(q[*axis]));
                let ((low, high), (other_low, other_high)) = (ends(a, b), ends(c, d));
                low.max(other_low) < high.min(other_high)
            });
            assert!(!(is_beside && has_shared_part), "{a:?} to {b:?} runs along {c:?} to {d:?}");
        }
    }
}

/// The pen adds half of its width all around.
#[test]
fn t_fab_01_a_filled_polygon_has_a_border_as_wide_as_its_pen() {
    let mut bench = Bench::new(2);
    bench.draw("F.SilkS", polygon(&[[1.0, 1.0], [3.0, 1.0], [1.0, 2.0]]), 0.2, true);
    let expected = [
        "Material: region with 3 corners",
        "Material: line 0.2 from 1,1 to 3,1",
        "Material: line 0.2 from 3,1 to 1,2",
        "Material: line 0.2 from 1,2 to 1,1",
    ];
    assert_eq!(bench.package().layer("F_Silkscreen").described(), expected);
}

/// An aperture can have at most 5,000 corners, a region any number.
#[test]
fn t_fab_01_a_pad_with_too_many_corners_for_a_stamp_is_a_region() {
    let comb = |corners: u32| {
        let teeth = (0..corners - 2).map(|index| [f64::from(index) * 0.002, f64::from(index % 2) * 0.1]);
        let last = f64::from(corners - 3) * 0.002;
        own_shape(0.1, vec![(polygon(&teeth.chain([[last, 1.0], [0.0, 1.0]]).collect::<Vec<_>>()), 0.0, true)])
    };
    let owner = "at 10,10; not connected";
    assert_eq!(copper_of(surface(comb(5_000)), 0), [format!("SmdPad(CopperDefined): shape {owner}")]);
    let expected = [
        "SmdPad(CopperDefined): line 0.1 from 10,10 to 10,10; not connected",
        "SmdPad(CopperDefined): region with 5001 corners; not connected",
    ];
    assert_eq!(copper_of(surface(comb(5_001)), 0), expected);
}

/// Neither a pen without width nor a polygon without an inside may leave an empty stamp or region.
#[test]
fn t_fab_01_what_has_no_surface_is_not_drawn() {
    let line = || polygon(&[[1.0, 1.0], [2.0, 2.0], [3.0, 3.0]]);
    let mut bench = Bench::new(2);
    bench.draw("F.Cu", Shape::Lines { points: vec![mm(1.0, 1.0), mm(2.0, 1.0)] }, 0.0, false);
    bench.draw("F.Cu", line(), 0.0, true);
    let flat = own_shape(0.0, vec![(line(), 0.0, true)]);
    bench.place("U1", footprint(vec![surface(flat)]), 10.0, 10.0);
    let package = bench.package();
    for layer in ["F_Cu", "F_Mask", "F_Paste"] {
        assert_eq!(package.layer(layer).described(), [""; 0], "{layer}");
    }
}

#[test]
fn t_fab_01_a_track_without_length_is_a_dot() {
    let mut bench = Bench::new(2);
    bench.board.tracks = testing::track("SDA", CopperLayer::FRONT, &[mm(5.0, 5.0), mm(5.0, 5.0), mm(6.0, 5.0)]);
    let expected = ["Conductor: line 0.2 from 5,5 to 5,5; net SDA", "Conductor: line 0.2 from 5,5 to 6,5; net SDA"];
    assert_eq!(bench.package().layer("F_Cu").described(), expected);
}
