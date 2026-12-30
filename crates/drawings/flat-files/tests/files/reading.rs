use std::f64::consts::{FRAC_1_SQRT_2, PI};

use allsmith_flat_files::{Curve, Kind, LeftOut, NotRead, Point, Unit, WITHIN, read};

use crate::{
    curves::{arc, assert_same, circle, corners, curves, distance, farthest, from_ellipse, line, read_as},
    drawing::Drawing,
};

/// 12 lines from tags for corners.
fn corner_tags(corners: &[(Point, f64)]) -> String {
    corners.iter().map(|([x, y], bulge)| format!("|10 {x}|20 {y}|42 {bulge}")).collect()
}

#[test]
fn t_flatfile_02_lines_circles_and_arcs_are_where_they_were_drawn() {
    let drawing = Drawing::of(&[
        "0 LINE|8 0|10 1|20 2|30 7|11 4|21 -6|31 9",
        "0 CIRCLE|8 0|10 -3|20 4|40 2.5",
        // From 90° to 180° around (10, 0).
        "0 ARC|8 0|10 10|20 0|40 5|50 90|51 180",
        // Over 0°.
        "0 ARC|8 0|10 20|20 0|40 5|50 270|51 90",
        // A full turn.
        "0 ARC|8 0|10 40|20 0|40 5|50 90|51 450",
    ]);
    let expected = [
        line([1.0, 2.0], [4.0, -6.0]),
        circle([-3.0, 4.0], 2.5),
        arc([10.0, 0.0], [10.0, 5.0], [5.0, 0.0]),
        arc([20.0, 0.0], [20.0, -5.0], [20.0, 5.0]),
        circle([40.0, 0.0], 5.0),
    ];
    assert_same(&curves(&drawing), &expected);
    let file = read_as(&drawing, None);
    assert_eq!((file.unit, file.names_unit, file.joined, &file.left_out[..]), (Unit::Millimetre, false, 0, &[][..]));
    assert_eq!(file.corners, [[-5.5, -6.0], [45.0, 6.5]]);
}

#[test]
fn t_flatfile_02_polylines_have_lines_and_arcs() {
    // Up, a half circle to the left, down, and closed by a quarter circle to the right.
    let slot = [([10.0, 0.0], 0.0), ([10.0, 20.0], 1.0), ([0.0, 20.0], 0.0), ([0.0, 0.0], -(PI / 8.0).tan())];
    let new = format!("0 LWPOLYLINE|8 0|90 4|70 1{}", corner_tags(&slot));
    let old: Vec<String> = slot.iter().map(|corner| format!("0 VERTEX|8 0{}", corner_tags(&[*corner]))).collect();
    let expected = [
        line([10.0, 0.0], [10.0, 20.0]),
        arc([5.0, 20.0], [10.0, 20.0], [0.0, 20.0]),
        line([0.0, 20.0], [0.0, 0.0]),
        arc([5.0, -5.0], [10.0, 0.0], [0.0, 0.0]),
    ];
    assert_same(&curves(&Drawing::of(&[&new])), &expected);
    let mut entities = vec!["0 POLYLINE|8 0|66 1|10 0|20 0|70 1"];
    entities.extend(old.iter().map(String::as_str));
    entities.extend(["0 SEQEND|8 0", "0 CIRCLE|8 0|10 50|20 0|40 5"]);
    assert_same(&curves(&Drawing::of(&entities)), &[&expected[..], &[circle([50.0, 0.0], 5.0)]].concat());
    // Open, so without the last arc.
    entities[0] = "0 POLYLINE|8 0|66 1|70 0";
    assert_same(&curves(&Drawing::of(&entities[..entities.len() - 1])), &expected[..3]);
}

#[test]
fn t_flatfile_02_corners_that_only_shape_a_curve_are_not_drawn() {
    let drawing = Drawing::of(&[
        "0 POLYLINE|8 0|66 1|70 4",
        "0 VERTEX|8 0|10 5|20 50|70 16",
        "0 VERTEX|8 0|10 0|20 0|70 8",
        "0 VERTEX|8 0|10 5|20 5|70 8",
        "0 SEQEND|8 0",
    ]);
    assert_same(&curves(&drawing), &[line([0.0, 0.0], [5.0, 5.0])]);
}

#[test]
fn t_flatfile_02_ellipses_become_lines_that_stay_close_to_them() {
    // Turned by 90°: 60 mm up and down, 20 mm to each side.
    let whole = "0 ELLIPSE|8 0|10 5|20 5|11 0|21 60|40 0.33333333333333|41 0|42 6.283185307179586";
    let found = curves(&Drawing::of(&[whole]));
    let away = |at| from_ellipse(at, [5.0, 5.0], [20.0, 60.0]);
    assert!(farthest(&found, away) <= WITHIN + 1e-6);
    let corners = corners(&found);
    assert_eq!(corners.first(), corners.last(), "it is closed");
    assert!((100..400).contains(&found.len()), "{} lines", found.len());

    // A quarter: from the long axis, which points up, counter-clockwise to the short one.
    let quarter = whole.replace("42 6.283185307179586", "42 1.5707963267949");
    let found = crate::curves::corners(&curves(&Drawing::of(&[&quarter])));
    let ends = [found[0], found[found.len() - 1]];
    assert!(distance(ends[0], [5.0, 65.0]) < 1e-5 && distance(ends[1], [-15.0, 5.0]) < 1e-5, "{ends:?}");

    // One that is round is a circle, or an arc.
    let round = whole.replace("40 0.33333333333333", "40 1.0");
    let quarter = round.replace("42 6.283185307179586", "42 1.5707963267949");
    let expected = [circle([5.0, 5.0], 60.0), arc([5.0, 5.0], [5.0, 65.0], [-55.0, 5.0])];
    assert_same(&curves(&Drawing::of(&[&round, &quarter])), &expected);
}

#[test]
fn t_flatfile_02_splines_become_lines_that_stay_close_to_them() {
    let knots = |knots: &[f64]| knots.iter().map(|knot| format!("|40 {knot}")).collect::<String>();
    let points = |points: &[Point]| points.iter().map(|[x, y]| format!("|10 {x}|20 {y}|30 0")).collect::<String>();
    // A half circle with weights, which is exactly round.
    let half = [[50.0, 0.0], [50.0, 50.0], [0.0, 50.0], [-50.0, 50.0], [-50.0, 0.0]];
    let weights = [1.0, FRAC_1_SQRT_2, 1.0, FRAC_1_SQRT_2, 1.0].map(|weight| format!("|41 {weight}")).concat();
    let round = format!(
        "0 SPLINE|8 0|70 12|71 2|72 8|73 5{}{weights}{}",
        knots(&[0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0]),
        points(&half)
    );
    let found = curves(&Drawing::of(&[&round]));
    assert!(farthest(&found, |at| (distance(at, [0.0; 2]) - 50.0).abs()) <= WITHIN + 1e-6);
    let ends = [corners(&found)[0], *corners(&found).last().unwrap()];
    assert_eq!(ends, [[50.0, 0.0], [-50.0, 0.0]]);

    // Of the third degree, where y = x² / 100, once with the knots at its ends repeated and once without.
    let height = |x: f64| x * x / 100.0;
    let bow = |knots_of: &[f64]| {
        // The corner for three knots a, b, c is where x is their mean and y the mean of their products.
        let corners: Vec<Point> = knots_of[1..knots_of.len() - 1]
            .windows(3)
            .map(|knots| {
                let [a, b, c] = [knots[0], knots[1], knots[2]];
                [(a + b + c) / 3.0, (a * b + b * c + c * a) / 300.0]
            })
            .collect();
        format!("0 SPLINE|8 0|70 8|71 3{}{}", knots(knots_of), points(&corners))
    };
    for (knots, ends) in [
        (&[0.0, 0.0, 0.0, 0.0, 20.0, 50.0, 100.0, 100.0, 100.0, 100.0][..], [0.0, 100.0]),
        (&[0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0][..], [30.0, 50.0]),
    ] {
        let found = curves(&Drawing::of(&[&bow(knots)]));
        assert!(farthest(&found, |[x, y]| (y - height(x)).abs()) <= WITHIN + 1e-6);
        let corners = corners(&found);
        assert!(distance(corners[0], [ends[0], height(ends[0])]) < 1e-5, "{:?}", corners[0]);
        assert!(distance(corners[corners.len() - 1], [ends[1], height(ends[1])]) < 1e-5);
    }
}

#[test]
fn t_flatfile_02_the_unit_is_that_of_the_file_or_the_chosen_one() {
    let drawing = Drawing::of(&["0 LINE|8 0|10 0|20 0|11 2|21 1"]);
    let size = |drawing: &Drawing, unit| {
        let file = read_as(drawing, unit);
        (file.corners[1], file.unit, file.names_unit)
    };
    assert_eq!(size(&drawing, None), ([2.0, 1.0], Unit::Millimetre, false));
    for (code, unit, expected) in [
        (1, Unit::Inch, [50.8, 25.4]),
        (2, Unit::Foot, [609.6, 304.8]),
        (4, Unit::Millimetre, [2.0, 1.0]),
        (5, Unit::Centimetre, [20.0, 10.0]),
        (6, Unit::Metre, [2000.0, 1000.0]),
        (9, Unit::Mil, [0.0508, 0.0254]),
    ] {
        assert_eq!(size(&drawing.clone().in_unit(code), None), (expected, unit, true), "{code}");
    }
    for without in [0, 3, 200] {
        assert_eq!(size(&drawing.clone().in_unit(without), None), ([2.0, 1.0], Unit::Millimetre, false));
    }
    let inches = drawing.in_unit(1);
    assert_eq!(size(&inches, Some(Unit::Centimetre)), ([20.0, 10.0], Unit::Centimetre, true));
}

#[test]
fn t_flatfile_02_blocks_are_placed_turned_scaled_and_mirrored() {
    let corner = ["0 LINE|8 0|10 11|20 5|11 14|21 5", "0 ARC|8 0|10 11|20 6|40 1|50 180|51 270"];
    // Around its base, this is a line from (1, 0) to (4, 0) and an arc around (1, 1) from (0, 1) to (1, 0).
    let drawing = |inserts: &[&str]| Drawing::of(inserts).block_around("Corner", [10.0, 5.0], &corner);
    let placed = |insert: &str| curves(&drawing(&[&format!("0 INSERT|8 0|2 CORNER|10 100|20 50{insert}")]));
    let expected = |line_ends: [Point; 2], center: Point, start: Point, end: Point| {
        vec![line(line_ends[0], line_ends[1]), arc(center, start, end)]
    };
    assert_same(&placed(""), &expected([[101.0, 50.0], [104.0, 50.0]], [101.0, 51.0], [100.0, 51.0], [101.0, 50.0]));
    let turned = expected([[100.0, 51.0], [100.0, 54.0]], [99.0, 51.0], [99.0, 50.0], [100.0, 51.0]);
    assert_same(&placed("|50 90"), &turned);
    let larger = expected([[102.0, 50.0], [108.0, 50.0]], [102.0, 52.0], [100.0, 52.0], [102.0, 50.0]);
    assert_same(&placed("|41 2|42 2"), &larger);
    let mirrored = expected([[99.0, 50.0], [96.0, 50.0]], [99.0, 51.0], [99.0, 50.0], [100.0, 51.0]);
    assert_same(&placed("|41 -1"), &mirrored);
    // Mirrored first and turned then, not the other way round.
    let both = expected([[100.0, 49.0], [100.0, 46.0]], [99.0, 49.0], [100.0, 49.0], [99.0, 50.0]);
    assert_same(&placed("|41 -1|50 90"), &both);
    // Seen from below, which also mirrors where it stands.
    let below = expected([[-101.0, 50.0], [-104.0, 50.0]], [-101.0, 51.0], [-101.0, 50.0], [-100.0, 51.0]);
    assert_same(&placed("|210 0|220 0|230 -1"), &below);

    // The half circle of a polyline, from (2, 0) over (1, 1) to (0, 0).
    let bow = Drawing::of(&["0 INSERT|8 0|2 Bow|10 100|20 50|41 -1"])
        .block("Bow", &["0 LWPOLYLINE|8 0|90 2|70 0|10 2|20 0|42 1|10 0|20 0"]);
    assert_same(&curves(&bow), &[arc([99.0, 50.0], [100.0, 50.0], [98.0, 50.0])]);
}

#[test]
fn t_flatfile_02_blocks_stand_in_blocks_and_in_rows() {
    let drawing = Drawing::of(&["0 INSERT|8 0|2 Outer|10 100|20 0|41 2|42 2|50 90"])
        .block("Outer", &["0 INSERT|8 0|2 Hole|10 5|20 0|41 0.5|42 0.5|70 3|71 2|44 10|45 4"])
        .block("Hole", &["0 CIRCLE|8 0|10 0|20 0|40 3"]);
    // The steps between copies are not scaled by the scale of the copies, but by that of the block they are in.
    let at = |[x, y]: Point| circle([100.0 - 2.0 * y, 2.0 * x], 3.0);
    let expected = [[5.0, 0.0], [15.0, 0.0], [25.0, 0.0], [5.0, 4.0], [15.0, 4.0], [25.0, 4.0]].map(at);
    assert_same(&curves(&drawing), &expected);

    let nested = |depth: usize| {
        let insert = |level: usize| format!("0 INSERT|8 0|2 B{level}|10 1|20 0");
        let drawing = Drawing::of(&[&insert(1), "0 CIRCLE|8 0|10 0|20 50|40 1"]);
        let drawing =
            (1..depth).fold(drawing, |drawing, level| drawing.block(&format!("B{level}"), &[&insert(level + 1)]));
        read_as(&drawing.block(&format!("B{depth}"), &["0 CIRCLE|8 0|10 0|20 0|40 3"]), None)
    };
    let deepest = nested(8);
    assert_same(&deepest.curves, &[circle([8.0, 0.0], 3.0), circle([0.0, 50.0], 1.0)]);
    assert_eq!(deepest.left_out, []);
    let too_deep = nested(9);
    assert_eq!((too_deep.curves.len(), &too_deep.left_out[..]), (1, &[LeftOut { kind: Kind::TooDeep, count: 1 }][..]));
}

#[test]
fn t_flatfile_02_what_is_scaled_unevenly_is_no_longer_round() {
    let scaled = |entity: &str| {
        let drawing = Drawing::of(&["0 INSERT|8 0|2 A|10 0|20 0|41 3|42 1"]).block("A", &[entity]);
        let found = curves(&drawing);
        assert!(farthest(&found, |at| from_ellipse(at, [0.0, 30.0], [30.0, 10.0])) <= WITHIN + 1e-6, "{entity}");
        corners(&found)
    };
    let whole = scaled("0 CIRCLE|8 0|10 0|20 30|40 10");
    assert_eq!(whole.first(), whole.last());
    // To the left of its direction, and to the right.
    for bulge in [1.0, -1.0] {
        let half = scaled(&format!("0 LWPOLYLINE|8 0|90 2|70 0|10 10|20 30|42 {bulge}|10 -10|20 30"));
        assert_eq!([half[0], half[half.len() - 1]], [[30.0, 30.0], [-30.0, 30.0]]);
        assert!(half.iter().all(|[_, y]| (y - 30.0) * bulge >= 0.0), "{bulge}: {half:?}");
    }
}

#[test]
fn t_flatfile_02_what_was_drawn_from_below_is_mirrored() {
    let drawing = Drawing::of(&[
        "0 CIRCLE|8 0|10 5|20 1|40 2|210 0|220 0|230 -1",
        "0 ARC|8 0|10 5|20 1|40 2|50 0|51 90|210 0|220 0|230 -1",
        "0 LWPOLYLINE|8 0|90 2|70 0|10 20|20 0|42 1|10 20|20 4|210 0|220 0|230 -1",
        // An ellipse stays where it is, too, but runs the other way round: here from the right to below.
        "0 ELLIPSE|8 0|10 40|20 0|11 2|21 0|40 1|41 0|42 1.5707963267949|210 0|220 0|230 -1",
        // The ends of a line are always where they are.
        "0 LINE|8 0|10 5|20 10|11 6|21 10|210 0|220 0|230 -1",
        "0 CIRCLE|8 0|10 5|20 1|40 2|210 0.5|220 0|230 0.8",
    ]);
    let file = read_as(&drawing, None);
    let expected = [
        circle([-5.0, 1.0], 2.0),
        arc([-5.0, 1.0], [-5.0, 3.0], [-7.0, 1.0]),
        arc([-20.0, 2.0], [-20.0, 4.0], [-20.0, 0.0]),
        arc([40.0, 0.0], [40.0, -2.0], [42.0, 0.0]),
        line([5.0, 10.0], [6.0, 10.0]),
    ];
    assert_same(&file.curves, &expected);
    assert_eq!(file.left_out, [LeftOut { kind: Kind::Tilted, count: 1 }]);
}

#[test]
fn t_flatfile_02_small_gaps_are_closed_and_larger_ones_are_not() {
    let square = |gap: f64| {
        let top = 10.0 + gap;
        Drawing::of(&[
            "0 LINE|8 0|10 0|20 0|11 10|21 0",
            &format!("0 LINE|8 0|10 {top}|20 0|11 10|21 10"),
            "0 ARC|8 0|10 5|20 10|40 5|50 0|51 180",
            &format!("0 LINE|8 0|10 {}|20 10|11 0|21 0", -gap),
        ])
    };
    let ends = |curve: &Curve| match *curve {
        Curve::Line { start, end } | Curve::Arc { start, end, .. } => [start, end],
        Curve::Circle { .. } => panic!("{curve:?}"),
    };
    let closed = read_as(&square(0.01), None);
    assert_eq!(closed.joined, 2);
    let [bottom, right, arch, left] = closed.curves[..] else { panic!("{:?}", closed.curves) };
    assert_eq!(
        (ends(&bottom)[1], ends(&right)[1], ends(&left)[1]),
        (ends(&right)[0], ends(&arch)[0], ends(&bottom)[0])
    );
    assert_eq!(ends(&left)[0], ends(&arch)[1]);
    // The arc is as it was, and the line has moved.
    assert_same(&[arch], &[arc([5.0, 10.0], [10.0, 10.0], [0.0, 10.0])]);

    let open = read_as(&square(0.05), None);
    assert_eq!(open.joined, 0);
    assert_eq!(ends(&open.curves[1])[0], [10.05, 0.0]);
    let joined = [0.02, 0.021].map(|gap| read_as(&square(gap), None).joined);
    assert_eq!(joined, [2, 0], "up to the limit itself");
    // Other programs write few places after the point. That is no gap.
    assert_eq!(read_as(&square(0.0004), None).joined, 0);
}

#[test]
fn t_flatfile_02_what_is_too_small_to_be_seen_is_dropped() {
    let drawing = Drawing::of(&[
        "0 CIRCLE|8 0|10 0|20 0|40 0.02",
        "0 CIRCLE|8 0|10 5|20 0|40 0.03",
        "0 LINE|8 0|10 50|20 0|11 50.02|21 0",
    ]);
    assert_same(&curves(&drawing), &[circle([5.0, 0.0], 0.03)]);
}

#[test]
fn t_flatfile_02_an_arc_that_comes_back_to_its_beginning_is_a_circle() {
    let file = read_as(&Drawing::of(&["0 ARC|8 0|10 5|20 5|40 10|50 0.05|51 0"]), None);
    let [Curve::Circle { center, radius }] = file.curves[..] else { panic!("{:?}", file.curves) };
    assert!(distance(center, [5.0, 5.0]) < 1e-5 && (radius - 10.0).abs() < 1e-5);
}

/// Their centres are so far away that no sketch could hold them.
#[test]
fn t_flatfile_02_an_arc_that_is_nearly_straight_becomes_lines() {
    let of_height = |chord: f64, height: f64| {
        let bulge = 2.0 * height / chord;
        let entity = format!("0 LWPOLYLINE|8 0|90 2|70 0{}", corner_tags(&[([0.0, 5.0], bulge), ([chord, 5.0], 0.0)]));
        curves(&Drawing::of(&[&entity]))
    };
    assert_same(&of_height(100.0, 0.0011), &[line([0.0, 5.0], [100.0, 5.0])]);
    assert!(matches!(of_height(100.0, 0.02)[..], [Curve::Arc { .. }]), "62.5 m are near enough");
    for (chord, height, count) in [(1000.0, 0.05, 4), (1000.0, 0.03, 2), (20_000.0, 300.0, 256)] {
        let found = of_height(chord, height);
        assert_eq!(found.len(), count, "{height} on {chord}");
        // An arc that runs to the left lies to the right of the line between its ends.
        let radius = (chord * chord / 4.0 + height * height) / (2.0 * height);
        let center = [chord / 2.0, 5.0 - height + radius];
        assert!(farthest(&found, |at| (distance(at, center) - radius).abs()) < WITHIN + 1e-6);
    }
}

#[test]
fn t_flatfile_02_what_is_drawn_twice_counts_once() {
    let drawing = Drawing::of(&[
        "0 LINE|8 0|10 0|20 0|11 10|21 0",
        "0 LINE|8 1|10 10.005|20 0|11 0|21 0",
        "0 CIRCLE|8 0|10 5|20 5|40 2",
        "0 CIRCLE|8 1|10 5.001|20 5|40 2.001",
        "0 CIRCLE|8 0|10 5|20 5|40 2.5",
        "0 ARC|8 0|10 5|20 0|40 5|50 0|51 180",
        "0 LWPOLYLINE|8 0|90 2|70 0|10 0|20 0|42 -1|10 10|20 0",
        // The other half.
        "0 ARC|8 0|10 5|20 0|40 5|50 180|51 0",
    ]);
    let expected = [
        line([0.0, 0.0], [10.0, 0.0]),
        circle([5.0, 5.0], 2.0),
        circle([5.0, 5.0], 2.5),
        arc([5.0, 0.0], [10.0, 0.0], [0.0, 0.0]),
        arc([5.0, 0.0], [0.0, 0.0], [10.0, 0.0]),
    ];
    assert_same(&curves(&drawing), &expected);
}

#[test]
fn t_flatfile_02_what_is_left_out_is_counted_by_kind() {
    let drawing = Drawing::of(&[
        "0 LINE|8 0|10 0|20 0|11 10|21 0",
        "0 TEXT|8 0|10 0|20 0|40 3|1 Hello",
        "0 MTEXT|8 0|10 0|20 0|40 3|1 0",
        "0 DIMENSION|8 0|2 *D1|10 0|20 0",
        "0 HATCH|8 0|10 0|20 0|2 ANSI31",
        "0 SOLID|8 0|10 0|20 0",
        "0 POINT|8 0|10 0|20 0",
        "0 IMAGE|8 0|10 0|20 0",
        "0 3DFACE|8 0|10 0|20 0",
        "0 POLYLINE|8 0|66 1|70 64",
        "0 VERTEX|8 0|10 0|20 0|70 192",
        "0 SEQEND|8 0",
        "0 SPLINE|8 0|70 8|71 3|74 2|11 0|21 0|11 5|21 5",
        "0 LINE|8 0|60 1|10 0|20 0|11 10|21 5",
        "0 LINE|8 0|67 1|10 0|20 0|11 10|21 5",
        "0 INSERT|8 0|2 elsewhere|10 0|20 0",
        "0 INSERT|8 0|2 Linked|10 0|20 0",
        "0 XLINE|8 0|10 0|20 0|11 1|21 0",
        // The texts of a block follow it.
        "0 INSERT|8 0|2 Name|66 1|10 0|20 0",
        "0 ATTRIB|8 0|10 0|20 0|40 3|1 M3|2 SIZE",
        "0 SEQEND|8 0",
    ])
    .block("Name", &["0 ATTDEF|8 0|10 0|20 0|40 3|1 M3|2 SIZE|3 Size?", "0 CIRCLE|8 0|10 0|20 0|40 3"])
    .block("Linked", &["0 CIRCLE|8 0|10 0|20 0|40 9"]);
    // As a program marks a block whose content is in another file.
    let blocks = drawing.blocks.replace("Linked\n70\n0\n", "Linked\n70\n4\n");
    let file = read_as(&Drawing { blocks, ..drawing }, None);
    assert_same(&file.curves, &[line([0.0, 0.0], [10.0, 0.0]), circle([0.0, 0.0], 3.0)]);
    let counted: Vec<_> = file.left_out.iter().map(|LeftOut { kind, count }| (*kind, *count)).collect();
    let expected = [
        (Kind::Text, 3),
        (Kind::Dimension, 1),
        (Kind::Filling, 2),
        (Kind::Point, 1),
        (Kind::Picture, 1),
        (Kind::Solid, 2),
        (Kind::Spline, 1),
        (Kind::Hidden, 1),
        (Kind::PrintLayout, 1),
        (Kind::OtherFile, 2),
        (Kind::Other, 1),
    ];
    assert_eq!(counted, expected);

    let texts = Drawing::of(&["0 TEXT|8 0|10 0|20 0|40 3|1 Hello"]);
    let nothing = NotRead::Nothing { left_out: vec![LeftOut { kind: Kind::Text, count: 1 }] };
    assert_eq!(read(&texts.bytes(), None), Err(nothing));
}

#[test]
fn t_flatfile_02_a_spline_that_makes_no_sense_is_left_out() {
    let left_out = |knots: [f64; 6], weight: f64| {
        let knots: String = knots.iter().map(|knot| format!("|40 {knot}")).collect();
        let spline =
            format!("0 SPLINE|8 0|70 12|71 2|72 6|73 3{knots}|41 1|41 {weight}|41 1|10 0|20 0|10 5|20 5|10 10|20 0");
        let file = read_as(&Drawing::of(&[&spline, "0 LINE|8 0|10 0|20 -9|11 5|21 -9"]), None);
        (file.curves.len() == 1, file.left_out)
    };
    let knots = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    assert_eq!(left_out(knots, 1.0), (false, vec![]));
    let expected = (true, vec![LeftOut { kind: Kind::Spline, count: 1 }]);
    for (knots, weight) in [([0.0, 0.0, 0.0, 1.0, 0.5, 1.0], 1.0), (knots, 0.0), (knots, -1.0)] {
        assert_eq!(left_out(knots, weight), expected, "{knots:?}, {weight}");
    }
}

#[test]
fn t_flatfile_02_hidden_layers_stay_hidden() {
    let circle_on = |layer: &str, x: i32| format!("0 CIRCLE|8 {layer}|10 {x}|20 0|40 1");
    let insert_on = |layer: &str, y: i32| format!("0 INSERT|8 {layer}|2 Both|10 0|20 {y}");
    let drawing = Drawing::of(&[
        &circle_on("Shown", 0),
        &circle_on("OFF", 10),
        &circle_on("frozen", 20),
        &circle_on("Unknown", 30),
        &insert_on("Shown", 100),
        &insert_on("Off", 200),
        &insert_on("Frozen", 300),
    ])
    .layer("Shown", 7, 0)
    .layer("Off", -7, 0)
    .layer("Frozen", 7, 1)
    // On layer 0, which is that of the block, and on a layer of its own.
    .block("Both", &[&circle_on("0", 0), &circle_on("Shown", 5)]);
    let file = read_as(&drawing, None);
    let at = |x: f64, y: f64| circle([x, y], 1.0);
    // If its layer is only switched off, a block shows what it has on others. If it is frozen, it shows nothing.
    let expected = [at(0.0, 0.0), at(30.0, 0.0), at(0.0, 100.0), at(5.0, 100.0), at(5.0, 200.0)];
    assert_same(&file.curves, &expected);
    assert_eq!(file.left_out, [LeftOut { kind: Kind::Hidden, count: 4 }]);
}

#[test]
fn t_flatfile_02_files_may_have_any_line_ends_and_comments() {
    let drawing = Drawing::of(&["0 LINE|8 0|10 0|20 0|11 10|21 0"]).in_unit(1);
    let text = format!("999\nmade by hand\n{}", String::from_utf8(drawing.bytes()).unwrap());
    let expected = read(text.as_bytes(), None).unwrap();
    assert_eq!(expected.corners[1], [254.0, 0.0]);
    let indented: String = text.lines().map(|line| format!("  {line}\r\n")).collect();
    for text in [text.replace('\n', "\r\n"), text.replace('\n', "\r"), format!("\u{feff}{text}"), indented] {
        assert_eq!(read(text.as_bytes(), None).as_ref(), Ok(&expected));
    }
    // Names in the encoding of an old Windows program.
    let mut latin = text.replace("8\n0\n", "8\nSchl@sser\n").into_bytes();
    latin.iter_mut().filter(|byte| **byte == b'@').for_each(|byte| *byte = 0xF6);
    assert_eq!(read(&latin, None), Ok(expected));
}
