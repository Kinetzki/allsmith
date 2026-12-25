//! What pins stay connected with when they move: wires that they lie on, names and supply symbols.

mod common;

use std::sync::Arc;

use allsmith_electronics_model::*;

use common::*;

#[test]
fn a_pin_that_stays_on_a_wire_needs_no_other() {
    let mut bench = Bench::new(sample());
    let long = ((40_640, 97_790), (60_960, 97_790));
    bench.draw([long]);
    bench.change(&[move_by(&["R1"], (2_540, 0))]);
    assert_eq!(bench.wires(), [long], "along the wire");
    bench.change(&[move_by(&["R1"], (0, 2_540))]);
    assert_eq!(bench.wires(), ordered([long, ((53_340, 97_790), (53_340, 100_330))]), "away from it");
    bench.change(&[move_by(&["R1"], (2_540, 0))]);
    assert_eq!(bench.wires(), ordered([long, ((55_880, 97_790), (55_880, 100_330))]), "along it at a distance");
    bench.change(&[move_by(&["R1"], (0, -2_540))]);
    assert_eq!(bench.wires(), [long], "back onto it");
}

#[test]
fn a_pin_that_comes_to_lie_on_its_own_net_needs_no_wire_any_more() {
    let mut bench = Bench::new(sample());
    let rail = ((40_640, 120_650), (101_600, 120_650));
    let branch = [(93_980, 120_650), (93_980, 113_030), (81_280, 113_030), (81_280, 107_950)];
    bench.draw([rail, (R1_1, (50_800, 120_650))]);
    bench.draw(run(&branch));
    let nets = bench.connected();
    bench.change(&[move_by(&["R1"], (30_480, 5_080))]);
    assert_eq!(bench.end("R1.1"), (81_280, 110_490));
    assert_eq!(bench.wires(), ordered(run(&branch).chain([rail])), "the wire that led only to the pin is gone");
    assert_eq!(bench.connected(), nets);
}

#[test]
fn names_at_pins_go_along_and_make_room() {
    let named = || Bench::new(sample().connect("SDA", &[("R1", "1"), ("U1", "3")]));
    let length = |bench: &Bench| match bench.component("R1").pins["1"] {
        PinUse::Net { length, .. } => length,
        PinUse::Unused => panic!("the pin has a name"),
    };
    let mut bench = named();
    bench.change(&[move_by(&["R1"], (0, 25_400)), turn(&["R1"], Turn::Quarter, true, (50_800, 127_000))]);
    assert_eq!((bench.wires(), bench.pins_on("SDA")), (vec![], "R1.1 U1.3".into()));
    assert_eq!(length(&bench), Length::from_um(2_540));

    // From the pin at 109.22 mm, the name would end on this wire.
    let mut bench = named();
    bench.draw([((40_640, 111_760), (60_960, 111_760))]);
    bench.change(&[move_by(&["R1"], (0, 3_810))]);
    assert_eq!((length(&bench), bench.pins_on("SDA")), (Length::from_um(1_270), "R1.1 U1.3".into()));

    // This one ends right in front of the pin.
    let mut bench = named();
    bench.draw([((50_800, 109_520), (60_960, 109_520))]);
    let refusal = refused("edits[0].by", "there is no room for a name at R1.1");
    assert_eq!(bench.draft(&[move_by(&["R1"], (0, 3_810))]), Err(refusal));
}

#[test]
fn a_wire_that_lies_on_the_one_of_a_name_follows_once() {
    let mut bench = Bench::new(sample().connect("SDA", &[("R1", "1"), ("U1", "3")]));
    let up = (R1_1, (50_800, 120_650));
    bench.draw([up]);
    let nets = bench.connected();
    bench.change(&[move_by(&["R1"], (2_540, 0))]);
    assert_eq!((bench.wires(), bench.connected()), (ordered([up, (R1_1, (53_340, 105_410))]), nets));
}

#[test]
fn t_elec_04_a_wire_that_comes_to_cross_its_own_net_is_joined_there() {
    let up = |from: At| (from, (50_800, 133_350));
    let level = |y: i64, right: i64| ((40_640, y), (right, y));
    let (there, back) = ((0, 3_810), (0, -3_810));
    let cases = [
        ("a pin ends on it", level(105_410, 60_960), (60_960, 105_410), None, level(109_220, 60_960)),
        ("it turns around", level(105_410, 60_960), (60_960, 105_410), Some(107_315), level(109_220, 60_960)),
        ("a name lies on it", level(115_570, 76_200), (50_800, 115_570), None, level(119_380, 76_200)),
    ];
    for (case, line, name, around, goal) in cases {
        let mut bench = Bench::new(sample());
        bench.stand("R2", (76_200, 111_760));
        bench.draw([up(R1_1), line]);
        let label = Label { id: LabelId::new(), net: "SDA".into(), at: point(name), turn: Turn::None };
        bench.page().labels = vec![Arc::new(label)];
        let (nets, before) = (bench.connected(), bench.first_page().clone());
        let wire = bench.wire_between(line.0, line.1);
        let items = [&[wire.as_str()][..], if line.1 == (76_200, 115_570) { &["R2"] } else { &[] }].concat();
        let go = |by: At| match around {
            Some(y) => turn(&items, Turn::Half, false, (50_800, y)),
            None => move_by(&items, by),
        };
        bench.change(&[go(there)]);
        let crossing = (50_800, goal.0.1);
        assert_eq!(bench.wires(), ordered([goal, (R1_1, crossing), up(crossing)]), "{case}");
        assert_eq!(bench.connected(), nets, "{case}");
        bench.change(&[go(back)]);
        assert_eq!((bench.first_page(), bench.connected()), (&before, nets), "{case}, and back");
    }
}

#[test]
fn names_and_supply_symbols_at_a_pin_stay_connected() {
    let mut bench = Bench::new(sample());
    let ground = bench.project.symbols.iter().find(|symbol| symbol.name == "GND").unwrap().id;
    let label = Label { id: LabelId::new(), net: "SDA".into(), at: point(R1_1), turn: Turn::Quarter };
    let supply = Supply {
        id: SupplyId::new(),
        symbol: ground,
        net: "GND".into(),
        at: point(R1_2),
        turn: Turn::None,
        mirrored: false,
    };
    let supply_name = format!("supply:{}", supply.id);
    bench.page().labels = vec![Arc::new(label)];
    bench.page().supplies = vec![Arc::new(supply)];
    let nets = bench.connected();

    bench.change(&[move_by(&["R1"], (0, 2_540))]);
    assert_eq!(bench.connected(), nets);
    assert_eq!(bench.first_page().labels[0].at, point((50_800, 107_950)), "the name goes along");
    assert_eq!(bench.first_page().supplies[0].at, point(R1_2), "the supply symbol stays");
    assert_eq!(bench.wires(), [(R1_2, (50_800, 100_330))]);

    bench.change(&[move_by(&[&supply_name], (0, 2_540))]);
    assert_eq!((bench.wires(), bench.connected()), (vec![], nets), "it follows");
}
