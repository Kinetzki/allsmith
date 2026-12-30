//! T-BODY-01: the outline of the block.

use std::f64::consts::PI;

use allsmith_electronics_model::{Footprint, LayerDrawing, Shape};
use allsmith_sketch_outline::Segment;

use crate::support::{
    BODY, COURTYARD, arc, area, at, circle, drawn, extent, line, part, path, rectangle, shown, surface,
};

/// 4 by 6 mm with half a circle cut out of its upper side.
fn notched() -> Vec<Shape> {
    vec![
        line([-2_000, -3_000], [2_000, -3_000]),
        line([2_000, -3_000], [2_000, 3_000]),
        line([2_000, 3_000], [500, 3_000]),
        arc([500, 3_000], [0, 2_500], [-500, 3_000]),
        line([-500, 3_000], [-2_000, 3_000]),
        line([-2_000, 3_000], [-2_000, -3_000]),
    ]
}

fn block(drawings: Vec<LayerDrawing>) -> Vec<Segment> {
    let pads = vec![surface("1", [-1_500, 0], [1_000, 1_000]), surface("2", [1_500, 0], [1_000, 1_000])];
    shown(&Footprint { drawings, pads, ..part("Package_SO", "Part") }).block.outline
}

#[test]
fn t_body_01_a_block_has_the_outline_that_is_drawn() {
    let courtyard = || drawn(COURTYARD, [rectangle([-2_500, -2_500], [2_500, 2_500])]);
    let round_end = [
        line([0, 0], [4_000, 0]),
        line([4_000, 0], [4_000, 2_000]),
        arc([4_000, 2_000], [2_000, 4_000], [0, 2_000]),
        line([0, 2_000], [0, 0]),
    ];
    let mixed = [3, 0, 5, 1, 4, 2].map(|index| match (index % 2, notched().swap_remove(index)) {
        (0, Shape::Lines { points }) => Shape::Lines { points: points.into_iter().rev().collect() },
        (_, Shape::Arc { start, middle, end }) => Shape::Arc { start: end, middle, end: start },
        (_, shape) => shape,
    });
    let corner = Shape::Polygon {
        points: [[0, 0], [2, 0], [2, 1], [1, 1], [1, 2], [0, 2]].map(|[x, y]| at([x * 1_000, y * 1_000])).into(),
    };
    let wavy = [
        Shape::Curve { points: [[0, 0], [1_000, 1_000], [2_000, -1_000], [3_000, 0]].map(at) },
        path(&[[3_000, 0], [3_000, 3_000], [0, 3_000], [0, 0]]),
    ];
    let several = [circle([1_000, 1_000], 500), rectangle([0, 0], [4_000, 2_000]), rectangle([5_000, 0], [5_500, 500])];
    let open = || [line([-2_000, -1_000], [2_000, -1_000]), line([2_000, -1_000], [2_000, 1_000])];
    let cases = [
        ("lines and an arc", drawn(BODY, round_end), 8.0 + 2.0 * PI),
        ("a notch", drawn(BODY, notched()), 24.0 - PI / 8.0),
        ("lines in any order and direction", drawn(BODY, mixed), 24.0 - PI / 8.0),
        ("a polygon", drawn(BODY, [corner]), 3.0),
        ("a wavy side", drawn(BODY, wavy), 9.0),
        ("a circle", drawn(BODY, [circle([300, 0], 2_000)]), 4.0 * PI),
        ("several closed outlines", drawn(BODY, several), 8.0),
        ("no closed outline", [drawn(BODY, open()), courtyard()].concat(), 25.0),
        ("only a small one", [drawn(BODY, open()), drawn(BODY, [circle([0, 0], 300)]), courtyard()].concat(), 25.0),
        ("only a courtyard", courtyard(), 25.0),
        ("nothing closed", drawn(BODY, open()), 8.0),
        ("only pads", Vec::new(), 4.0),
    ];
    for (name, drawings, expected) in cases {
        let area = area(&block(drawings));
        assert!((area - expected).abs() < 0.01 * expected, "{name}: {area} instead of {expected}");
    }
    let nothing = shown(&part("Package_SO", "Part")).block.outline;
    assert_eq!(extent(&nothing), [[-500, -500], [500, 500]]);
}

/// Many bodies are drawn with lines inside them, such as the edge of a lid or the mark at the first pin.
#[test]
fn t_body_01_lines_inside_of_a_body_are_not_part_of_its_outline() {
    let with = |lines: &[Shape]| {
        let edge = path(&[[0, 0], [4_000, 0], [4_000, 1_000], [4_000, 3_000], [0, 3_000], [0, 1_000], [0, 0]]);
        block(drawn(BODY, [edge].into_iter().chain(lines.iter().cloned())))
    };
    let cases = [
        ("none", vec![]),
        ("from side to side", vec![line([0, 1_000], [4_000, 1_000])]),
        ("a loose end inside", vec![line([0, 1_000], [2_000, 2_000])]),
        ("a loose end outside", vec![line([4_000, 1_000], [6_000, 1_000])]),
        ("a cut corner", vec![line([0, 1_000], [1_000, 0]), line([1_000, 0], [1_000, 500])]),
        ("a line along a side", vec![line([0, 0], [4_000, 0])]),
        ("all of it once more", vec![rectangle([0, 0], [4_000, 3_000])]),
    ];
    for (name, lines) in cases {
        let outline = with(&lines);
        assert_eq!((extent(&outline), outline.len()), ([[0, 0], [4_000, 3_000]], 4), "{name}");
        assert!((area(&outline) - 12.0).abs() < 1e-9, "{name}");
    }
}

#[test]
fn t_body_01_loose_ends_that_nearly_meet_are_joined() {
    let with_gap = |um: i64| {
        let edge = path(&[[um, 0], [4_000, 0], [4_000, 2_000], [0, 2_000], [0, 0]]);
        extent(&block([drawn(BODY, [edge]), wide()].concat()))
    };
    fn wide() -> Vec<LayerDrawing> {
        drawn(COURTYARD, [rectangle([-1_000, -1_000], [5_000, 3_000])])
    }
    let (body, courtyard) = ([[0, 0], [4_000, 2_000]], [[-1_000, -1_000], [5_000, 3_000]]);
    assert_eq!([0, 20, 60, 61, 1_000].map(with_gap), [body, body, body, courtyard, courtyard]);
    // Some footprints of KiCad have every line twice.
    let sides = [path(&[[4_000, 2_000], [0, 2_000], [0, 0], [4_000, 0]]), line([4_050, 0], [4_000, 2_000])];
    let twice = sides.into_iter().flat_map(|side| [side.clone(), side]);
    let outline = block([drawn(BODY, twice), wide()].concat());
    assert_eq!((extent(&outline), outline.len()), (body, 4));
}

#[test]
fn t_body_01_the_sides_of_a_body_can_end_on_each_other() {
    let strip = || rectangle([0, 0], [1_000, 6_000]);
    let housing = |from: i64| path(&[[from, 1_000], [4_000, 1_000], [4_000, 5_500], [from, 5_500]]);
    let below = path(&[[1_732, 1_000], [1_732, -3_000], [-1_732, -3_000], [-1_732, 1_000]]);
    let upright = |x: i64| line([x, 0], [x, -6_000]);
    let clip = |x: i64| rectangle([x, 0], [x + 1_000, 2_000]);
    let between_clips = |y: i64| line([1_000, y], [5_000, y]);
    let cases = [
        (
            "on a longer side",
            vec![line([-1_000, 0], [5_000, 0]), path(&[[0, 0], [0, 3_000], [4_000, 3_000], [4_000, 0]])],
            12.0,
        ),
        ("on a strip", vec![strip(), housing(1_000)], 19.5),
        ("nearly on a strip", vec![strip(), housing(1_050)], 19.5),
        ("side by side", vec![rectangle([0, 0], [4_000, 2_000]), rectangle([1_000, 2_000], [3_000, 5_000])], 14.0),
        ("nearly at corners", vec![clip(0), clip(5_000), between_clips(40), between_clips(1_960)], 12.0),
        (
            "on an arc",
            vec![arc([2_000, 0], [0, 2_000], [-2_000, 0]), below],
            8.0 * 3f64.sqrt() + 4.0 * PI / 3.0 - 3f64.sqrt(),
        ),
        (
            "on circles",
            vec![circle([0, 0], 500), circle([0, -6_000], 500), upright(-500), upright(500)],
            6.0 + PI / 4.0,
        ),
    ];
    let courtyard = || drawn(COURTYARD, [rectangle([-9_000, -9_000], [9_000, 9_000])]);
    for (name, shapes, expected) in cases {
        let area = area(&block([drawn(BODY, shapes), courtyard()].concat()));
        assert!((area - expected).abs() < 0.01 * expected, "{name}: {area} instead of {expected}");
    }
}

/// Leads are drawn as well, and can be longer than the body.
#[test]
fn t_body_01_leads_are_not_part_of_a_body_and_details_are_none() {
    let courtyard = || drawn(COURTYARD, [rectangle([-9_000, -9_000], [9_000, 9_000])]);
    let body = || rectangle([0, 0], [2_000, 2_000]);
    let lead = |from: i64, to: i64| path(&[[from, 800], [to, 800], [to, 1_200], [from, 1_200]]);
    let screws = || [2_000, 6_000].map(|x| circle([x, 2_000], 1_000));
    let slots = [1_800, 2_200, 5_800, 6_200].map(|x| line([x, 1_020], [x, 2_980]));
    let sides = || [0, 4_000].map(|y| line([0, y], [8_000, y]));
    let ends = [-500, 8_000].map(|x| rectangle([x, 0], [x + 500, 4_000]));
    let long_leads = [300, 1_700].map(|x| line([x, 0], [x, -9_000]));
    let lamp = [rectangle([0, 0], [2_000, 1_000]), rectangle([500, 1_000], [1_500, 1_900])];
    let cases = [
        ("wide leads", vec![body(), lead(2_000, 12_000), lead(0, -3_000)], 4.0),
        ("a lead that is a line", vec![body(), line([2_000, 1_000], [12_000, 1_000])], 4.0),
        ("a body of two parts", lamp.into_iter().chain(long_leads).collect(), 2.9),
        ("two screws in an open outline", screws().into_iter().chain(sides()).collect(), 324.0),
        ("two screws in a housing", screws().into_iter().chain(slots).chain(sides()).chain(ends).collect(), 36.0),
    ];
    for (name, shapes, expected) in cases {
        let area = area(&block([drawn(BODY, shapes), courtyard()].concat()));
        assert!((area - expected).abs() < 0.01 * expected, "{name}: {area} instead of {expected}");
    }
    let wires = [BODY, COURTYARD].into_iter().zip([500, 750]);
    let wires = wires.flat_map(|(layer, radius)| drawn(layer, [0, 3_000, 6_000].map(|x| circle([x, 0], radius))));
    assert_eq!(extent(&block(wires.collect())), [[-500, -500], [6_500, 500]]);
}

/// A round body stays round even if lines end on it.
#[test]
fn t_body_01_a_circle_stays_one() {
    let band = [line([-2_000, 0], [2_000, 0]), line([0, 2_000], [0, 1_000])];
    let outline = block(drawn(BODY, [circle([0, 0], 2_000)].into_iter().chain(band)));
    assert_eq!(outline, [Segment::circle([0.0, 0.0], 2.0)]);
}
