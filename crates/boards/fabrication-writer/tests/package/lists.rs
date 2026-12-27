//! The placement list and the bill of materials.

use std::sync::Arc;

use allsmith_electronics_model::{
    testing::{Sample, chip, header},
    *,
};
use allsmith_electronics_state::{CircuitState, FootprintOwner, Netlist};
use allsmith_fabrication_writer::package;

use crate::{
    bench::{Bench, footprint},
    reader::Package,
};

const PLACEMENT_HEAD: &str = "Ref,Val,Package,PosX,PosY,Rot,Side";

fn named(name: &str) -> Footprint {
    let source = Some(LibraryRef::new("Samples", name));
    Footprint { source, ..footprint(Vec::new()) }
}

/// Places, angles and order are those of the list that kicad-cli 10.0.8 wrote for a board with these parts.
#[test]
fn t_fab_05_the_placement_list_is_the_one_that_kicad_writes() {
    let parts = [
        ("C1", "100n", "C_0603_1608Metric", [30.0, 10.0], 180, Side::Front),
        ("J1", "Pins", "PinHeader_1x02_P2.54mm_Vertical", [30.0, 25.0], 90, Side::Front),
        ("R1", "10k", "R_0603_1608Metric", [10.0, 10.0], 0, Side::Front),
        ("R10", "4k7", "R_0603_1608Metric", [15.0, 10.0], 45, Side::Front),
        ("R2", "4k7", "R_0603_1608Metric", [10.0, 20.0], 30, Side::Back),
        ("R9", "4k7", "R_0603_1608Metric", [20.0, 10.0], 270, Side::Front),
        ("U1", "LDO", "SOT-23", [20.0, 20.0], 270, Side::Back),
        ("U2", "LDO", "SOT-23", [25.0, 20.0], 0, Side::Back),
    ];
    let mut bench = Bench::new(2);
    for (reference, value, name, [x, y], angle, side) in parts {
        let placed = bench.place(reference, named(name), x, y);
        placed.value = value.into();
        placed.angle = Angle::from_degrees(angle);
        placed.side = side;
    }
    let expected = [
        PLACEMENT_HEAD,
        r#""R2","4k7","R_0603_1608Metric",10.000000,20.000000,30.000000,bottom"#,
        r#""U1","LDO","SOT-23",20.000000,20.000000,-90.000000,bottom"#,
        r#""U2","LDO","SOT-23",25.000000,20.000000,0.000000,bottom"#,
        r#""C1","100n","C_0603_1608Metric",30.000000,10.000000,180.000000,top"#,
        r#""J1","Pins","PinHeader_1x02_P2.54mm_Vertical",30.000000,25.000000,90.000000,top"#,
        r#""R1","10k","R_0603_1608Metric",10.000000,10.000000,0.000000,top"#,
        r#""R9","4k7","R_0603_1608Metric",20.000000,10.000000,-90.000000,top"#,
        r#""R10","4k7","R_0603_1608Metric",15.000000,10.000000,45.000000,top"#,
    ];
    assert_eq!(bench.package().rows("positions"), expected);
}

#[test]
fn t_fab_05_places_keep_every_decimal() {
    let mut bench = Bench::new(2);
    let placed = bench.place("R1", named("R_0603"), 0.0, 0.0);
    placed.at = Point::nm(-1, 12_345_678);
    placed.angle = Angle::try_from(359.999_999).unwrap();
    let expected = r#""R1","","R_0603",-0.000001,12.345678,-0.000001,top"#;
    assert_eq!(bench.package().rows("positions")[1..], [expected]);
}

/// Numbers count by their size, however they are written, and small letters like large ones.
#[test]
fn t_fab_05_the_lists_have_the_order_in_which_people_read_references() {
    let sorted = ["C3", "R", "r1", "R1A2", "R1A10", "R2", "R003", "R10", "TP1"];
    let mut bench = Bench::new(2);
    for reference in sorted.iter().rev() {
        bench.place(reference, footprint(Vec::new()), 1.0, 2.0);
    }
    let package = bench.package();
    let rows = package.rows("bom").into_iter().skip(1);
    let references: Vec<_> = rows.filter_map(|row| row.split('"').nth(1)).collect();
    assert_eq!(references, sorted);
}

/// Its own name stands in when nobody knows where the footprint came from.
#[test]
fn t_fab_05_a_footprint_without_a_library_is_listed_under_its_name() {
    let mut bench = Bench::new(2);
    bench.place("R1", Footprint { source: None, name: "Mine".into(), ..footprint(Vec::new()) }, 1.0, 2.0);
    let package = bench.package();
    assert_eq!(package.rows("positions")[1..], [r#""R1","","Mine",1.000000,2.000000,0.000000,top"#]);
    assert_eq!(package.rows("bom")[1..], [r#""R1","","Mine","1","""#]);
}

/// The references in the two lists, for a board with a circuit.
fn listed(sample: &Sample, bench: &Bench) -> [Vec<String>; 2] {
    let circuit = circuit_of(sample);
    let package = Package::open(&package(&bench.state(), Some(&circuit)).unwrap());
    ["positions", "bom"].map(|list| {
        let rows = package.rows(list).into_iter().skip(1);
        rows.map(|row| row.split('"').nth(1).unwrap().to_owned()).collect()
    })
}

fn circuit_of(sample: &Sample) -> CircuitState {
    CircuitState {
        circuit: Arc::new(sample.circuit.clone()),
        symbols: Default::default(),
        footprints: Some(sample.footprints.iter().map(|own| (own.id, Arc::clone(own))).collect()),
        simulation_models: Default::default(),
        netlist: Netlist::default(),
        problems: Vec::new(),
    }
}

/// Places every component of the circuit.
fn placed(sample: &Sample) -> Bench {
    let mut bench = Bench::new(2);
    for (component, column) in sample.circuit.components.iter().zip(1..) {
        let placed = bench.place(&component.reference, chip("R_0603"), 5.0 * f64::from(column), 15.0);
        placed.owner = FootprintOwner::Component(component.id);
        placed.value = component.value.clone();
        placed.is_fitted = component.fitted;
        placed.presence = component.presence;
    }
    bench
}

#[test]
fn t_fab_05_what_is_not_fitted_or_kept_out_by_a_mark_is_missing_in_the_lists() {
    let mut sample = Sample::new().with("R", &["R1", "R2", "R3", "R4"]);
    let change = |sample: &mut Sample, index: usize, change: fn(&mut Component)| {
        change(Arc::make_mut(&mut sample.circuit.components[index]));
    };
    change(&mut sample, 1, |component| component.fitted = false);
    change(&mut sample, 2, |component| component.presence.in_placement = false);
    change(&mut sample, 3, |component| component.presence.in_bill = false);
    assert_eq!(listed(&sample, &placed(&sample)), [["R1", "R4"], ["R1", "R3"]]);
}

/// It has to be bought, although nobody can say yet where it goes.
#[test]
fn t_fab_05_a_component_without_a_place_is_only_in_the_bill() {
    let sample = Sample::new().with("R", &["R1", "R2"]);
    let mut bench = placed(&sample);
    bench.footprints[1].is_placed = false;
    assert_eq!(listed(&sample, &bench), [vec!["R1"], vec!["R1", "R2"]]);
}

/// Such as a part that belongs to the housing. The bill still says what to buy for it.
#[test]
fn t_fab_05_a_component_that_does_not_belong_on_the_board_has_its_footprint_in_the_bill() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    let pins = Some(sample.footprint("Pins_1x02").id);
    let aside = Arc::make_mut(&mut sample.circuit.components[1]);
    (aside.footprint, aside.presence.on_board) = (pins, false);
    let mut bench = placed(&sample);
    bench.footprints.pop();
    let bytes = package(&bench.state(), Some(&circuit_of(&sample))).unwrap();
    let expected = [r#""R1","","Samples:R_0603","1","""#, r#""R2","","Samples:Pins_1x02","1","""#];
    assert_eq!(Package::open(&bytes).rows("bom")[1..], expected);
}

/// Parts that lie on the board without a component follow their own marks.
#[test]
fn t_fab_05_parts_without_a_component_are_listed_too() {
    let sample = Sample::new().with("R", &["R1"]);
    let mut bench = placed(&sample);
    for reference in ["H1", "H2"] {
        bench.place(reference, header("Pins_1x02"), 30.0, 15.0).owner = FootprintOwner::Loose(LooseId::new());
    }
    bench.footprints[2].presence = Presence { on_board: true, in_bill: false, in_placement: false };
    assert_eq!(listed(&sample, &bench), [["H1", "R1"], ["H1", "R1"]]);
    let alone = bench.package();
    assert_eq!(alone.rows("bom").len(), 3, "without a circuit the board says what is on it");
}

#[test]
fn t_fab_02_further_fields_of_the_components_are_columns_of_the_bill() {
    let mut sample = Sample::new().with("R", &["R10", "R9", "r1", "R010"]);
    let fields = [
        (0, "10k", vec![("Tolerance", "1 %"), ("Manufacturer", "Yageo")]),
        (1, "4k7", vec![("Manufacturer", "")]),
        (2, "0R", vec![]),
    ];
    for (index, value, fields) in fields {
        let component = Arc::make_mut(&mut sample.circuit.components[index]);
        component.value = value.into();
        component.fields = fields.into_iter().map(|(name, text)| (name.to_owned(), text.to_owned())).collect();
    }
    // Nobody buys this one, so its field needs no column.
    let last = Arc::make_mut(&mut sample.circuit.components[3]);
    last.fitted = false;
    last.fields.insert("Colour".into(), "red".into());
    let bytes = package(&placed(&sample).state(), Some(&circuit_of(&sample))).unwrap();
    let expected = [
        r#""Refs","Value","Footprint","Qty","DNP","Manufacturer","Tolerance""#,
        r#""r1","0R","Samples:R_0603","1","","","""#,
        r#""R9","4k7","Samples:R_0603","1","","","""#,
        r#""R10","10k","Samples:R_0603","1","","Yageo","1 %""#,
    ];
    assert_eq!(Package::open(&bytes).rows("bom"), expected);
}
