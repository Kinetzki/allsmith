//! How far the solder mask stays open around pads, and how much paste they get.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use allsmith_electronics_model::{testing::via, *};

use crate::{
    bench::{Bench, footprint, long, mm, own_shape, pad, polygon, ratio, rectangle, round, size, surface},
    picture::Form,
};

/// What a single pad at 10, 10 leaves on the front.
fn opened(pad: Pad, openings: Openings) -> [Vec<String>; 2] {
    let mut bench = Bench::new(2);
    bench.board.openings = openings;
    bench.place("R1", footprint(vec![pad]), 10.0, 10.0);
    let package = bench.package();
    ["F_Mask", "F_Paste"].map(|layer| package.layer(layer).described())
}

fn opening(shape: &str) -> Vec<String> {
    vec![format!("Material: {shape} at 10,10; of R1")]
}

/// A disc of 0.4 mm and to its right a bar of 2 by 1 mm, which starts in the middle of the disc.
fn disc_with_bar() -> PadShape {
    let bar = polygon(&[[0.0, -0.5], [2.0, -0.5], [2.0, 0.5], [0.0, 0.5]]);
    own_shape(0.4, vec![(bar, 0.0, true)])
}

#[test]
fn t_fab_02_openings_are_as_much_larger_or_smaller_as_the_board_asks_for() {
    let oval = PadShape::Oval { size: size(1.0, 2.0) };
    let rounded = PadShape::Rounded { size: size(1.0, 2.0), radius: long(0.25) };
    let nothing = Vec::new;
    let cases = [
        (round(1.0), 0.0, opening("circle 1")),
        (round(1.0), 0.05, opening("circle 1.1")),
        (round(1.0), -0.05, opening("circle 0.9")),
        (oval.clone(), 0.05, opening("obround 1.1x2.1")),
        (oval.clone(), -0.05, opening("obround 0.9x1.9")),
        (rectangle(1.0, 2.0), 0.0, opening("rectangle 1x2")),
        (rectangle(1.0, 2.0), 0.05, opening("shape")),
        (rectangle(1.0, 2.0), -0.05, opening("rectangle 0.9x1.9")),
        (rounded.clone(), 0.05, opening("shape")),
        (rounded.clone(), -0.05, opening("shape")),
        // The corners are gone before the pad is.
        (rounded.clone(), -0.3, opening("rectangle 0.4x1.4")),
        (round(1.0), -0.5, nothing()),
        (oval, -0.7, nothing()),
        (rectangle(1.0, 2.0), -0.5, nothing()),
        (rounded, -5.0, nothing()),
    ];
    for (shape, margin, expected) in cases {
        let openings = Openings { mask_margin: long(margin), paste_margin: long(margin), ..Openings::default() };
        assert_eq!(opened(surface(shape.clone()), openings), [expected.clone(), expected], "{shape:?} {margin}");
    }
}

#[test]
fn t_fab_02_paste_shrinks_by_a_part_of_each_side() {
    let cases = [
        (rectangle(1.0, 2.0), 0.0, -0.1, opening("rectangle 0.8x1.6")),
        (rectangle(1.0, 2.0), -0.05, -0.1, opening("rectangle 0.7x1.5")),
        (PadShape::Oval { size: size(1.0, 2.0) }, 0.0, -0.1, opening("obround 0.8x1.6")),
        (round(1.0), 0.05, -0.1, opening("circle 0.9")),
        (rectangle(1.0, 2.0), 0.0, -0.5, Vec::new()),
    ];
    for (shape, margin, part, expected) in cases {
        let openings = Openings { paste_margin: long(margin), paste_ratio: ratio(part), ..Openings::default() };
        let [mask, paste] = opened(surface(shape.clone()), openings);
        assert_eq!(paste, expected, "{shape:?} {margin} {part}");
        assert_eq!(mask.len(), 1);
    }
}

#[test]
fn t_fab_02_a_pad_can_ask_for_its_own_openings() {
    let board = Openings {
        mask_margin: long(0.05),
        paste_margin: long(-0.05),
        paste_ratio: ratio(-0.1),
        ..Openings::default()
    };
    let cases = [
        (PadRules::default(), "circle 1.1", "circle 0.7"),
        (PadRules { mask_margin: Some(long(0.2)), ..PadRules::default() }, "circle 1.4", "circle 0.7"),
        (PadRules { mask_margin: Some(Length::ZERO), ..PadRules::default() }, "circle 1", "circle 0.7"),
        (PadRules { paste_margin: Some(long(0.0)), ..PadRules::default() }, "circle 1.1", "circle 0.8"),
        (PadRules { paste_ratio: Some(ratio(0.0)), ..PadRules::default() }, "circle 1.1", "circle 0.9"),
    ];
    for (rules, mask, paste) in cases {
        let pad = Pad { rules, ..surface(round(1.0)) };
        assert_eq!(opened(pad, board), [opening(mask), opening(paste)], "{rules:?}");
    }
}

/// Such a pad is drawn on purpose as the opening itself.
#[test]
fn t_fab_02_a_pad_without_copper_is_not_changed_by_margins() {
    let pad = pad(PadKind::Surface, round(1.0), &["F.Mask", "F.Paste"]);
    let openings = Openings { mask_margin: long(0.1), paste_margin: long(-0.1), ..Openings::default() };
    assert_eq!(opened(pad, openings), [opening("circle 1"), opening("circle 1")]);
}

#[test]
fn t_fab_02_rounded_openings_have_the_corners_that_kicad_gives_them() {
    let mut bench = Bench::new(2);
    bench.board.openings = Openings { mask_margin: long(0.1), paste_ratio: ratio(-0.1), ..Openings::default() };
    let rounded = PadShape::Rounded { size: size(1.0, 2.0), radius: long(0.25) };
    bench.place("R1", footprint(vec![surface(rectangle(1.0, 2.0))]), 0.0, 0.0);
    bench.place("R2", footprint(vec![surface(rounded)]), 10.0, 0.0);
    let package = bench.package();
    let mask = package.layer("F_Mask");
    // 1.2 by 2.2 mm with a radius of 0.1 mm, whose middle is at 0.5, 1.0.
    let cases =
        [(0.599, 1.0, true), (0.5, 1.099, true), (0.57, 1.07, true), (0.572, 1.072, false), (0.601, 0.0, false)];
    mask.check(&cases);
    // 1.2 by 2.2 mm with a radius of 0.35 mm, whose middle is at 0.25, 0.75.
    mask.check(&[(10.599, 0.75, true), (10.25, 1.099, true), (10.497, 0.997, true), (10.498, 0.998, false)]);
    // 0.8 by 1.6 mm. The radius shrinks like the smaller side, to 0.2 mm, and its middle is at 0.2, 0.6.
    let paste = package.layer("F_Paste");
    paste.check(&[(10.399, 0.6, true), (10.2, 0.799, true), (10.341, 0.741, true), (10.342, 0.742, false)]);
}

#[test]
fn t_fab_02_solder_mask_covers_vias_unless_the_board_says_otherwise() {
    let front = "Material: circle 0.7 at 5,5";
    let cases = [
        ([true, true], [vec![], vec![]]),
        ([false, true], [vec![front, "Material: circle 0.7 at 7,5"], vec![]]),
        ([true, false], [vec![], vec![front]]),
        ([false, false], [vec![front, "Material: circle 0.7 at 7,5"], vec![front]]),
    ];
    for (covers_vias, expected) in cases {
        let mut bench = Bench::new(4);
        bench.board.openings = Openings { mask_margin: long(0.05), covers_vias, ..Openings::default() };
        let through = via("GND", mm(5.0, 5.0));
        let blind = Via { to: CopperLayer::inner(1).unwrap(), at: mm(7.0, 5.0), ..Via::clone(&through) };
        let (inner, last) = (CopperLayer::inner(1).unwrap(), CopperLayer::inner(2).unwrap());
        let buried = Via { from: inner, to: last, at: mm(9.0, 5.0), ..Via::clone(&through) };
        bench.board.vias = vec![through, Arc::new(blind), Arc::new(buried)];
        let package = bench.package();
        assert_eq!(["F_Mask", "B_Mask"].map(|layer| package.layer(layer).described()), expected, "{covers_vias:?}");
        assert_eq!(package.layer("F_Paste").described(), [""; 0]);
    }
}

/// The pad is everything that is drawn together, and so are its openings.
#[test]
fn t_fab_02_openings_of_own_shapes_follow_the_whole_border() {
    let mut bench = Bench::new(2);
    bench.board.openings = Openings { mask_margin: long(0.1), paste_margin: long(-0.1), ..Openings::default() };
    bench.place("U1", footprint(vec![surface(disc_with_bar())]), 10.0, 10.0);
    let package = bench.package();
    let copper = [(9.81, 10.0, true), (9.79, 10.0, false), (11.99, 10.49, true), (12.01, 10.0, false)];
    package.layer("F_Cu").check(&copper);
    let grown = [
        (12.09, 10.0, true),
        (12.11, 10.0, false),
        (9.71, 10.0, true),
        (9.69, 10.0, false),
        (12.07, 10.57, true),
        (12.08, 10.58, false),
    ];
    package.layer("F_Mask").check(&grown);
    let shrunk = [
        (11.89, 10.39, true),
        (11.91, 10.0, false),
        (11.0, 10.41, false),
        (9.91, 10.0, true),
        (9.89, 10.0, false),
        (10.05, 10.3, false),
        // Belongs to neither the smaller disc nor the smaller bar.
        (10.08, 10.1, true),
        // Less than 0.1 mm from where the disc leaves the bar.
        (10.05, 10.12, false),
    ];
    package.layer("F_Paste").check(&shrunk);
}

/// The pen adds as much to the bar as the margin takes away. The half of it that lies on the bar must never cancel it
/// out.
#[test]
fn t_fab_02_openings_of_own_shapes_are_the_same_whichever_way_round_they_are_drawn() {
    let mut corners = [[0.0, -0.5], [2.0, -0.5], [2.0, 0.5], [0.0, 0.5]];
    for _ in 0..2 {
        let mut bench = Bench::new(2);
        bench.board.openings.paste_margin = long(-0.1);
        let shape = own_shape(0.4, vec![(polygon(&corners), 0.2, true)]);
        bench.place("U1", footprint(vec![surface(shape)]), 10.0, 10.0);
        let cases = [(11.0, 10.0, true), (11.0, 10.49, true), (11.0, 10.51, false), (11.99, 10.0, true)];
        bench.package().layer("F_Paste").check(&cases);
        corners.reverse();
    }
}

/// KiCad takes 10 % of 2 mm away everywhere, but at the upper and lower side of the base only 10 % of 1 mm.
#[test]
fn t_fab_02_the_base_of_an_own_shape_shrinks_by_a_part_of_each_side() {
    let head = polygon(&[[1.0, -1.0], [3.0, -1.0], [3.0, 1.0], [1.0, 1.0]]);
    let drawings = vec![PadDrawing { shape: head, width: Length::ZERO, filled: true }];
    let shape = PadShape::Custom { base: PadBase::Rectangle, size: size(2.0, 1.0), drawings };
    let mut bench = Bench::new(2);
    bench.board.openings.paste_ratio = ratio(-0.1);
    bench.place("U1", footprint(vec![surface(shape)]), 10.0, 10.0);
    let cases = [
        (10.0, 10.39, true),
        (10.0, 10.41, false),
        (9.21, 10.0, true),
        (9.19, 10.0, false),
        (12.0, 10.79, true),
        (12.0, 10.81, false),
        (12.79, 10.0, true),
        (12.81, 10.0, false),
    ];
    bench.package().layer("F_Paste").check(&cases);
}

/// A margin takes away at most half of the base, 0.2 mm here, as in KiCad.
#[test]
fn t_fab_02_the_base_of_an_own_shape_limits_how_far_the_mask_closes() {
    let mut bench = Bench::new(2);
    bench.board.openings.mask_margin = long(-0.4);
    bench.place("U1", footprint(vec![surface(disc_with_bar())]), 10.0, 10.0);
    let cases = [(11.79, 10.0, true), (11.81, 10.0, false), (11.0, 10.29, true), (11.0, 10.31, false)];
    bench.package().layer("F_Mask").check(&cases);
}

/// The paste keeps the hole of a ring, and its thin base disappears.
#[test]
fn t_fab_02_openings_of_a_ring_keep_its_hole() {
    let ring = Shape::Circle { center: Point::ORIGIN, radius: long(1.0) };
    let shape = own_shape(0.1, vec![(ring, 0.4, false)]);
    let mut bench = Bench::new(2);
    bench.board.openings.paste_margin = long(-0.1);
    bench.place("U1", footprint(vec![surface(shape)]), 10.0, 10.0);
    let paste = bench.package().layer("F_Paste");
    let on_axis = [(0.0, false), (0.5, false), (0.89, false), (0.92, true), (1.0, true), (1.08, true), (1.11, false)];
    for (distance, is_dark) in on_axis {
        let aside = distance / 2f64.sqrt();
        paste.check(&[(10.0 + distance, 10.0, is_dark), (10.0 - aside, 10.0 + aside, is_dark)]);
    }
    let Form::Flash { .. } = &paste.objects[0].form else { panic!("a pad is flashed") };
    assert_eq!(paste.objects.len(), 1);
}

/// Nothing keeps a project from asking for them, not even with pads as large as the model lets them be. They must not
/// take long either.
#[test]
fn t_fab_02_absurd_parts_of_a_pad_do_no_harm() {
    let of_every_kind = |scale: f64| {
        let size = size(scale, 2.0 * scale);
        let bar = polygon(&[[0.0, 0.0], [scale, 0.0], [scale, scale], [0.0, scale]]);
        [
            round(scale),
            PadShape::Rectangle { size },
            PadShape::Oval { size },
            PadShape::Rounded { size, radius: long(0.25 * scale) },
            own_shape(scale, vec![(bar, 0.0, true)]),
        ]
    };
    let start = Instant::now();
    for shape in [of_every_kind(1.0), of_every_kind(500.0)].concat() {
        for (part, count) in [(-1e9, 0), (1e9, 1)] {
            let mut bench = Bench::new(2);
            bench.board.openings.paste_ratio = ratio(part);
            bench.place("U1", footprint(vec![surface(shape.clone())]), 10.0, 10.0);
            assert_eq!(bench.package().layer("F_Paste").objects.len(), count, "{part} of {shape:?}");
        }
    }
    assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());
}
