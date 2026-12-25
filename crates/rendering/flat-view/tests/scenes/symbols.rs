use std::sync::Arc;

use allsmith_electronics_model::{testing::Sample, *};
use allsmith_electronics_state::PageItem;
use allsmith_flat_view::page;

use crate::support::{
    around, assert_near, assert_reads, items, mm, names,
    pages::{PEN, caption, component, first_page, pen_strokes, state, symbol},
    piece, strokes,
};

/// Every way to turn and mirror a symbol.
fn positions() -> impl Iterator<Item = (Turn, bool)> {
    let turns = [Turn::None, Turn::Quarter, Turn::Half, Turn::ThreeQuarters];
    turns.into_iter().flat_map(|turn| [(turn, false), (turn, true)])
}

#[test]
fn texts_of_symbols_stay_readable_in_every_position() {
    for (turn, mirrored) in positions() {
        for (horizontal, vertical) in [
            (Horizontal::Left, Vertical::Bottom),
            (Horizontal::Right, Vertical::Top),
            (Horizontal::Center, Vertical::Center),
        ] {
            let mut sample = Sample::new().with("R", &["R1"]);
            let style = TextStyle { horizontal, vertical, ..TextStyle::PAGE };
            let place = TextPlace { at: mm(5.0, 3.0), angle: Angle::ZERO, style, hidden: false };
            let r = symbol(&mut sample, "R");
            r.reference_text = place;
            r.units[0].texts.push(SymbolText { text: "R1".into(), place });
            let unit = &mut component(&mut sample, "R1").units[0];
            (unit.at, unit.turn, unit.mirrored) = (mm(50.0, 50.0), turn, mirrored);
            let frame = unit.frame();
            let scene = first_page(&sample);
            let item = PageItem::Unit { component: sample.id_of("R1"), unit: 1 }.to_string();
            let reference = caption(&sample, Caption::Reference, "R1", 1);
            let drawn = strokes(piece(&scene, "symbols/references"), &reference);
            let case = format!("{turn:?}, mirrored: {mirrored}, {horizontal:?} {vertical:?}");

            // It covers what the text would cover that is turned and mirrored with the symbol.
            let turned: Vec<Patch> = place.patches("R1").iter().map(|patch| patch.placed(&frame)).collect();
            let covered = Bounds::around(&turned).unwrap();
            let ([x1, y1], [x2, y2]) = (covered.min.mm(), covered.max.mm());
            let found = around(&drawn);
            let is_same = found.iter().zip([x1, y1, x2, y2]).all(|(a, b)| (a - b).abs() < 0.15);
            assert!(is_same, "{case}: {found:?} instead of {:?}", [x1, y1, x2, y2]);

            // Its letters are those of a text that reads to the right, or upwards when it is turned.
            let is_upright = matches!(turn, Turn::Quarter | Turn::ThreeQuarters);
            let angle = Angle::from_degrees(if is_upright { 90 } else { 0 });
            assert_reads(&drawn, "R1", angle, style);
            assert_eq!(strokes(piece(&scene, "symbols/texts"), &item), drawn, "{case}: texts follow the same rule");
        }
    }
}

#[test]
fn a_unit_can_have_its_texts_at_places_of_their_own() {
    let style = TextStyle { horizontal: Horizontal::Left, ..TextStyle::PAGE };
    let place = |at: Point, degrees: i32| TextPlace { at, angle: Angle::from_degrees(degrees), style, hidden: false };
    let (reference, value) = (place(mm(7.0, 3.0), 0), place(mm(-4.0, -6.0), 90));
    for (turn, mirrored) in positions() {
        let mut in_symbol = Sample::new().with("R", &["R1"]);
        let resistor = component(&mut in_symbol, "R1");
        resistor.value = "10k".into();
        (resistor.units[0].turn, resistor.units[0].mirrored) = (turn, mirrored);
        let mut in_unit = in_symbol.clone();
        let r = symbol(&mut in_symbol, "R");
        (r.reference_text, r.value_text) = (reference, value);
        let unit = &mut component(&mut in_unit, "R1").units[0];
        (unit.reference_text, unit.value_text) = (Some(reference), Some(value));
        assert_eq!(first_page(&in_unit), first_page(&in_symbol), "{turn:?}, mirrored: {mirrored}");
    }
}

#[test]
fn a_place_of_its_own_decides_whether_a_text_is_hidden() {
    for (is_hidden_in_symbol, is_hidden_in_unit) in [(false, true), (true, false)] {
        let mut sample = Sample::new().with("R", &["R1", "R2"]);
        let r = symbol(&mut sample, "R");
        r.reference_text.hidden = is_hidden_in_symbol;
        let moved = TextPlace { hidden: is_hidden_in_unit, ..r.reference_text };
        component(&mut sample, "R1").units[0].reference_text = Some(moved);
        let shown = if is_hidden_in_unit { "R2" } else { "R1" };
        let item = caption(&sample, Caption::Reference, shown, 1);
        assert_eq!(items(piece(&first_page(&sample), "symbols/references")), [item]);
    }
}

#[test]
fn t_flat_05_the_reference_and_the_value_of_every_unit_have_names_of_their_own() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    let r = symbol(&mut sample, "R");
    r.units.push(r.units[0].clone());
    let hidden = TextPlace { hidden: true, ..r.value_text };
    let first = component(&mut sample, "R1");
    first.value = "10k".into();
    first.units.push(UnitPlace { unit: 2, value_text: Some(hidden), ..first.units[0] });
    component(&mut sample, "R2").value = "47k".into();
    let scene = first_page(&sample);
    for (kind, name, units) in [
        (Caption::Reference, "symbols/references", vec![("R1", 1), ("R1", 2), ("R2", 1)]),
        (Caption::Value, "symbols/values", vec![("R1", 1), ("R2", 1)]),
    ] {
        let expected: Vec<_> = units.into_iter().map(|(owner, unit)| caption(&sample, kind, owner, unit)).collect();
        assert_eq!(items(piece(&scene, name)), expected, "{kind}");
    }
    let of_unit = PageItem::Unit { component: sample.id_of("R1"), unit: 1 }.to_string();
    assert!(items(piece(&scene, "symbols/lines")).contains(&of_unit.as_str()));
}

#[test]
fn a_component_that_is_not_fitted_is_pale_and_crossed_out() {
    let mut sample = Sample::new().with("C", &["C1"]);
    component(&mut sample, "C1").fitted = false;
    let scene = first_page(&sample);
    assert_eq!(piece(&scene, "symbols/lines (not fitted)").color, [156, 155, 153, 255]);
    assert_eq!(piece(&scene, "symbols/bodies (not fitted)").color, [235, 234, 232, 255]);
    assert_eq!(piece(&scene, "symbols/not fitted").color, [224, 44, 47, 255]);
}

#[test]
fn the_mark_over_a_symbol_reaches_a_little_beyond_its_body() {
    // The pins reach 3.8862 mm from the middle. Of what they have beyond the body, the cross takes 60 percent, and half
    // as much to the sides.
    let cases = [
        ("a body", true, 1.143 + 0.36576, 2.667 + 0.73152),
        ("only pins, which begin 2.54 mm from the middle", false, 0.40386, 2.54 + 0.80772),
    ];
    for (name, has_body, x, y) in cases {
        let mut sample = Sample::new().with("C", &["C1"]);
        component(&mut sample, "C1").fitted = false;
        if !has_body {
            symbol(&mut sample, "C").units[0].drawings.clear();
        }
        let item = PageItem::Unit { component: sample.id_of("C1"), unit: 1 }.to_string();
        let expected =
            [[25.4 - x, 101.6 - y, 25.4 + x, 101.6 + y, 0.4572], [25.4 + x, 101.6 - y, 25.4 - x, 101.6 + y, 0.4572]];
        println!("{name}");
        assert_near(&strokes(piece(&first_page(&sample), "symbols/not fitted"), &item), &expected);
    }
}

#[test]
fn units_are_told_apart_by_a_letter_or_their_name() {
    for (unit, shown) in [(1, "A"), (2, "PWR"), (26, "Z"), (27, "AA"), (28, "AB")] {
        let mut sample = Sample::new().with("R", &["R1"]);
        let r = symbol(&mut sample, "R");
        r.units = vec![r.units[0].clone(); 28];
        r.units[1].name = "PWR".into();
        component(&mut sample, "R1").units[0].unit = unit;
        let scene = first_page(&sample);
        let item = caption(&sample, Caption::Reference, "R1", unit);
        let mut place = sample.symbol("R").reference_text;
        place.at += mm(25.4, 101.6);
        let expected = place.patches(&format!("R1{shown}"));
        let expected = expected.iter().map(|patch| {
            let ([x1, y1], [x2, y2]) = (patch.core[0].mm(), patch.core[patch.core.len() - 1].mm());
            [x1, y1, x2, y2, patch.radius as f64 * 2e-6]
        });
        assert_near(&strokes(piece(&scene, "symbols/references"), &item), &expected.collect::<Vec<_>>());
    }
}

#[test]
fn a_symbol_that_is_missing_leaves_a_box_with_the_reference() {
    let sample = Sample::new().with("R", &["R1"]);
    let mut without_symbol = state(&sample);
    without_symbol.symbols.clear();
    let mut without_unit = sample.clone();
    component(&mut without_unit, "R1").units[0].unit = 7;
    let mut without_supply = Sample::new();
    let supply = Supply {
        id: SupplyId::new(),
        symbol: SymbolId::new(),
        net: "R1".into(),
        at: mm(25.4, 101.6),
        turn: Turn::None,
        mirrored: false,
    };
    without_supply.page().supplies.push(Arc::new(supply.clone()));
    let unit = |unit: u16| PageItem::Unit { component: sample.id_of("R1"), unit }.to_string();
    let cases = [
        (without_symbol, unit(1)),
        (state(&without_unit), unit(7)),
        (state(&without_supply), PageItem::Supply(supply.id).to_string()),
    ];
    for (state, item) in cases {
        let scene = page(&state, state.circuit.pages[0].id).unwrap();
        let (left, bottom, right, top) = (20.32, 96.52, 30.48, 106.68);
        let sides = [
            [left, bottom, right, bottom, PEN],
            [right, bottom, right, top, PEN],
            [right, top, left, top, PEN],
            [left, top, left, bottom, PEN],
        ];
        assert_near(&strokes(piece(&scene, "symbols/lines"), &item), &sides);
        assert_eq!(strokes(piece(&scene, "symbols/texts"), &item).len(), pen_strokes("R1"));
        assert_eq!(names(&scene), ["paper", "symbols/bodies", "symbols/lines", "symbols/texts"]);
    }
}

#[test]
fn a_mark_among_the_supplies_shows_its_own_name() {
    let mut sample = Sample::new();
    let flag = symbol(&mut sample, "GND");
    flag.value = "PWR_FLAG".into();
    flag.units[0].pins[0].kind = PinKind::PowerOutput;
    let supply = Supply {
        id: SupplyId::new(),
        symbol: sample.symbol("GND").id,
        net: "GND".into(),
        at: mm(50.0, 50.0),
        turn: Turn::None,
        mirrored: false,
    };
    sample.page().supplies.push(Arc::new(supply.clone()));
    let drawn = strokes(piece(&first_page(&sample), "symbols/values"), &PageItem::Supply(supply.id).to_string());
    assert_eq!(drawn.len(), pen_strokes("PWR_FLAG"));
}

#[test]
fn fills_and_widths_follow_the_symbol() {
    let mut sample = Sample::new().with("R", &["R1"]);
    let square = Shape::Rectangle { from: mm(-1.0, -1.0), to: mm(1.0, 1.0) };
    let drawing = |width: i64, fill| SymbolDrawing { shape: square.clone(), width: Length::from_um(width), fill };
    let drawings = vec![drawing(0, SymbolFill::None), drawing(500, SymbolFill::Solid), drawing(0, SymbolFill::Body)];
    symbol(&mut sample, "R").units[0] = SymbolUnit { drawings, ..SymbolUnit::default() };
    let scene = first_page(&sample);
    let lines = piece(&scene, "symbols/lines");
    let widths: Vec<f32> = lines.strokes.iter().map(|[.., width]| *width).collect();
    assert_eq!(widths, [[0.1524; 4], [0.5; 4], [0.1524; 4]].concat());
    assert_eq!((lines.triangles.len(), piece(&scene, "symbols/bodies").triangles.len()), (2, 2));
}
