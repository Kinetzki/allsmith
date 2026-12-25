//! What stands on a page, and where.

use allsmith_electronics_model::{Length, Page, PinUse, Point, Turn};

use super::{
    cases::symbols::TURNS,
    support::{Files, PROJECT, Spot, alone, circuit, files, left_out_of, read, sheet},
};

/// A place of the builder as seen from our origin. An A4 page is cut off to 165 steps.
fn at((x, y): Spot) -> Point {
    Point::um(1270 * i64::from(x), 1270 * (165 - i64::from(y)))
}

/// Such as `A 12,20 Half`, in steps from KiCad's origin.
pub fn labels(page: &Page) -> Vec<String> {
    let steps = |at: Point| (at.x / 1_270_000, 165 - at.y / 1_270_000);
    let label = |net: &str, at: Point, turn: Turn| format!("{net} {},{} {turn:?}", steps(at).0, steps(at).1);
    let mut labels: Vec<_> = page.labels.iter().map(|it| label(it.net.as_str(), it.at, it.turn)).collect();
    labels.sort();
    labels
}

#[test]
fn places_are_seen_from_our_origin() {
    let sheet = sheet(PROJECT).part("R", "R1", (20, 40)).supply("GND", "GND", (22, 40)).wire((18, 40), (18, 50));
    let circuit = alone(sheet.item("(text \"x\" (at 25.4 50.8 0))"));
    let page = &circuit.pages[0];
    let unit = circuit.components[0].units[0];
    // The upper edge of an A4 page lies at 209.55 mm.
    assert_eq!((unit.at, unit.turn, unit.mirrored), (Point::um(25_400, 158_750), Turn::None, false));
    assert_eq!((page.supplies[0].at, page.supplies[0].turn), (Point::um(27_940, 158_750), Turn::None));
    assert_eq!((page.wires[0].from, page.wires[0].to), (Point::um(22_860, 158_750), Point::um(22_860, 146_050)));
    assert_eq!(page.texts[0].place.at, Point::um(25_400, 158_750));
}

#[test]
fn symbols_keep_all_eight_turns_and_mirrors() {
    let expected = [
        (Turn::None, false),
        (Turn::Quarter, false),
        (Turn::Half, false),
        (Turn::ThreeQuarters, false),
        (Turn::Half, true),
        (Turn::None, true),
        (Turn::ThreeQuarters, true),
        (Turn::Quarter, true),
    ];
    for ((turn, first, second), (expected, mirrored)) in TURNS.into_iter().zip(expected) {
        let reading = read(&files([sheet(PROJECT).turned("Angle", "A1", (30, 40), turn)])).unwrap().item;
        let unit = reading.circuit.unwrap().components[0].units[0];
        assert_eq!((unit.turn, unit.mirrored), (expected, mirrored), "{turn}");
        let ends: Vec<_> = reading.symbols[0].units[0].pins.iter().map(|pin| unit.frame().point(pin.at)).collect();
        assert_eq!(ends, [first, second].map(|(x, y)| at((30 + x, 40 + y))), "{turn}");
    }
}

#[test]
fn names_stand_where_they_stood_and_run_the_same_way() {
    let cases = [
        ("0", "(justify left bottom)", Turn::None),
        ("180", "(justify right bottom)", Turn::Half),
        ("90", "(justify left bottom)", Turn::Quarter),
        ("270", "(justify right bottom)", Turn::ThreeQuarters),
        ("0", "", Turn::None),
        ("90", "", Turn::Quarter),
    ];
    for (angle, justify, turn) in cases {
        for kind in ["label", "global_label", "hierarchical_label"] {
            let label = format!("({kind} \"A\" (at 25.4 50.8 {angle}) (effects (font (size 1.27 1.27)) {justify}))");
            let circuit = alone(sheet(PROJECT).item(&label));
            assert_eq!(labels(&circuit.pages[0]), [format!("A 20,40 {turn:?}")], "{label}");
        }
    }
}

#[test]
fn a_net_has_one_name_wherever_it_is_written() {
    let sheet = sheet(PROJECT)
        .part("R", "R1", (10, 20))
        .wire((12, 20), (30, 20))
        .label("B", (14, 20))
        .label("A", (20, 20))
        .global("B", (24, 20))
        .label("C", (24, 20));
    assert_eq!(left_out_of(sheet), [("second names of nets".to_owned(), 2)]);
    let sheet = self::sheet(PROJECT)
        .part("R", "R1", (10, 20))
        .wire((12, 20), (30, 20))
        .label("B", (14, 20))
        .label("A", (20, 20))
        .label("C", (20, 20));
    assert_eq!(labels(&alone(sheet).pages[0]), ["A 14,20 None", "A 20,20 None"]);
}

/// In our netlister every end on a wire connects, and a mere crossing never does (A116).
#[test]
fn wires_are_redrawn_where_our_rules_are_other_ones() {
    let cross = || sheet(PROJECT).wire((10, 20), (20, 20)).label("A", (10, 20)).label("B", (15, 10));
    let ends_there = cross().wire((15, 10), (15, 20));
    let what = "wires that end or run on another one without being connected with it";
    assert_eq!(left_out_of(ends_there), [(what.to_owned(), 1)]);
    let ends_there = alone(cross().wire((15, 10), (15, 20)));
    assert_eq!((ends_there.pages[0].wires.len(), ends_there.pages[0].labels.len()), (1, 2));

    let crosses = alone(cross().wire((15, 10), (15, 30)));
    assert_eq!(crosses.pages[0].wires.len(), 2);
    assert_eq!(labels(&crosses.pages[0]), ["A 10,20 None", "B 15,10 None"]);
    let with_dot = alone(cross().wire((15, 10), (15, 30)).dot((15, 20)));
    assert_eq!(with_dot.pages[0].wires.len(), 3);
    assert_eq!(labels(&with_dot.pages[0]), ["A 10,20 None", "A 15,10 None"]);
}

/// Buses are not drawn, so what only they hold together gets a name where a wire ends.
#[test]
fn what_no_wire_joins_any_more_gets_a_name() {
    let first = sheet(PROJECT)
        .part("R", "R1", (10, 10))
        .wire((12, 10), (18, 10))
        .entry((18, 10))
        .bus((20, 12), (30, 12))
        .label("D[0..1]", (20, 12))
        .label("D0", (14, 10))
        .part("Link", "J1", (50, 20));
    let circuit = alone(first);
    let page = &circuit.pages[0];
    assert_eq!(page.wires.len(), 1);
    // The pins 1 and 2 of J1 are one net because the symbol joins them.
    let expected = ["D0 14,10 None", "D0 18,10 None", "Net-(J1-Pad1) 48,20 Half", "Net-(J1-Pad1) 52,20 None"];
    assert_eq!(labels(page), expected);
}

#[test]
fn supply_symbols_name_the_net_that_is_written_at_them() {
    let first = sheet(PROJECT)
        .supply("VCC", "+5V", (10, 10))
        .supply("Flag", "PWR_FLAG", (10, 10))
        .within("Left", "left", (40, 10), &[])
        .within("Right", "right", (60, 10), &[]);
    let local =
        |file: &str, reference: &str| sheet(file).supply("Local", "GNDA", (8, 10)).part("R", reference, (10, 10));
    let circuit = circuit(&files([first, local("left", "R1"), local("right", "R2")]));
    let nets = |page: &Page| page.supplies.iter().map(|supply| supply.net.to_string()).collect::<Vec<_>>();
    assert_eq!(nets(&circuit.pages[0]), ["+5V", "PWR_FLAG"]);
    assert_eq!(
        (nets(&circuit.pages[1]), nets(&circuit.pages[2])),
        (vec!["Left/GNDA".into()], vec!["Right/GNDA".into()])
    );
}

/// The second body of a symbol can have its pins elsewhere.
#[test]
fn a_symbol_that_shows_its_second_body_connects_there() {
    let copy = "(lib_symbols (symbol \"Test:Gate\" (property \"Reference\" \"U\" (at 0 0 0)) (property \"Value\" \"Gate\" (at 0 0 0)) \
                (symbol \"Gate_1_1\" (pin passive line (at -2.54 0 0) (length 1.27) (name \"A\") (number \"1\"))) \
                (symbol \"Gate_1_2\" (pin passive line (at -5.08 0 0) (length 1.27) (name \"A\") (number \"1\")))))";
    let gate = |style: &str| {
        let gate = format!(
            "(symbol (lib_id \"Test:Gate\") (at 25.4 25.4 0) {style} (property \"Reference\" \"U1\" (at 0 0 0)) \
             (property \"Value\" \"Gate\" (at 0 0 0)))"
        );
        let sheet = sheet(PROJECT).item(copy).item(&gate).wire((10, 20), (16, 20)).label("Far", (10, 20));
        alone(sheet.wire((18, 20), (18, 26)).label("Near", (18, 26)))
    };
    let far = PinUse::Net { net: "Far".into(), length: Length::from_um(7_620) };
    assert_eq!(gate("(body_style 1)").components[0].pins.get("1"), None);
    assert_eq!(gate("(body_style 2)").components[0].pins.get("1"), Some(&far));
    // KiCad 8 and 9 called it so.
    assert_eq!(gate("(convert 2)").components[0].pins.get("1"), Some(&far));
}

/// All ids are new, but everything else is the same each time.
#[test]
fn the_same_files_give_the_same_circuit() {
    let small = include_str!("files/kicad9/small.kicad_sch");
    let stage = include_str!("files/kicad9/stage.kicad_sch");
    let files = Files::from([
        ("small.kicad_sch".to_owned(), small.to_owned()),
        ("stage.kicad_sch".to_owned(), stage.to_owned()),
    ]);
    let shown = || {
        let circuit = circuit(&files);
        let pages: Vec<_> = circuit.pages.iter().map(|page| (page.name.clone(), labels(page))).collect();
        let parts =
            circuit.components.iter().map(|part| (part.reference.clone(), part.pins.clone(), part.fields.clone()));
        (pages, parts.collect::<Vec<_>>())
    };
    let first = shown();
    (0..5).for_each(|_| assert_eq!(shown(), first));
}
