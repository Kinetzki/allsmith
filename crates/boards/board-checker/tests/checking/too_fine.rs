//! What is finer than a manufacturer can make it (D124). Here that is 0.16 mm outside and 0.09 mm inside.

use std::sync::Arc;

use allsmith_board_checker::{TooFine, finer_than};
use allsmith_copper_geometry::testing::{
    Scene, footprint, long, mm, pad, placed, polygon, rectangle, round, size, surface_pad,
};
use allsmith_electronics_model::{
    Angle, AreaId, AreaKind, BoardText, CopperLayer, Footprint, LayerDrawing, LayerText, Length, MarkId, NetName, Pad,
    PadKind, PadRules, PadShape, Shape, Side, TextPlace, TextStyle, ViaRings,
};
use allsmith_electronics_state::{BoardItem, BoardRule, FilledArea, PlacedFootprint, Severity};

use crate::support::{at, filled, last_footprint, last_track, region, sizes, state_with, texts};

const OUTSIDE: f64 = 0.16;
const INSIDE: f64 = 0.09;

fn found(scene: &Scene) -> TooFine {
    found_with(scene, Vec::new(), [OUTSIDE, INSIDE])
}

fn found_with(scene: &Scene, areas: Vec<Arc<FilledArea>>, [outside, inside]: [f64; 2]) -> TooFine {
    let (state, copper) = state_with(scene, areas);
    let least = |layer: CopperLayer| -> Length { long(if layer.side().is_some() { outside } else { inside }) };
    finer_than(&state, &copper, &least)
}

/// Two tracks side by side, each 0.2 mm wide, with this much between them.
fn side_by_side(scene: &mut Scene, layer: &str, y: f64, gap: f64) -> [BoardItem; 2] {
    let lower = scene.track_of("GND", layer, at(10.0, y), at(20.0, y));
    [lower, scene.track_of("VCC", layer, at(10.0, y + 0.2 + gap), at(20.0, y + 0.2 + gap))]
}

#[test]
fn t_drc_11_a_track_is_too_narrow_from_two_micrometres_on() {
    for (layer, needed) in [("F.Cu", OUTSIDE), ("In1.Cu", INSIDE), ("B.Cu", OUTSIDE)] {
        for (width, is_found) in [(needed, false), (needed - 0.001, false), (needed - 0.002, true)] {
            let mut scene = Scene::new(4);
            let track = scene.track_of("GND", layer, at(10.0, 5.0), at(20.0, 5.0));
            last_track(&mut scene).width = long(width);
            let TooFine { total, worst } = found(&scene);
            assert_eq!((total, worst.len()), (usize::from(is_found), usize::from(is_found)), "{layer}, {width}");
            for problem in worst {
                assert_eq!((problem.rule, problem.severity), (BoardRule::TrackWidth, Severity::Warning));
                assert_eq!((&*problem.items, problem.at), (&[track][..], at(15.0, 5.0)));
                assert_eq!(problem.layer, Some(layer.parse().unwrap()));
                assert_eq!(problem.sizes, Some(sizes(width, needed)));
                let text = format!("the track of GND is {width} mm wide, but at least {needed} mm are needed");
                assert_eq!(problem.text, text);
            }
        }
    }
}

#[test]
fn t_drc_11_a_gap_is_too_narrow_from_two_micrometres_on() {
    for (layer, needed) in [("F.Cu", OUTSIDE), ("In1.Cu", INSIDE), ("B.Cu", OUTSIDE)] {
        for (gap, is_found) in [(needed, false), (needed - 0.001, false), (needed - 0.002, true)] {
            let mut scene = Scene::new(4);
            let mut tracks = side_by_side(&mut scene, layer, 5.0, gap);
            tracks.sort();
            let TooFine { total, worst } = found(&scene);
            assert_eq!(total, usize::from(is_found), "{layer}, {gap}");
            for problem in worst {
                assert_eq!((problem.rule, problem.severity), (BoardRule::Clearance, Severity::Warning));
                assert_eq!((&*problem.items, problem.layer), (&tracks[..], Some(layer.parse().unwrap())));
                assert_eq!(problem.sizes, Some(sizes(gap, needed)));
                assert!(
                    problem
                        .text
                        .ends_with(&format!("is {gap} mm away from the track of VCC, but {needed} mm are needed"))
                        || problem
                            .text
                            .ends_with(&format!("is {gap} mm away from the track of GND, but {needed} mm are needed")),
                    "{}",
                    problem.text
                );
            }
        }
    }
}

#[test]
fn t_drc_11_the_rules_of_the_board_play_no_part() {
    let mut scene = Scene::new(2);
    scene.board.rules.minimum.clearance = long(1.0);
    scene.board.rules.minimum.track_width = long(1.0);
    side_by_side(&mut scene, "F.Cu", 5.0, 0.3);
    assert_eq!(found(&scene).total, 0, "too near for the board only");

    let mut scene = Scene::new(2);
    scene.board.rules.minimum.track_width = long(0.05);
    scene.board.rules.default.clearance = long(0.05);
    side_by_side(&mut scene, "F.Cu", 5.0, 0.1);
    let own = PadRules { clearance: Some(long(0.05)), ..PadRules::default() };
    scene.pad(Pad { rules: own, ..surface_pad(round(1.0)) }, [30.0, 30.0], Side::Front);
    scene.track_of("GND", "F.Cu", at(30.0, 30.7), at(40.0, 30.7));
    assert_eq!(found(&scene).total, 2, "fine for the board, and for a pad with a distance of its own");
}

#[test]
fn t_drc_11_what_lies_on_several_layers_counts_where_the_copper_is_thickest() {
    let vias = |gap: f64, layers: [&str; 2], least: [f64; 2]| {
        let mut scene = Scene::new(4);
        scene.via_of("GND", [10.0, 10.0], layers[0], layers[1]);
        scene.via_of("VCC", [10.6 + gap, 10.0], layers[0], layers[1]);
        let worst = found_with(&scene, Vec::new(), least).worst;
        let [problem] = &worst[..] else { return None };
        Some((problem.layer.unwrap().to_string(), problem.sizes.unwrap().needed.mm()))
    };
    let on = |layer: &str, needed: f64| Some((layer.to_owned(), needed));
    let through = ["F.Cu", "B.Cu"];
    assert_eq!(vias(0.12, through, [OUTSIDE, INSIDE]), on("F.Cu", OUTSIDE));
    assert_eq!(vias(0.12, through, [INSIDE, OUTSIDE]), on("In1.Cu", OUTSIDE));
    assert_eq!(vias(0.12, ["In1.Cu", "In2.Cu"], [OUTSIDE, INSIDE]), None);
    assert_eq!(vias(0.08, ["In1.Cu", "B.Cu"], [OUTSIDE, INSIDE]), on("B.Cu", OUTSIDE));

    let mut scene = Scene::new(4);
    scene.via_of("GND", [10.0, 10.0], "F.Cu", "B.Cu");
    scene.with_rings(ViaRings::JoinedAndEnds);
    scene.track_of("VCC", "In1.Cu", at(10.36, 5.0), at(10.36, 15.0));
    assert_eq!(found(&scene).total, 0, "without a ring there is no copper");
}

#[test]
fn t_drc_11_copper_that_belongs_together_has_no_gap() {
    let mut scene = Scene::new(2);
    scene.track_of("GND", "F.Cu", at(10.0, 5.0), at(20.0, 5.0));
    scene.track_of("GND", "F.Cu", at(10.0, 5.3), at(20.0, 5.3));
    scene.track_of("VCC", "F.Cu", at(10.0, 9.0), at(20.0, 9.0));
    scene.track_of("GND", "F.Cu", at(15.0, 8.0), at(15.0, 10.0));
    assert_eq!(found(&scene).total, 0, "one net, and two that touch");

    let square = |x: f64, number: &str| Pad {
        number: number.into(),
        at: mm(x, 0.0),
        ..surface_pad(PadShape::Rectangle { size: size(1.0, 1.0) })
    };
    let nets = vec![Some(NetName::new("AGND")), Some(NetName::new("GND"))];
    let mut pads = footprint(vec![square(-0.55, "1"), square(0.55, "2")]);
    scene.footprint(PlacedFootprint { nets: nets.clone(), ..placed(pads.clone(), mm(40.0, 10.0), 0, Side::Front) });
    let texts_of = |scene: &Scene| texts(&found(scene).worst).into_iter().map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(texts_of(&scene), ["pad 1 of X1 (AGND) is 0.1 mm away from pad 2 of X1 (GND), but 0.16 mm are needed"]);
    last_footprint(&mut scene).is_placed = false;
    assert_eq!(texts_of(&scene), [""; 0], "it lies beside the board");
    pads.net_ties.push(vec!["1".into(), "2".into()]);
    scene.footprint(PlacedFootprint { nets, ..placed(pads, mm(40.0, 20.0), 0, Side::Front) });
    assert_eq!(texts_of(&scene), [""; 0], "its footprint joins them");
}

#[test]
fn t_drc_11_lines_and_texts_in_copper_are_as_narrow_as_their_pen() {
    let mut scene = Scene::new(2);
    let line = |y: f64| Shape::Lines { points: vec![mm(10.0, y), mm(20.0, y), mm(20.0, y + 1.0)] };
    scene.drawing("F.Cu", line(5.0), 0.1, false);
    scene.drawing("F.Cu", line(10.0), 0.16, false);
    scene.drawing("F.SilkS", line(15.0), 0.1, false);
    scene.drawing("F.Cu", polygon(&rectangle([10.0, 20.0], [20.0, 25.0])), 0.05, true);
    scene.pad(surface_pad(PadShape::Oval { size: size(0.1, 1.0) }), [40.0, 5.0], Side::Front);
    assert_eq!(
        texts(&found(&scene).worst),
        ["the drawing of SDA has lines that are 0.1 mm wide, but at least 0.16 mm are needed"]
    );

    let mut scene = Scene::new(2);
    let style = TextStyle { pen: long(0.12), ..TextStyle::BOARD };
    let place = TextPlace { at: mm(10.0, 10.0), angle: Angle::ZERO, style, hidden: false };
    let text = LayerText { layer: "B.Cu".parse().unwrap(), text: "Rev 2".into(), place };
    scene.board.texts.push(Arc::new(BoardText { id: MarkId::new(), text }));
    let drawn = |width: f64, y: f64| LayerDrawing {
        layer: "F.Cu".parse().unwrap(),
        shape: Shape::Lines { points: vec![mm(-1.0, y), mm(1.0, y)] },
        width: long(width),
        filled: false,
    };
    let logo = [drawn(0.14, 0.0), drawn(0.04, 1.0), drawn(0.08, 2.0)];
    let logo = Footprint { drawings: logo.into(), ..footprint(Vec::new()) };
    scene.footprint(placed(logo, mm(40.0, 40.0), 0, Side::Front));
    let expected = [
        "a drawing of X1 has lines that are 0.04 mm wide, but at least 0.16 mm are needed",
        "the text \"Rev 2\" has lines that are 0.12 mm wide, but at least 0.16 mm are needed",
    ];
    assert_eq!(texts(&found(&scene).worst), expected, "one mistake for each item, where it is worst");
}

#[test]
fn t_drc_11_an_area_is_one_mistake_shown_where_it_is_worst() {
    let mut scene = Scene::new(4);
    let area = scene.area_of("GND", &["F.Cu", "In1.Cu"], &rectangle([10.0, 10.0], [30.0, 30.0])).clone();
    let pads = [("VCC", 12.0, 0.15), ("SDA", 16.0, 0.12), ("GND", 20.0, 0.05), ("SCL", 24.0, 0.16)];
    let holes = pads.map(|(net, x, gap)| {
        let through = pad(PadKind::Through, mm(0.0, 0.0), PadShape::Rectangle { size: size(1.0, 1.0) }, &["*.Cu"]);
        scene.pad_of(net, through, [x, 20.0], Side::Front);
        rectangle([x - 0.5 - gap, 19.5 - gap], [x + 0.5 + gap, 20.5 + gap])
    });
    let holes: Vec<&[[f64; 2]]> = holes.iter().map(|hole| &hole[..]).collect();
    let copper = region(&rectangle([10.0, 10.0], [30.0, 30.0]), &holes);
    let areas = vec![filled(&area, "F.Cu", vec![copper.clone()]), filled(&area, "In1.Cu", vec![copper])];

    let TooFine { total, worst } = found_with(&scene, areas.clone(), [OUTSIDE, INSIDE]);
    assert_eq!(total, 1);
    let expected = "the copper area of GND is 0.12 mm away from pad 1 of X1 (SDA), but 0.16 mm are needed";
    assert_eq!((&*worst[0].text, worst[0].sizes), (expected, Some(sizes(0.12, OUTSIDE))));
    assert_eq!((worst[0].rule, worst[0].items[0]), (BoardRule::Clearance, BoardItem::Area(area.id)));
    let [x, y] = worst[0].at.into();
    assert!((15.38..=16.62).contains(&x) && (19.38..=20.62).contains(&y), "around that pad: {x}, {y}");

    for (least, expected) in [([OUTSIDE, 0.13], "F.Cu"), ([0.13, OUTSIDE], "In1.Cu")] {
        let found = found_with(&scene, areas.clone(), least);
        assert_eq!((found.total, found.worst[0].layer), (1, Some(expected.parse().unwrap())));
    }
}

#[test]
fn t_drc_11_whatever_is_corrected_as_a_whole_counts_once() {
    let mut scene = Scene::new(2);
    let mut piece = |net: &str, [from, to]: [f64; 2], width: f64| {
        scene.track_of(net, "F.Cu", at(from, 5.0), at(to, 5.0));
        last_track(&mut scene).width = long(width);
    };
    piece("GND", [10.0, 20.0], 0.12);
    piece("GND", [20.0, 30.0], 0.1);
    piece("GND", [30.0, 40.0], 0.14);
    piece("VCC", [50.0, 60.0], 0.15);
    let of_tracks = [
        "the track of GND is 0.1 mm wide, but at least 0.16 mm are needed",
        "the track of VCC is 0.15 mm wide, but at least 0.16 mm are needed",
    ];
    assert_eq!(texts(&found(&scene).worst), of_tracks, "a track with all its pieces");
    let mut unnamed = |x: f64| {
        scene.track_of("", "F.Cu", at(x, 15.0), at(x + 5.0, 15.0));
        let track = last_track(&mut scene);
        (track.width, track.net) = (long(0.12), None);
    };
    unnamed(10.0);
    unnamed(20.0);
    assert_eq!(found(&scene).total, 4, "nobody knows that these two belong together");

    let mut scene = Scene::new(2);
    side_by_side(&mut scene, "F.Cu", 5.0, 0.12);
    side_by_side(&mut scene, "B.Cu", 5.0, 0.1);
    scene.via_of("GND", [30.0, 5.0], "F.Cu", "B.Cu");
    scene.track_of("VCC", "F.Cu", at(30.55, 4.0), at(30.55, 6.0));
    let TooFine { total, worst } = found(&scene);
    assert_eq!((total, worst[0].sizes), (1, Some(sizes(0.1, OUTSIDE))), "two nets that come near in three places");

    let mut scene = Scene::new(2);
    let row = |gap: f64| {
        (0..6).map(move |index| {
            let shape = PadShape::Rectangle { size: size(0.3, 1.0) };
            Pad { number: format!("{index}"), at: mm((0.3 + gap) * f64::from(index), 0.0), ..surface_pad(shape) }
        })
    };
    let nets = |of: &str| (0..6).map(|index| Some(NetName::new(&format!("{of}{index}")))).collect::<Vec<_>>();
    let line = |width: f64| LayerDrawing {
        layer: "F.Cu".parse().unwrap(),
        shape: Shape::Lines { points: vec![mm(0.0, 3.0), mm(2.0, 3.0)] },
        width: long(width),
        filled: false,
    };
    for (y, of, gap, width) in [(10.0, "A", 0.14, 0.2), (20.0, "B", 0.12, 0.15)] {
        let own = Footprint { drawings: [line(width)].into(), ..footprint(row(gap).collect()) };
        scene.footprint(PlacedFootprint { nets: nets(of), ..placed(own, mm(10.0, y), 0, Side::Front) });
    }
    let expected = [
        (BoardRule::Clearance, Some(sizes(0.12, OUTSIDE))),
        (BoardRule::Clearance, Some(sizes(0.14, OUTSIDE))),
        (BoardRule::TrackWidth, Some(sizes(0.15, OUTSIDE))),
    ];
    let found = found(&scene).worst.into_iter().map(|problem| (problem.rule, problem.sizes));
    assert_eq!(found.collect::<Vec<_>>(), expected, "a component with all its pads, and its lines for themselves");
}

#[test]
fn t_drc_11_two_areas_leave_a_gap_between_them_unless_they_are_one_net() {
    let gaps = |net: &str, layer: &str, gap: f64| {
        let mut scene = Scene::new(4);
        let [left, right] = [rectangle([10.0, 10.0], [20.0, 20.0]), rectangle([20.0 + gap, 5.0], [30.0, 25.0])];
        let first = scene.area_of("GND", &["*.Cu"], &left).clone();
        let second = scene.area_of(net, &["*.Cu"], &right).clone();
        let areas =
            vec![filled(&first, "F.Cu", vec![region(&left, &[])]), filled(&second, layer, vec![region(&right, &[])])];
        let worst = found_with(&scene, areas, [OUTSIDE, INSIDE]).worst;
        let ids = [first.id, second.id];
        worst
            .into_iter()
            .map(|problem| (problem.text.clone(), problem.items == ids.map(BoardItem::Area)))
            .collect::<Vec<_>>()
    };
    let text = "the copper area of GND is 0.1 mm away from the copper area of VCC, but 0.16 mm are needed";
    assert_eq!(gaps("VCC", "F.Cu", 0.1), [(text.to_owned(), true)]);
    assert_eq!(gaps("VCC", "F.Cu", 0.16), []);
    assert_eq!(gaps("VCC", "F.Cu", 0.0), [], "where they touch, there is no gap");
    assert_eq!(gaps("VCC", "B.Cu", 0.1), []);
    assert_eq!(gaps("GND", "F.Cu", 0.1), []);
}

#[test]
fn t_drc_11_an_area_runs_over_what_joins_its_net_with_another() {
    let texts_with = |net_ties: Vec<Vec<String>>| {
        let pads = [("1", -2.0), ("2", 2.0)].map(|(number, x)| Pad {
            number: number.into(),
            at: mm(x, 0.0),
            ..surface_pad(PadShape::Rectangle { size: size(0.4, 0.4) })
        });
        let arch = LayerDrawing {
            layer: "F.Cu".parse().unwrap(),
            shape: Shape::Lines { points: vec![mm(-2.0, 0.0), mm(-2.0, 2.0), mm(2.0, 2.0), mm(2.0, 0.0)] },
            width: long(0.5),
            filled: false,
        };
        let own = Footprint { drawings: [arch].into(), net_ties, ..footprint(pads.to_vec()) };
        let nets = ["AGND", "GND"].map(|net| Some(NetName::new(net))).to_vec();
        let mut scene = Scene::new(2);
        scene.footprint(PlacedFootprint { nets, ..placed(own, mm(20.0, 20.0), 0, Side::Front) });
        let around = rectangle([18.35, 15.0], [25.0, 25.0]);
        let area = scene.area_of("GND", &["F.Cu"], &around).clone();
        let areas = vec![filled(&area, "F.Cu", vec![region(&around, &[])])];
        let worst = found_with(&scene, areas, [OUTSIDE, INSIDE]).worst;
        worst.into_iter().map(|problem| problem.text).collect::<Vec<_>>()
    };
    let of_drawing = "the copper area of GND is 0.1 mm away from a drawing of X1, but 0.16 mm are needed";
    assert_eq!(texts_with(Vec::new()), [of_drawing]);
    let of_pad = "the copper area of GND is 0.15 mm away from pad 1 of X1 (AGND), but 0.16 mm are needed";
    assert_eq!(texts_with(vec![vec!["1".into(), "2".into()]]), [of_pad]);
}

#[test]
fn t_drc_11_an_area_may_get_as_narrow_as_its_own_rule_says() {
    let mut scene = Scene::new(4);
    let mut area = |net: &str, layers: &[&str], width: f64| -> AreaId {
        let area = scene.area_of(net, layers, &rectangle([10.0, 10.0], [20.0, 20.0]));
        let AreaKind::Copper { fill, .. } = &mut area.kind else { panic!("it is a copper area") };
        fill.min_width = long(width);
        area.id
    };
    let narrow = area("GND", &["In1.Cu", "B.Cu"], 0.1);
    area("VCC", &["In1.Cu"], 0.1);
    area("SDA", &["F.Cu"], 0.16);
    let TooFine { total, worst } = found(&scene);
    assert_eq!((total, &*worst[0].items), (1, &[BoardItem::Area(narrow)][..]));
    let expected = "the copper area of GND may get as narrow as 0.1 mm, but at least 0.16 mm are needed";
    assert_eq!((&*worst[0].text, worst[0].layer), (expected, Some("B.Cu".parse().unwrap())));
}

#[test]
fn t_drc_11_the_worst_come_first_and_twenty_of_them_are_named() {
    let mut scene = Scene::new(4);
    for step in 0..24 {
        let (y, gap) = (f64::from(step), 0.15 - 0.004 * f64::from(step));
        scene.track_of(&format!("A{step}"), "F.Cu", at(10.0, y), at(20.0, y));
        scene.track_of(&format!("B{step}"), "F.Cu", at(10.0, y + 0.2 + gap), at(20.0, y + 0.2 + gap));
    }
    // 0.058 of 0.16 mm is the worst of them, and 0.03 of 0.09 mm is worse than that.
    side_by_side(&mut scene, "In1.Cu", 0.0, 0.03);
    let TooFine { total, worst } = found(&scene);
    assert_eq!((total, worst.len()), (25, 20));
    let measured: Vec<_> = worst.iter().map(|problem| problem.sizes.unwrap().measured).collect();
    let expected = [0.03].into_iter().chain((0..19).map(|step| 0.058 + 0.004 * f64::from(step)));
    assert_eq!(measured, expected.map(long).collect::<Vec<_>>());
}

#[test]
fn t_drc_11_a_board_where_everything_touches_is_soon_given_up() {
    let mut scene = Scene::new(2);
    for net in 0..150 {
        let x = 10.0 + 0.01 * f64::from(net);
        scene.track_of(&format!("N{net}"), "F.Cu", at(x, 10.0), at(20.0 - x, 30.0));
    }
    side_by_side(&mut scene, "F.Cu", 50.0, 0.1);
    assert_eq!(found(&scene).total, 0, "nobody gets as far as the last two");
}
