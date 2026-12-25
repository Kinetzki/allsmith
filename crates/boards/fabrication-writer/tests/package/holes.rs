use std::sync::Arc;

use allsmith_electronics_model::{testing::via, *};

use crate::bench::{Bench, footprint, long, mm, pad, rectangle, round, size};

const HEAD: [&str; 3] = ["M48", "FMAT,2", "METRIC"];
const START: [&str; 3] = ["%", "G90", "G05"];

fn file(tools: &[&'static str], holes: &[&'static str]) -> Vec<&'static str> {
    [&HEAD[..], tools, &START, holes, &["M30"]].concat()
}

fn holed(kind: PadKind, at: Point, hole: Size, angle: i32) -> Pad {
    let layers = ["*.Cu", "*.Mask"];
    Pad { at, hole: Some(hole), angle: Angle::from_degrees(angle), ..pad(kind, rectangle(2.0, 3.0), &layers) }
}

/// Line by line what kicad-cli 10.0.8 writes for such a board, apart from the name of the program and the date.
#[test]
fn t_fab_04_a_drill_file_looks_like_one_from_kicad() {
    let mut bench = Bench::new(4);
    bench.board.vias = vec![via("GND", mm(5.0, 5.0))];
    let pin = holed(PadKind::Through, mm(0.0, 0.0), size(1.0, 1.0), 0);
    bench.place("J1", footprint(vec![pin]), 30.0, 25.0);
    let version = env!("CARGO_PKG_VERSION");
    let expected = format!(
        "M48\n\
         ; DRILL file allsmith {version}\n\
         ; FORMAT={{-:-/ absolute / metric / decimal}}\n\
         ; #@! TF.GenerationSoftware,allsmith,allsmith,{version}\n\
         ; #@! TF.FileFunction,Plated,1,4,PTH\n\
         FMAT,2\n\
         METRIC\n\
         ; #@! TA.AperFunction,Plated,PTH,ViaDrill\n\
         T1C0.300\n\
         ; #@! TA.AperFunction,Plated,PTH,ComponentDrill\n\
         T2C1.000\n\
         %\nG90\nG05\nT1\nX5.0Y5.0\nT2\nX30.0Y25.0\nM30\n"
    );
    assert_eq!(bench.package().text("PTH.drl"), expected);
}

#[test]
fn t_fab_04_plated_and_unplated_holes_are_in_different_files() {
    let mut bench = Bench::new(2);
    let mounting = pad(PadKind::Hole, round(3.2), &["*.Cu", "*.Mask"]);
    bench.place("H1", footprint(vec![Pad { hole: Some(size(3.2, 3.2)), ..mounting }]), 3.0, 3.0);
    let pads = [(0.0, 1.0), (2.54, 1.0), (5.08, 0.8)];
    let pads = pads.map(|(x, width)| holed(PadKind::Through, mm(x, 0.0), size(width, width), 0));
    bench.place("J1", footprint(pads.to_vec()), 10.0, 10.0);
    let package = bench.package();
    let plated = file(&["T1C0.800", "T2C1.000"], &["T1", "X15.08Y10.0", "T2", "X10.0Y10.0", "X12.54Y10.0"]);
    assert_eq!(package.drilled("PTH"), plated);
    assert_eq!(package.drilled("NPTH"), file(&["T1C3.200"], &["T1", "X3.0Y3.0"]));
    let unplated = package.text("NPTH.drl");
    assert!(unplated.contains("TF.FileFunction,NonPlated,1,2,NPTH\n"));
    assert!(unplated.contains("TA.AperFunction,NonPlated,NPTH,ComponentDrill\n"));
}

/// A slot of 0.6 by 1.7 mm is cut by a tool of 0.6 mm that moves by 1.1 mm.
#[test]
fn t_fab_04_slots_are_routed_from_end_to_end() {
    let mut bench = Bench::new(2);
    let pads = [
        holed(PadKind::Through, mm(-4.32, 3.105), size(0.6, 1.7), 0),
        holed(PadKind::Through, mm(0.0, 0.0), size(0.6, 0.6), 0),
        holed(PadKind::Through, mm(4.0, 0.0), size(0.6, 1.7), 90),
        holed(PadKind::Hole, mm(0.0, 3.0), size(2.0, 1.0), 0),
    ];
    bench.place("J1", footprint(pads.to_vec()), 45.0, 25.0);
    let package = bench.package();
    let slot = |from, to| ["T1", from, "M15", to, "M16", "G05"];
    let round = ["T1", "X45.0Y25.0"];
    let upright = slot("G00X40.68Y27.555", "G01X40.68Y28.655");
    let level = slot("G00X49.55Y25.0", "G01X48.45Y25.0");
    assert_eq!(package.drilled("PTH"), file(&["T1C0.600"], &[&round[..], &upright, &level[1..]].concat()));
    let unplated = slot("G00X44.5Y28.0", "G01X45.5Y28.0");
    assert_eq!(package.drilled("NPTH"), file(&["T1C1.000"], &unplated));
}

#[test]
fn t_fab_04_buried_and_blind_vias_have_a_file_for_each_pair_of_layers() {
    let mut bench = Bench::new(4);
    let [first, second] = [1, 2].map(|number| CopperLayer::inner(number).unwrap());
    let pairs = [
        (CopperLayer::FRONT, CopperLayer::BACK),
        (CopperLayer::FRONT, first),
        // The order of the two layers does not matter.
        (second, first),
        (CopperLayer::BACK, second),
        (first, second),
    ];
    for ((from, to), x) in pairs.into_iter().zip(1..) {
        let hole = if x == 5 { long(0.2) } else { long(0.3) };
        let at = mm(f64::from(x), 5.0);
        bench.board.vias.push(Arc::new(Via { from, to, hole, ..Via::clone(&via("GND", at)) }));
    }
    let package = bench.package();
    let names: Vec<_> = package.names.iter().filter(|name| name.ends_with(".drl")).collect();
    let expected = ["PTH", "NPTH", "front-in1", "in1-in2", "in2-back"].map(|name| format!("Main-{name}.drl"));
    assert_eq!(names, expected.iter().collect::<Vec<_>>());
    let cases = [
        ("PTH", "Plated,1,4,PTH", "Plated,PTH", file(&["T1C0.300"], &["T1", "X1.0Y5.0"])),
        ("front-in1", "Plated,1,2,Blind", "Plated,Buried", file(&["T1C0.300"], &["T1", "X2.0Y5.0"])),
        (
            "in1-in2",
            "Plated,2,3,Buried",
            "Plated,Buried",
            file(&["T1C0.200", "T2C0.300"], &["T1", "X5.0Y5.0", "T2", "X3.0Y5.0"]),
        ),
        ("in2-back", "Plated,3,4,Blind", "Plated,Buried", file(&["T1C0.300"], &["T1", "X4.0Y5.0"])),
    ];
    for (name, content, kind, expected) in cases {
        assert_eq!(package.drilled(name), expected, "{name}");
        let text = package.text(&format!("{name}.drl"));
        assert!(text.contains(&format!("; #@! TF.FileFunction,{content}\n")), "{text}");
        assert!(text.contains(&format!("; #@! TA.AperFunction,{kind},ViaDrill\n")), "{text}");
    }
}

/// An unplated hole as wide as its pad leaves no copper, but the solder mask stays open around it.
#[test]
fn t_fab_04_only_a_pad_wider_than_its_unplated_hole_leaves_a_ring() {
    let unplated = |shape, hole| Pad { hole: Some(hole), ..pad(PadKind::Hole, shape, &["*.Cu", "*.Mask"]) };
    let ring = vec!["WasherPad: circle 5 at 10,10; no net; pin H1.1; of H1".to_owned()];
    let cases = [
        (round(3.2), size(3.2, 3.2), Vec::new(), "circle 3.2"),
        (PadShape::Oval { size: size(3.0, 2.0) }, size(3.0, 2.0), Vec::new(), "obround 3x2"),
        (round(5.0), size(3.2, 3.2), ring, "circle 5"),
    ];
    for (shape, hole, copper, mask) in cases {
        let mut bench = Bench::new(2);
        bench.place("H1", footprint(vec![unplated(shape, hole)]), 10.0, 10.0);
        let package = bench.package();
        assert_eq!(package.layer("F_Cu").described(), copper);
        assert_eq!(package.layer("B_Cu").described(), copper);
        assert_eq!(package.layer("F_Mask").described(), [format!("Material: {mask} at 10,10; of H1")]);
    }
}

/// The format counts in micrometres. Nothing may become a place such as `-0.0` or lose its decimals. The last two lie
/// in the middle between two steps, where kicad-cli 10.0.8 wrote the same.
#[test]
fn t_fab_04_places_are_written_in_whole_micrometres() {
    let cases = [
        (0, "0.0"),
        (499, "0.0"),
        (-499, "0.0"),
        (500, "0.001"),
        (-1_000, "-0.001"),
        (1_234_567, "1.235"),
        (-12_340_000, "-12.34"),
        (100_000_000, "100.0"),
        (176_462_500, "176.463"),
        (302_804_500, "302.804"),
    ];
    for (nanometres, expected) in cases {
        let mut bench = Bench::new(2);
        bench.board.vias = vec![via("GND", Point::nm(nanometres, 0))];
        let place = format!("X{expected}Y0.0");
        assert_eq!(bench.package().drilled("PTH")[8], place, "{nanometres} nm");
    }
}
