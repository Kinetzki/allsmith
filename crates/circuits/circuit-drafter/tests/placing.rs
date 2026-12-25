//! New components find their places on a page.

mod common;

use std::sync::Arc;

use allsmith_circuit_drafter::NewComponent;
use allsmith_electronics_model::{testing::Sample, *};

use common::*;

fn text(words: &str, at: Point) -> Arc<PageText> {
    let style = TextStyle::plain(Length::from_um(5_000), Length::from_um(500));
    let place = TextPlace { at, angle: Angle::ZERO, style, hidden: false };
    Arc::new(PageText { id: MarkId::new(), text: words.into(), place })
}

#[test]
fn t_draft_01_new_components_lie_on_the_grid_and_overlap_nothing() {
    let with_wires_and_texts = || {
        let mut bench = Bench::empty();
        let page = bench.page();
        page.wires = vec![
            wire((20_000, 190_000), (120_000, 150_000)),
            wire((120_000, 150_000), (120_000, 100_000)),
            wire((60_960, 60_960), (200_660, 60_960)),
        ];
        page.texts = vec![text("Power", Point::um(200_000, 180_000)), text("Sensors", Point::um(60_000, 90_000))];
        bench
    };
    let with_symbols_and_names = || {
        let mut bench = Bench::new(Sample::new().with("MCU", &["U1", "U2"]).connect("RESET_OF_ALL", &[("U1", "1")]));
        let supply = bench.project.symbols.iter().find(|symbol| symbol.name == "GND").unwrap().id;
        let at = |x, y| Point::um(x, y);
        let supply = |at, turn| {
            Arc::new(Supply { id: SupplyId::new(), symbol: supply, net: "GND".into(), at, turn, mirrored: false })
        };
        let label = |at, turn| Arc::new(Label { id: LabelId::new(), net: "A_LONG_NAME".into(), at, turn });
        let page = bench.page();
        page.supplies = vec![supply(at(40_640, 180_340), Turn::None), supply(at(152_400, 154_940), Turn::Quarter)];
        page.labels = vec![label(at(76_200, 187_960), Turn::Half), label(at(203_200, 160_020), Turn::Quarter)];
        bench
    };
    let without_a_symbol = || {
        let mut bench = Bench::new(Sample::new().with("MCU", &["U1"]).with("C", &["C1"]));
        bench.project.symbols.retain(|symbol| symbol.name != "MCU");
        bench
    };
    let cases = [
        ("one", Bench::empty(), 1),
        ("50 at once", Bench::empty(), 50),
        ("page with wires and texts", with_wires_and_texts(), 60),
        ("page with symbols and names", with_symbols_and_names(), 60),
        ("page with a component whose symbol is missing", without_a_symbol(), 60),
        ("more than a page holds", Bench::empty(), 200),
    ];
    for (case, mut bench, count) in cases {
        bench.change(&[resistors(count)]);
        assert_in_order(&bench, &references("R", count), case);
        let nets = bench.nets();
        let is_connected = |reference| ["1", "2"].map(|pin| nets.net_at(bench.component(reference).id, pin).is_some());
        assert!(
            references("R", count).iter().all(|name| is_connected(name) == [false; 2]),
            "{case}: they touch nothing"
        );
    }
}

#[test]
fn t_draft_01_equal_components_form_a_table() {
    let mut bench = Bench::empty();
    bench.change(&[resistors(50)]);
    // From the pin to the end of its name are 3.81 + 2.54 + 7.62 mm. The top edge minus 12.7 mm and these leaves
    // 183.33 mm, and the next line of the grid below is at 182.88 mm. Rows keep 2.54 mm between the names.
    for (index, reference) in references("R", 50).iter().enumerate() {
        let (row, column) = (index as i64 / 27, index as i64 % 27);
        let expected = Point::um(15_240 + 10_160 * column, 182_880 - 30_480 * row);
        assert_eq!(bench.component(reference).units[0].at, expected, "{reference}");
    }

    let mut continued = Bench::empty();
    continued.change(&[resistors(20)]);
    continued.change(&[resistors(30)]);
    let places = |bench: &Bench| {
        references("R", 50).iter().map(|reference| bench.component(reference).units[0].at).collect::<Vec<_>>()
    };
    assert_eq!(places(&continued), places(&bench), "a later change goes on with the same table");
}

#[test]
fn t_draft_01_symbols_of_a_row_stand_on_one_line() {
    let mut bench = Bench::empty();
    let small = |_| [part("Device:R"), part("Device:C")];
    let components = (0..5).flat_map(small).chain([part("Device:MCU")]).chain((0..5).flat_map(small));
    let steps = [add(components), connect("THE_LONGEST_NAME", &["R2.1", "C4.2", "R8.1"]), connect("SDA", &["U1.3"])];
    bench.change(&steps);
    let all = [references("R", 10), references("C", 10), references("U", 1)].concat();
    assert_in_order(&bench, &all, "a mixed row");
    let line = bench.component("U1").units[0].at.y;
    assert!(all.iter().all(|reference| bench.component(reference).units[0].at.y == line));
}

#[test]
fn t_draft_01_every_pin_has_room_for_a_name_later_on() {
    let mut bench = Bench::empty();
    bench.change(&[add((0..12).map(|index| part(if index % 4 == 0 { "Device:MCU" } else { "Device:R" })))]);
    let resistors = references("R", 9).into_iter().flat_map(|name| ["1", "2"].map(|pin| format!("{name}.{pin}")));
    let controllers = references("U", 3).into_iter().flat_map(|name| (1..=5).map(move |pin| format!("{name}.{pin}")));
    let pins: Vec<String> = resistors.chain(controllers).collect();
    let steps: Vec<_> = pins.iter().zip(10..).map(|(pin, net)| connect(&format!("NET_{net}"), &[pin])).collect();
    bench.change(&steps);
    assert_in_order(&bench, &[references("R", 9), references("U", 3)].concat(), "names in a second change");
    assert_eq!(bench.nets().nets().len(), pins.len());
}

#[test]
fn a_place_that_a_step_names_is_taken_as_it_is() {
    let mut bench = Bench::new(Sample::new().with("R", &["R1"]));
    let occupied = bench.component("R1").units[0].at;
    let off_grid = Point::um(100_010, 50_005);
    let at = |at, turn| NewComponent { at: Some(at), turn, ..part("Device:C") };
    bench.change(&[add([at(occupied, Turn::None), at(off_grid, Turn::Quarter), part("Device:C")])]);
    let place = |reference: &str| bench.component(reference).units[0];
    let page = bench.circuit().pages[0].id;
    let expected =
        |at, turn| UnitPlace { unit: 1, page, at, turn, mirrored: false, reference_text: None, value_text: None };
    assert_eq!(place("C1"), expected(occupied, Turn::None));
    assert_eq!(place("C2"), expected(off_grid, Turn::Quarter));
    assert_in_order(&bench, &["C3".to_owned()], "the one without a place");
}

#[test]
fn t_draft_01_a_text_that_was_moved_away_from_its_symbol_keeps_its_room() {
    let mut bench = Bench::new(Sample::new().with("R", &["R1"]));
    let style = TextStyle::plain(Length::from_um(12_700), Length::from_um(1_000));
    let moved = |x, y| Some(TextPlace { at: Point::um(x, y), angle: Angle::ZERO, style, hidden: false });
    let component = Arc::make_mut(&mut Arc::make_mut(&mut bench.project.circuits[0]).components[0]);
    component.value = "10k".into();
    let unit = &mut component.units[0];
    (unit.turn, unit.reference_text, unit.value_text) =
        (Turn::Quarter, moved(80_000, -90_000), moved(40_000, -200_000));
    bench.change(&[resistors(80)]);

    // Seen from the page, a quarter turn makes (x, y) of the symbol (-y, x).
    let at = bench.component("R1").units[0].at;
    let texts = [("R1", at + Point::um(90_000, 80_000)), ("10k", at + Point::um(200_000, 40_000))];
    let written = texts.map(|(words, at)| {
        let place = TextPlace { at, angle: Angle::from_degrees(90), style, hidden: false };
        Bounds::around(&place.patches(words)).unwrap()
    });
    let shown = bench.shown(bench.circuit().pages[0].id);
    for reference in (2..=81).map(|number| format!("R{number}")) {
        let Some(points) = shown.get(&bench.component(&reference).id.to_string()) else { continue };
        let is_free = |point: &Point| written.iter().all(|bounds| !bounds.contains(*point));
        assert!(points.iter().all(is_free), "{reference} stands on a text of R1");
    }
}

#[test]
fn a_new_component_can_be_turned_without_a_place() {
    let mut bench = Bench::empty();
    bench.change(&[add([Turn::Quarter, Turn::Half].map(|turn| NewComponent { turn, ..part("Device:MCU") }))]);
    assert_eq!(["U1", "U2"].map(|name| bench.component(name).units[0].turn), [Turn::Quarter, Turn::Half]);
    assert_in_order(&bench, &references("U", 2), "turned");
}

#[test]
fn pins_lie_on_the_grid_even_if_the_symbol_does_not() {
    let mut bench = Bench::empty();
    let mut odd = testing::two_pins("Odd", "X");
    odd.units[0].pins.iter_mut().for_each(|pin| pin.at.x += 635_000);
    bench.library.symbols.push(odd);
    bench.change(&[add([part("Device:Odd"), NewComponent { turn: Turn::Quarter, ..part("Device:Odd") }])]);
    for (reference, off) in [("X1", (635_000, 0)), ("X2", (0, 635_000))] {
        let place = bench.component(reference).units[0];
        assert_eq!((place.at.x % GRID, place.at.y % GRID), off, "{reference}");
        let end = place.frame().point(Point::um(635, 3_810));
        assert_eq!((end.x % GRID, end.y % GRID), (0, 0), "{reference}");
    }
}

#[test]
fn every_unit_of_a_component_gets_a_place() {
    let mut bench = Bench::empty();
    bench.library.symbols.push(gates());
    let standing = |turn, mirrored| NewComponent { turn, mirrored, ..part("Device:Gates") };
    bench.change(&[add([standing(Turn::None, false), standing(Turn::Quarter, true)])]);
    assert_in_order(&bench, &references("U", 2), "gates");
    for (reference, turn, mirrored) in [("U1", Turn::None, false), ("U2", Turn::Quarter, true)] {
        let units = &bench.component(reference).units;
        assert_eq!(units.iter().map(|place| place.unit).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(units.iter().all(|place| (place.turn, place.mirrored) == (turn, mirrored)), "{reference}");
        let mut places: Vec<_> = units.iter().map(|place| place.at).collect();
        places.sort();
        places.dedup();
        assert_eq!(places.len(), 3, "{reference}");
    }
}
