//! T-DRAFT-12: a block is copied together with its connections.

use std::{
    collections::{BTreeMap, BTreeSet},
    slice,
    sync::Arc,
};

use allsmith_circuit_drafter::{CircuitStep, ItemName};
use allsmith_electronics_model::{testing::Sample, *};

use crate::{
    any_move::{pins, tangle},
    common::*,
};

fn to(mut step: CircuitStep, at: At) -> CircuitStep {
    if let CircuitStep::Duplicate { by, .. } = &mut step {
        *by = Some(point(at));
    }
    step
}

fn onto(mut step: CircuitStep, id: PageId) -> CircuitStep {
    if let CircuitStep::Duplicate { page, .. } = &mut step {
        *page = Some(id);
    }
    step
}

const ABOVE: [At; 4] = [(25_400, 105_410), (25_400, 114_300), (50_800, 114_300), (50_800, 105_410)];
const TO_SDA: (At, At) = ((50_800, 97_790), (50_800, 90_170));
const TO_GND: (At, At) = ((25_400, 97_790), (25_400, 90_170));

/// `R1` and `R2` in a row, with a wire from `R1.1` to `R2.1`, one from `R1.2` to a supply symbol, and one from `R2.2` to
/// a name. `U1` stands beside them and has names at its pins.
fn block() -> Bench {
    let mut sample = Sample::new().with("R", &["R1", "R2"]).with("MCU", &["U1"]);
    sample = sample.connect("SDA", &[("U1", "3")]).connect("GND", &[("U1", "2"), ("U1", "5")]);
    let gnd = sample.symbol("GND").id;
    let mut bench = Bench::new(sample);
    bench.draw(run(&ABOVE).chain([TO_SDA, TO_GND]));
    let (at, turn) = (point(TO_SDA.1), Turn::ThreeQuarters);
    bench.page().labels.push(Arc::new(Label { id: LabelId::new(), net: "SDA".into(), at, turn }));
    let (at, turn) = (point(TO_GND.1), Turn::None);
    let supply = Supply { id: SupplyId::new(), symbol: gnd, net: "GND".into(), at, turn, mirrored: false };
    bench.page().supplies.push(Arc::new(supply));
    bench
}

/// What the window calls everything in the block.
fn everything(bench: &Bench) -> Vec<String> {
    let units = ["R1", "R2"].map(|reference| format!("unit:{}:1", bench.component(reference).id));
    let page = bench.first_page();
    let wires = page.wires.iter().map(|wire| format!("wire:{}", wire.id));
    let labels = page.labels.iter().map(|label| format!("label:{}", label.id));
    let supplies = page.supplies.iter().map(|supply| format!("supply:{}", supply.id));
    units.into_iter().chain(wires).chain(labels).chain(supplies).collect()
}

fn moved(wires: impl IntoIterator<Item = (At, At)>, by: At) -> Vec<(At, At)> {
    let there = |(x, y): At| (x + by.0, y + by.1);
    wires.into_iter().map(|(from, to)| (there(from), there(to))).collect()
}

#[test]
fn t_draft_12_a_block_is_copied_with_its_connections() {
    let before = block();
    let named = before.connected();
    assert_eq!(named["SDA"], BTreeSet::from(["R2.2".into(), "U1.3".into()]));
    let items = everything(&before);
    let items: Vec<&str> = items.iter().map(String::as_str).collect();
    for (case, items) in [("as the window names it", &items[..]), ("by its components", &["R2", "R1"])] {
        let mut bench = before.clone();
        bench.change(&[to(duplicate(items), (0, -50_800))]);
        let expected = [
            ("GND", "R1.2 R3.2 U1.2 U1.5"),
            ("Net-(R1-Pad1)", "R1.1 R2.1"),
            ("Net-(R3-Pad1)", "R3.1 R4.1"),
            ("SDA", "R2.2 R4.2 U1.3"),
        ];
        for (net, pins) in expected {
            assert_eq!(bench.pins_on(net), pins, "{case}: {net}");
        }
        assert_eq!(bench.connected().len(), expected.len(), "{case}");
        let drawn = || run(&ABOVE).chain([TO_SDA, TO_GND]);
        assert_eq!(bench.wires(), ordered(drawn().chain(moved(drawn(), (0, -50_800)))), "{case}");
        assert_eq!((bench.end("R3.1"), bench.end("R4.2")), ((25_400, 54_610), (50_800, 46_990)), "{case}");
        let page = bench.first_page();
        assert_eq!((page.labels.len(), page.supplies.len()), (2, 2), "{case}");
        assert_eq!(bench.circuit().components[..3], before.circuit().components[..], "{case}: the originals stay");
    }
}

#[test]
fn t_draft_12_a_copy_is_what_the_original_is() {
    let mut sample = Sample::new().with("R", &["R1"]).with("C", &["C4"]).connect("SDA", &[("R1", "1")]);
    let model = SimulationModelId::new();
    {
        let r1 = Arc::make_mut(&mut sample.circuit.components[0]);
        r1.value = "4k7".into();
        r1.fitted = false;
        r1.presence.in_bill = false;
        r1.fields = BTreeMap::from([("LCSC".into(), "C23162".into())]);
        r1.pins.insert("2".into(), PinUse::Unused);
        r1.simulation = Some(ComponentSimulation::LeftOut);
        r1.units[0].turn = Turn::Quarter;
        let moved = TextPlace { at: Point::um(5_080, 0), ..testing::two_pins("R", "R").value_text };
        r1.units[0].value_text = Some(moved);
    }
    assert_ne!(sample.circuit.components[0].simulation_model(), Some(model));
    let mut bench = Bench::new(sample);
    bench.change(&[to(duplicate(&["R1"]), (0, -25_400))]);
    let (original, copy) = (bench.component("R1"), bench.component("R2"));
    let there = UnitPlace { at: original.units[0].at + Point::um(0, -25_400), ..original.units[0] };
    let expected = Component { id: copy.id, reference: "R2".into(), units: vec![there], ..original.clone() };
    assert_eq!(*copy, expected);
    assert_ne!(copy.id, original.id);
}

#[test]
fn t_draft_12_copies_are_numbered_in_the_order_of_the_originals() {
    let mut sample = Sample::new().with("R", &["R10", "FB1", "R2", "R1"]).with("C", &["C1"]).with("R", &["R3", "HEAT"]);
    let circuit = &mut sample.circuit;
    circuit.components.iter_mut().zip(0..).for_each(|(component, value)| {
        Arc::make_mut(component).value = format!("{value}");
    });
    let mut bench = Bench::new(sample);
    bench.change(&[to(duplicate(&["R10", "HEAT", "FB1", "C1", "R2"]), (0, -50_800))]);
    let names = bench.circuit().components[7..].iter().map(|copy| {
        let original = bench.circuit().components[..7].iter().find(|original| original.value == copy.value);
        format!("{} {}", original.expect("it has an original").reference, copy.reference)
    });
    let names: Vec<String> = names.collect();
    assert_eq!(names, ["C1 C2", "FB1 FB2", "HEAT HEAT1", "R2 R4", "R10 R5"]);
}

/// `U1.4` is drawn to the wire between `R1.1` and `R2.1`, and `U1.3` to the one that leads from `R2.2` to its name.
#[test]
fn t_draft_12_what_is_drawn_to_others_as_well_is_connected_by_names() {
    let mut before = block();
    let (scl, sda) = (before.end("U1.4"), before.end("U1.3"));
    let beside = scl.0 - 3_810;
    before.draw(run(&[(38_100, 114_300), (38_100, 119_380), (beside, 119_380), (beside, scl.1), scl]));
    before.draw(run(&[TO_SDA.1, (sda.0 - 5_080, TO_SDA.1.1), (sda.0 - 5_080, sda.1), sda]));
    let between = before.nets().net_at(before.component("R1").id, "1").expect("it is drawn on a net").name.clone();
    assert_eq!(before.pins_on(between.as_str()), "R1.1 R2.1 U1.4");
    let mut bench = before.clone();
    bench.change(&[to(duplicate(&["R1", "R2"]), (0, -50_800))]);
    assert_eq!(bench.pins_on(between.as_str()), "R1.1 R2.1 U1.4");
    assert_eq!(bench.pins_on("Net-(R3-Pad1)"), "R3.1 R4.1");
    assert_eq!(
        (bench.written("R3"), bench.written("R4")),
        ("1: Net-(R3-Pad1)".into(), "1: Net-(R3-Pad1), 2: SDA".into())
    );
    assert_eq!(bench.pins_on("GND"), "R1.2 R3.2 U1.2 U1.5");
    assert_eq!(bench.wires().len(), before.wires().len() + 1, "only the wire to the supply symbol comes along");

    let units = [format!("unit:{}:1", before.component("R1").id), format!("unit:{}:1", before.component("R2").id)];
    let mut bench = before.clone();
    bench.change(&[to(duplicate(&units.each_ref().map(String::as_str)), (0, -50_800))]);
    assert_eq!((bench.written("R3"), bench.written("R4")), (String::new(), String::new()), "symbols alone stay bare");
    assert_eq!(bench.wires(), before.wires());
}

/// The box around everything that a page shows of these things, or of all others.
fn reach(bench: &Bench, page: PageId, is_meant: impl Fn(&str) -> bool) -> Vec<Point> {
    let shown = bench.shown(page).into_iter().filter(|(owner, _)| is_meant(owner));
    shown.flat_map(|(_, points)| points).collect()
}

/// Every id in a circuit's drawing, so that new things can be told from old ones.
fn known(bench: &Bench) -> BTreeSet<String> {
    bench.circuit().pages.iter().flat_map(|page| bench.shown(page.id).into_keys()).collect()
}

#[test]
fn t_draft_12_copies_find_the_nearest_free_place() {
    let mut bench = block();
    for round in 1..=6 {
        let before = known(&bench);
        bench.change(&[duplicate(&["R1", "R2"])]);
        let page = bench.first_page().id;
        assert_eq!(bench.circuit().pages.len(), 1, "round {round}");
        let own = Bounds::of(reach(&bench, page, |owner| !before.contains(owner))).expect("the copies are shown");
        let others = reach(&bench, page, |owner| before.contains(owner));
        assert_eq!(
            others.into_iter().find(|point| own.contains(*point)),
            None,
            "round {round}: something is in the way"
        );
        let area = Bounds { min: Point::ORIGIN, max: Point::um(297_000, 210_000) }.grown(-10 * GRID);
        assert!(area.contains(own.min) && area.contains(own.max), "round {round}: they leave the page");
    }
    let beside = |reference: &str| bench.place(reference).at - bench.place("R1").at;
    assert!(beside("R3").x == 0 && beside("R3").y < 0, "the first ones stand just below");
    assert!(beside("R5").x > 0 && beside("R5").y < 0, "the next ones beside them, rather than above the originals");
    assert!(beside("R7").x == 0 && beside("R7").y > 0, "but above is better than far away");
    assert_eq!(bench.pins_on("GND").split(' ').count(), 3 + 6);
}

#[test]
fn t_draft_12_without_room_the_copies_come_on_a_new_page() {
    let mut bench = block();
    let size = Size::new(Length::from_um(200_000), Length::from_um(150_000));
    bench.page().size = size;
    bench.page().wires.extend((0..30).map(|row| wire((110_000, 5_000 * row), (190_000, 5_000 * row))));
    bench.page().wires.extend((0..4).map(|row| wire((0, 4_000 + 20_000 * row), (190_000, 4_000 + 20_000 * row))));
    bench.page().wires.push(wire((0, 135_000), (190_000, 135_000)));
    bench.change(&[duplicate(&["R1", "R2"]), duplicate(&["R1", "R2"])]);
    let [first, second] = &bench.circuit().pages[..] else { panic!("one page is added") };
    assert_eq!((second.name.as_str(), second.size), ("Page 2", size));
    let place = |reference: &str| (bench.place(reference).page, bench.place(reference).at);
    assert_eq!(place("R3"), (second.id, place("R1").1), "just where the originals stand");
    assert_eq!(place("R5").0, second.id, "the second page has room for more");
    assert_eq!(first.labels.len(), 1);
    assert_eq!(bench.pins_on("SDA"), "R2.2 R4.2 R6.2 U1.3");
    assert_eq!(bench.pins_on("Net-(R5-Pad1)"), "R5.1 R6.1");
}

/// `U1` has a unit on each page, and `R1` stands on the second one.
fn on_two_pages() -> Bench {
    let mut sample = Sample::new().with("R", &["R1"]);
    sample.symbols.push(Arc::new(gates()));
    let second = Page::new(PageId::new(), "Page 2");
    let (first, other) = (sample.circuit.pages[0].id, second.id);
    sample.circuit.pages.push(Arc::new(second));
    let mut gate = sample.component("Gates", "U1");
    let unit = |unit, page| UnitPlace { unit, page, ..gate.units[0] };
    gate.units = vec![unit(1, first), unit(2, other)];
    gate.pins =
        [("1", "IN"), ("3", "MID"), ("5", "LATER")].map(|(pin, net)| (pin.into(), PinUse::net(net.into()))).into();
    sample.circuit.components.push(Arc::new(gate));
    Arc::make_mut(&mut sample.circuit.components[0]).units[0].page = other;
    Bench::new(sample.connect("MID", &[("R1", "2")]))
}

#[test]
fn t_draft_12_each_unit_is_copied_on_its_own_page() {
    let before = on_two_pages();
    let pages = [0, 1].map(|index| before.circuit().pages[index].id);
    for (case, by) in [("nearby", None), ("exactly there", Some((0, -50_800)))] {
        let mut bench = before.clone();
        let step = duplicate(&["U1", "R1"]);
        bench.change(&[by.map_or(step.clone(), |by| to(step, by))]);
        let copy = bench.component("U2");
        assert_eq!(
            copy.units.iter().map(|unit| (unit.unit, unit.page)).collect::<Vec<_>>(),
            [(1, pages[0]), (2, pages[1])]
        );
        assert_eq!(bench.written("U2"), "1: IN, 3: MID, 5: LATER", "{case}: also what no page shows");
        assert_eq!(bench.component("R2").units[0].page, pages[1], "{case}");
        let new = bench.circuit().components[before.circuit().components.len()..].iter();
        let new: Vec<&str> = new.map(|copy| &*copy.reference).collect();
        assert_eq!(new, ["R2", "U2"], "{case}: in the order of the originals, not of the pages");
        assert_eq!(bench.pins_on("MID"), "R1.2 R2.2 U1.3 U2.3", "{case}");
    }

    let mut bench = before.clone();
    bench.change(&[duplicate(&[&format!("unit:{}:2", before.component("U1").id)])]);
    assert_eq!((bench.component("U2").units.len(), bench.written("U2")), (1, "3: MID".into()), "only what it shows");

    let mut bench = before.clone();
    bench.change(&[onto(duplicate(&["R1"]), pages[0])]);
    let place = |reference: &str| bench.place(reference);
    assert_eq!((place("R2").page, place("R2").at), (pages[0], place("R1").at), "there is room at the same place");
}

#[test]
fn t_draft_12_a_copy_that_would_touch_something_is_refused() {
    let before = block();
    let wire = format!("wire:{}", before.first_page().wires[1].id);
    let cases = [
        (
            to(duplicate(&["R1"]), (12_700, 8_890)),
            "the copy of R1.1 would touch the wire from (25.4, 114.3) to (50.8, 114.3) at (38.1, 114.3), which would \
             connect them",
        ),
        (
            to(duplicate(&[&wire]), (-12_700, -8_890)),
            "the copy of the wire from (25.4, 114.3) to (50.8, 114.3) would touch the wire from (25.4, 105.41) to \
             (25.4, 114.3) at (25.4, 105.41), which would connect them",
        ),
    ];
    for (step, reason) in cases {
        assert_eq!(before.draft(slice::from_ref(&step)), Err(refused("edits[0].by", reason)), "{step:?}");
    }

    let mut bench = before.clone();
    let end = (12_700, 39_370);
    bench.draw([((25_400, end.1), end)]);
    let supply = Supply { id: SupplyId::new(), at: point(end), ..Supply::clone(&before.first_page().supplies[0]) };
    bench.page().supplies.push(Arc::new(supply));
    bench.change(&[to(duplicate(&["R1", "R2"]), (0, -50_800))]);
    assert_eq!(bench.pins_on("GND"), "R1.2 R3.2 U1.2 U1.5", "what is on the net anyway may be touched");
}

#[test]
fn t_draft_12_a_wrong_wish_names_its_field() {
    let bench = Bench::new(sample());
    let alone = format!("reference:{}:1", bench.component("R1").id);
    let turned = CircuitStep::Duplicate {
        items: vec![ItemName("R1".into())],
        by: None,
        turn: Turn::Quarter,
        mirrored: false,
        around: None,
        page: None,
    };
    let cases = [
        (duplicate(&[]), "edits[0].items", "must not be empty"),
        (turned, "edits[0].around", "is needed for turning and mirroring"),
        (onto(duplicate(&["R1"]), PageId::new()), "edits[0].page", "is not a page of this circuit"),
        (
            duplicate(&[&alone]),
            "edits[0].items",
            "must not name a reference or value alone, because these belong to their symbol",
        ),
        (to(duplicate(&["R1"]), (3_000_000, 0)), "edits[0].by", "must be within 2000 mm of the origin"),
    ];
    for (step, field, reason) in cases {
        assert_eq!(bench.draft(slice::from_ref(&step)), Err(refused(field, reason)), "{step:?}");
    }
}

/// The net of each pin, by its name.
fn nets_by_pin(bench: &Bench) -> BTreeMap<String, String> {
    let connected = bench.connected().into_iter();
    connected.flat_map(|(net, pins)| pins.into_iter().map(move |pin| (pin, net.clone()))).collect()
}

/// The copy of each component by its original. The numbers of the copies follow the order of those of the originals.
fn copies(before: &Bench, after: &Bench, chosen: &BTreeSet<String>) -> BTreeMap<String, String> {
    let known: BTreeSet<&str> = before.circuit().components.iter().map(|it| it.reference.as_str()).collect();
    let mut new: Vec<&str> = after.circuit().components.iter().map(|it| it.reference.as_str()).collect();
    new.retain(|reference| !known.contains(reference));
    let mut chosen: Vec<&str> = chosen.iter().map(String::as_str).collect();
    assert_eq!(new.len(), chosen.len());
    let order = |reference: &&str| (reference[..1].to_owned(), reference[1..].parse::<u32>().expect("a number"));
    new.sort_by_key(order);
    chosen.sort_by_key(order);
    chosen.into_iter().zip(new).map(|(original, copy)| (original.to_owned(), copy.to_owned())).collect()
}

#[test]
#[ignore = "slow"]
fn t_draft_12_any_block_is_copied_with_its_connections() {
    let (mut tries, mut refusals, mut crowded) = (0, 0, 0);
    for round in 0..120 {
        let mut numbers = Numbers(round);
        let before = tangle(&mut numbers);
        let all: Vec<String> = before.circuit().components.iter().map(|it| it.reference.clone()).collect();
        for _ in 0..6 {
            let chosen: BTreeSet<String> = (0..1 + numbers.below(5)).map(|_| all[numbers.below(12)].clone()).collect();
            let names: Vec<&str> = chosen.iter().map(String::as_str).collect();
            let mut steps = |most: usize| 1_270 * (numbers.below(2 * most + 1) as i64 - most as i64);
            let (shift, around) = ((steps(60), steps(40)), (steps(30) + 60 * 1_270, steps(30) + 50 * 1_270));
            let is_placed = numbers.once_in(2);
            let (turn, mirrored) = (numbers.one_of(&[Turn::None, Turn::Quarter, Turn::Half]), numbers.once_in(2));
            let mut step = duplicate(&names);
            if let CircuitStep::Duplicate { by, turn: to, mirrored: is_mirrored, around: middle, .. } = &mut step {
                *by = is_placed.then(|| point(shift));
                (*to, *is_mirrored, *middle) = (turn, mirrored, Some(point(around)));
            }
            let case = format!("round {round}, {step:?}");
            let mut bench = before.clone();
            tries += usize::from(is_placed);
            if let Err(error) = before.draft(slice::from_ref(&step)) {
                // Two pins of the block that all but touch each other cannot both get a name.
                let is_crowded = error.to_string().contains("there is no room for a name at the copy of");
                assert!(is_placed || is_crowded, "{case}: copies find a place by themselves, but {error}");
                *if is_placed { &mut refusals } else { &mut crowded } += 1;
                continue;
            }
            bench.change(&[step]);
            assert_copied(&before, &bench, &chosen, &case);
            if is_placed {
                let frame = Frame::on_page(point(around) + point(shift), turn, mirrored);
                for (original, copy) in copies(&before, &bench, &chosen) {
                    let end = |bench: &Bench, reference: &str| point(bench.end(&format!("{reference}.1")));
                    assert_eq!(end(&bench, &copy), frame.point(end(&before, &original) - point(around)), "{case}");
                }
            }
        }
    }
    assert!(refusals * 3 < tries * 2, "{refusals} of {tries} are refused");
    assert!(crowded < 5, "{crowded} blocks cannot be copied anywhere");
}

/// The originals keep their nets. Copies are connected with each other as the originals are, and with others only by the
/// name of a net.
fn assert_copied(before: &Bench, after: &Bench, chosen: &BTreeSet<String>, case: &str) {
    let copies = copies(before, after, chosen);
    let (old, new) = (nets_by_pin(before), nets_by_pin(after));
    let netlist = before.nets();
    let is_named = |net: &String| netlist.net(&NetName::new(net)).is_some_and(|net| net.is_named);
    let mut nets_of_copies: BTreeMap<&String, BTreeSet<&String>> = BTreeMap::new();
    for pin in pins(before) {
        assert_eq!(old.get(&pin), new.get(&pin), "{case}: {pin} has another net");
        let (reference, number) = pin.split_once('.').expect("a reference and a number");
        let Some(copy) = copies.get(reference) else { continue };
        let copied = new.get(&format!("{copy}.{number}"));
        match old.get(&pin) {
            Some(net) if is_named(net) => assert_eq!(copied, Some(net), "{case}: the copy of {pin}"),
            Some(net) => nets_of_copies.entry(net).or_default().extend(copied),
            None => assert_eq!(copied, None, "{case}: the copy of {pin} is connected"),
        }
    }
    let used: BTreeSet<&String> = old.values().collect();
    let mut seen = BTreeSet::new();
    for (net, copies) in nets_of_copies {
        assert!(copies.len() < 2, "{case}: the copies of {net} fall apart into {copies:?}");
        for copy in copies {
            assert!(!used.contains(copy), "{case}: a copy of {net} is connected with {copy}");
            assert!(seen.insert(copy.clone()), "{case}: the copies of two nets are one, {copy}");
        }
    }
}
