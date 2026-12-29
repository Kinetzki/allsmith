//! What JLCPCB gets: the pictures and holes of the factory files under names that it knows, and two lists.

use std::sync::Arc;

use allsmith_electronics_model::{
    testing::{Sample, header, via},
    *,
};
use allsmith_electronics_state::{FootprintOwner, Outline};
use allsmith_fabrication_writer::{FabricationError, jlcpcb};

use crate::{
    bench::{Bench, circuit_of, footprint, mm, named, pad, placed, rectangle, round, size, surface},
    reader::Package,
};

pub struct Order {
    gerbers: Package,
    pub to_buy: Vec<String>,
    pub places: Vec<String>,
    without_number: Vec<String>,
    pub by_hand: Vec<String>,
}

pub fn order(bench: &Bench, sample: Option<&Sample>) -> Result<Order, FabricationError> {
    let order = jlcpcb(&bench.state(), sample.map(circuit_of).as_ref())?;
    let names: Vec<_> = order.files.keys().collect();
    assert_eq!(names, ["bom.csv", "cpl.csv", "gerbers.zip"]);
    let rows = |name: &str| {
        let text = std::str::from_utf8(&order.files[name]).unwrap();
        let text = text.strip_prefix('\u{FEFF}').expect("it says that it is UTF-8");
        text.split_terminator("\r\n").map(str::to_owned).collect()
    };
    Ok(Order {
        gerbers: Package::open(&order.files["gerbers.zip"]),
        to_buy: rows("bom.csv"),
        places: rows("cpl.csv"),
        without_number: order.without_number,
        by_hand: order.by_hand,
    })
}

/// The columns "Mid X" and "Mid Y" of the only component.
fn place(bench: &Bench) -> [f64; 2] {
    let order = order(bench, None).unwrap();
    let cells: Vec<_> = order.places[1].split(',').collect();
    [cells[1], cells[2]].map(|cell| cell.parse().unwrap())
}

pub fn with_fields(sample: &mut Sample, index: usize, value: &str, fields: &[(&str, &str)]) {
    let component = Arc::make_mut(&mut sample.circuit.components[index]);
    component.value = value.into();
    component.fields = fields.iter().map(|(name, text)| ((*name).to_owned(), (*text).to_owned())).collect();
}

#[test]
fn t_fab_08_every_layer_has_the_ending_that_jlcpcb_knows() {
    let expected = [
        "Main-F_Cu.gtl",
        "Main-In1_Cu.g1",
        "Main-In2_Cu.g2",
        "Main-B_Cu.gbl",
        "Main-F_Mask.gts",
        "Main-F_Paste.gtp",
        "Main-F_Silkscreen.gto",
        "Main-B_Mask.gbs",
        "Main-B_Paste.gbp",
        "Main-B_Silkscreen.gbo",
        "Main-Edge_Cuts.gm1",
        "Main-PTH.drl",
        "Main-NPTH.drl",
    ];
    assert_eq!(order(&Bench::new(4), None).unwrap().gerbers.names, expected);
}

#[test]
fn t_fab_08_pictures_and_round_holes_are_those_of_the_factory_files() {
    let mut bench = Bench::new(4);
    bench.place("J1", header("Pins_1x02"), 20.0, 15.0);
    bench.place("H1", footprint(vec![pad(PadKind::Hole, round(2.0), &["*.Cu", "*.Mask"])]), 5.0, 5.0);
    bench.board.vias = vec![via("GND", mm(5.0, 10.0))];
    let mut buried = (*via("GND", mm(5.0, 20.0))).clone();
    buried.from = "In1.Cu".parse().unwrap();
    buried.to = "In2.Cu".parse().unwrap();
    bench.board.vias.push(Arc::new(buried));
    let (ours, factory) = (order(&bench, None).unwrap().gerbers, bench.package());
    assert_eq!(ours.names.len(), factory.names.len() - ["positions.csv", "bom.csv", "job.gbrjob"].len());
    for name in ours.names.iter().filter_map(|name| name.strip_prefix("Main-")) {
        let (layer, ending) = name.rsplit_once('.').unwrap();
        let same = if ending == "drl" { name.to_owned() } else { format!("{layer}.gbr") };
        assert_eq!(ours.text(name), factory.text(&same), "{name}");
    }
}

/// The lines are those that kicad-cli 10.0.8 writes with `--excellon-oval-format alternate`.
#[test]
fn t_fab_08_a_slot_is_one_line_to_drill() {
    let mut bench = Bench::new(2);
    let slot = |kind, at, width, height| {
        let layers = ["*.Cu", "*.Mask"];
        Pad { at, hole: Some(size(width, height)), ..pad(kind, rectangle(2.0, 3.0), &layers) }
    };
    let pads = [
        slot(PadKind::Through, mm(-4.32, 3.105), 0.6, 1.7),
        slot(PadKind::Through, mm(0.0, 0.0), 0.6, 0.6),
        slot(PadKind::Hole, mm(0.0, 3.0), 2.0, 1.0),
    ];
    bench.place("J1", footprint(pads.to_vec()), 45.0, 25.0);
    let gerbers = order(&bench, None).unwrap().gerbers;
    let holes = |name| {
        let lines = gerbers.drilled(name);
        let start = lines.iter().position(|line| *line == "T1").unwrap();
        lines[start..].to_vec()
    };
    assert_eq!(holes("PTH"), ["T1", "X45.0Y25.0", "T1", "X40.68Y27.555G85X40.68Y28.655", "G05", "M30"]);
    assert_eq!(holes("NPTH"), ["T1", "X44.5Y28.0G85X45.5Y28.0", "G05", "M30"]);
}

#[test]
fn t_fab_08_the_same_board_gives_the_same_bytes_and_one_without_an_outline_nothing() {
    let mut bench = Bench::new(2);
    bench.place("R1", header("Pins_1x02"), 20.0, 15.0);
    let state = bench.state();
    assert_eq!(jlcpcb(&state, None).unwrap(), jlcpcb(&state, None).unwrap());
    bench.outline = Outline::Missing { reason: "the edge is open at 3, 4".into() };
    let refused = FabricationError::NoOutline { reason: "the edge is open at 3, 4".into() };
    assert_eq!(jlcpcb(&bench.state(), None), Err(refused));
}

#[test]
fn t_fab_10_there_is_one_line_for_each_value_footprint_and_number() {
    let mut sample = Sample::new().with("C", &["C10", "C3", "C2", "C1"]).with("R", &["R2", "R1", "U1"]);
    for (index, value, fields) in [
        (0, "100n", &[("LCSC Part #", "C14663")][..]),
        (1, "100n", &[("LCSC", "C1525")]),
        (2, "100n", &[("LCSC", "C14663"), ("Manufacturer", "Yageo")]),
        (3, "100n", &[("JLCPCB Part #", "C14663")]),
        (4, "10k", &[]),
        (5, "10k", &[("LCSC", "ask")]),
        (6, "4,7 \u{3A9} \"thin\"", &[("LCSC", "C81720")]),
    ] {
        with_fields(&mut sample, index, value, fields);
    }
    let order = order(&placed(&sample), Some(&sample)).unwrap();
    let expected = [
        "Comment,Designator,Footprint,LCSC Part #",
        r#""100n","C1,C2,C10","R_0603","C14663""#,
        r#""100n","C3","R_0603","C1525""#,
        r#""10k","R1,R2","R_0603","""#,
        "\"4,7 \u{3A9} \"\"thin\"\"\",\"U1\",\"R_0603\",\"C81720\"",
    ];
    assert_eq!(order.to_buy, expected);
    assert_eq!(order.without_number, ["R1", "R2"]);
}

#[test]
fn t_fab_10_the_number_comes_from_a_field_for_lcsc_or_jlcpcb() {
    for (fields, expected) in [
        (&[("LCSC", "C25804")][..], Some("C25804")),
        (&[("lcsc part #", " C25804 ")], Some("C25804")),
        (&[("JLCPCB Part #", "C1")], Some("C1")),
        (&[("JLC", "C2"), ("LCSC PN", "C3")], Some("C3")),
        (&[("LCSC", "see below"), ("LCSC PN", "C3")], Some("C3")),
        (&[("LCSC", ""), ("JLC", "C2")], Some("C2")),
        (&[("LCSC", "25804")], None),
        (&[("LCSC", "C")], None),
        (&[("LCSC", "CL10B104")], None),
        (&[("LCSC", "C25804, C1525")], None),
        (&[("Supplier", "C25804")], None),
        (&[("JLCPCB turn", "90")], None),
        (&[], None),
    ] {
        let mut sample = Sample::new().with("R", &["R1"]);
        with_fields(&mut sample, 0, "10k", fields);
        let order = order(&placed(&sample), Some(&sample)).unwrap();
        assert_eq!(order.to_buy[1], format!(r#""10k","R1","R_0603","{}""#, expected.unwrap_or_default()), "{fields:?}");
        assert_eq!(order.without_number.is_empty(), expected.is_some(), "{fields:?}");
    }
}

#[test]
fn t_fab_10_both_lists_name_only_what_jlcpcb_can_solder() {
    let mut sample = Sample::new().with("R", &["R1", "R2", "R3", "R4", "R5"]);
    let mut change = |index: usize, change: fn(&mut Component)| {
        change(Arc::make_mut(&mut sample.circuit.components[index]));
    };
    change(1, |component| component.fitted = false);
    change(2, |component| component.presence.in_placement = false);
    change(3, |component| component.presence.in_bill = false);
    let mut bench = placed(&sample);
    bench.footprints[4].is_placed = false;
    for reference in ["J7", "", "REF**"] {
        bench.place(reference, header("Pins_1x02"), 30.0, 15.0).owner = FootprintOwner::Loose(LooseId::new());
    }
    let order = order(&bench, Some(&sample)).unwrap();
    let second = |rows: &[String], cell: usize| -> Vec<_> {
        rows[1..].iter().map(|row| row.split('"').nth(cell).unwrap().to_owned()).collect()
    };
    assert_eq!(second(&order.places, 1), ["J7", "R1"]);
    assert_eq!(second(&order.to_buy, 3), ["J7", "R1"]);
    assert_eq!(order.without_number, ["J7", "R1"]);
}

#[test]
fn t_fab_10_a_line_holds_at_most_200_references() {
    let references: Vec<_> = (1..=201).map(|number| format!("R{number}")).collect();
    let mut bench = Bench::new(2);
    for reference in &references {
        bench.place(reference, named("R_0603"), 10.0, 10.0);
    }
    let order = order(&bench, None).unwrap();
    let on_line = |line: usize| order.to_buy[line].split('"').nth(3).unwrap().split(',').collect::<Vec<_>>();
    assert_eq!((order.to_buy.len(), on_line(1).len(), on_line(2)), (3, 200, vec!["R201"]));
    assert_eq!((order.places.len(), order.without_number), (202, references));
}

#[test]
fn t_fab_10_no_text_runs_as_a_formula() {
    let mut bench = Bench::new(2);
    bench.place("R1", named("@X"), 10.0, 10.0).value = "=1+1".into();
    assert_eq!(order(&bench, None).unwrap().to_buy[1], r#""'=1+1","R1","'@X","""#);
}

/// The pads go from -0.5 to 5 mm and from -0.5 to 3 mm. The second one is turned, so it is higher than wide.
#[test]
fn t_fab_11_the_place_is_the_middle_of_the_pads() {
    let square = surface(rectangle(1.0, 1.0));
    let turned = Pad { at: mm(4.5, 2.0), angle: Angle::from_degrees(90), ..surface(rectangle(2.0, 1.0)) };
    let peg = Pad { at: mm(20.0, 20.0), ..pad(PadKind::Hole, round(2.0), &["*.Cu", "*.Mask"]) };
    for (side, angle, expected) in [
        (Side::Front, 0, [12.25, 11.25]),
        (Side::Front, 90, [8.75, 12.25]),
        (Side::Back, 0, [12.25, 8.75]),
        (Side::Back, 90, [11.25, 12.25]),
    ] {
        let mut bench = Bench::new(2);
        let part = bench.place("J1", footprint(vec![square.clone(), turned.clone(), peg.clone()]), 10.0, 10.0);
        (part.side, part.angle) = (side, Angle::from_degrees(angle));
        assert_eq!(place(&bench), expected, "{side:?} {angle}");
    }
    let mut bench = Bench::new(2);
    bench.place("J1", footprint(vec![peg]), 10.0, 12.5);
    assert_eq!(place(&bench), [10.0, 12.5], "without pads its origin counts");
}

#[test]
fn t_fab_11_parts_are_turned_as_is_usual_for_their_package() {
    let packages = [
        (
            270,
            &[
                "SOIC-8_3.9x4.9mm_P1.27mm",
                "SO-8_3.9x4.9mm_P1.27mm",
                "TSSOP-20_4.4x6.5mm_P0.65mm",
                "TSSOP-48_6.1x12.5mm_P0.5mm",
                "HTSSOP-16-1EP_4.4x5mm_P0.65mm_EP3.4x5mm",
                "LQFP-48_7x7mm_P0.5mm",
                "QFN-56-1EP_7x7mm_P0.4mm_EP3.2x3.2mm",
                "UFQFPN-32-1EP_5x5mm_P0.5mm_EP3.5x3.5mm",
                "WDFN-8-1EP_2x2mm_P0.5mm_EP0.8x1.2mm",
                "WSON-8-1EP_6x5mm_P1.27mm_EP3.4x4.3mm",
                "DIP-8_W7.62mm",
                "TI_SO-PowerPAD-8",
                "Texas_S-PVQFN-N14",
                "Texas_VQFN-HR-12_2x2.5mm_P0.5mm",
                "SOT-23-6",
                "SOT-23-8",
                "TSOT-23-6_HandSoldering",
                "SOT-363_SC-70-6",
                "SOT-143",
            ][..],
        ),
        (
            180,
            &[
                "SOT-23",
                "SOT-23-3",
                "SOT-23-5",
                "TSOT-23-5",
                "SOT-223-3_TabPin2",
                "SOT-89-3",
                "SOT-323_SC-70",
                "SOT-353_SC-70-5",
            ],
        ),
        (
            0,
            &[
                "R_0603_1608Metric",
                "D_SOD-123",
                "TO-252-2",
                "SO-4_4.4x3.6mm_P2.54mm",
                "SOP-4_3.8x4.1mm_P2.54mm",
                "SOIC-8_L4.9-W3.9-P1.27-LS6.0-BL",
                "SOT-23-3_L2.9-W1.3-P1.90-LS2.4-BR",
                "Crystal_SMD_3225-4Pin_3.2x2.5mm",
            ],
        ),
    ];
    for (turn, names) in packages {
        for name in names {
            let mut bench = Bench::new(2);
            bench.place("U1", named(name), 10.0, 10.0).angle = Angle::from_degrees(30);
            bench.footprints.push(bench.footprints[0].clone());
            bench.footprints[1].reference = "U2".into();
            bench.footprints[1].side = Side::Back;
            let row = |reference: &str, layer: &str, angle: i32| {
                format!(r#""{reference}",10.000000,10.000000,{layer},{}.000000"#, angle % 360)
            };
            let expected = [row("U1", "Top", 30 + turn), row("U2", "Bottom", 150 + turn)];
            assert_eq!(order(&bench, None).unwrap().places[1..], expected, "{name}");
        }
    }
}

fn turned_by_field(name: &str, written: &str) -> Result<String, FabricationError> {
    let mut sample = Sample::new().with("R", &["U1"]);
    with_fields(&mut sample, 0, "", &[(name, written)]);
    let mut bench = placed(&sample);
    bench.footprints[0].footprint = Arc::new(named("SOIC-8_3.9x4.9mm_P1.27mm"));
    let order = order(&bench, Some(&sample))?;
    Ok(order.places[1].rsplit(',').next().unwrap().to_owned())
}

#[test]
fn t_fab_11_the_field_of_a_component_replaces_the_usual_turn() {
    for (written, expected) in [
        ("0", "0.000000"),
        ("90", "90.000000"),
        (" 180\u{B0} ", "180.000000"),
        ("-90", "270.000000"),
        ("360", "0.000000"),
        ("22.5", "22.500000"),
        ("", "270.000000"),
        ("  ", "270.000000"),
    ] {
        assert_eq!(turned_by_field("JLCPCB turn", written).as_deref(), Ok(expected), "{written:?}");
    }
    assert_eq!(turned_by_field("jlcpcb Turn ", "90").as_deref(), Ok("90.000000"));
}

#[test]
fn t_fab_11_a_turn_that_is_no_angle_is_refused_with_the_name_of_the_component() {
    for written in ["left", "90 degrees", "22,5", "NaN", "inf", "1e300", "\u{B0}"] {
        let refused = FabricationError::NotATurn { reference: "U1".into(), written: written.into() };
        assert_eq!(turned_by_field("JLCPCB turn", written), Err(refused), "{written}");
    }
}
