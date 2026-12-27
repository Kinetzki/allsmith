//! Text that has a meaning in one of the formats must arrive as it was written, and nothing else may happen.

use std::sync::Arc;

use allsmith_electronics_model::*;
use allsmith_electronics_state::{CircuitState, FootprintOwner, Netlist};
use allsmith_fabrication_writer::package;
use gerber_parser::gerber_types::{Net, Pin};

use crate::{
    bench::{Bench, footprint, pad, round},
    reader::Package,
};

struct Case {
    text: &'static str,
    /// As the Gerber specification asks for it in a field.
    field: &'static str,
    /// As RFC 4180 asks for it in a cell, with an apostrophe where a spreadsheet would calculate.
    cell: &'static str,
}

const CASES: [Case; 20] = [
    Case { text: "plain-1.5_k (x)", field: "plain-1.5_k (x)", cell: r#""plain-1.5_k (x)""# },
    Case { text: "a,b", field: r"a\u002Cb", cell: r#""a,b""# },
    Case { text: r#"a"b"#, field: r#"a"b"#, cell: r#""a""b""# },
    Case { text: r#"",=1+1,""#, field: r#""\u002C=1+1\u002C""#, cell: r#"""",=1+1,""""# },
    Case { text: "a\nb", field: r"a\u000Ab", cell: "\"a\nb\"" },
    Case { text: "a\r\nb", field: r"a\u000D\u000Ab", cell: "\"a\r\nb\"" },
    Case { text: "=1+1", field: "=1+1", cell: r#""'=1+1""# },
    Case { text: "+1", field: "+1", cell: r#""'+1""# },
    Case { text: "-5V", field: "-5V", cell: r#""'-5V""# },
    Case { text: "@SUM(A1)", field: "@SUM(A1)", cell: r#""'@SUM(A1)""# },
    Case { text: "\t=1+1", field: r"\u0009=1+1", cell: "\"'\t=1+1\"" },
    Case { text: "\n =1+1", field: r"\u000A =1+1", cell: "\"'\n =1+1\"" },
    Case { text: "\u{FF1D}1", field: r"\uFF1D1", cell: "\"'\u{FF1D}1\"" },
    Case { text: "'=1", field: "'=1", cell: r#""'=1""# },
    Case { text: "%", field: r"\u0025", cell: r#""%""# },
    Case { text: "*%M02*", field: r"\u002A\u0025M02\u002A", cell: r#""*%M02*""# },
    Case { text: r"\u0041", field: r"\u005Cu0041", cell: r#""\u0041""# },
    Case { text: "4,7 \u{3A9}", field: r"4\u002C7 \u03A9", cell: "\"4,7 \u{3A9}\"" },
    Case { text: "\u{6771}\u{4EAC}", field: r"\u6771\u4EAC", cell: "\"\u{6771}\u{4EAC}\"" },
    Case { text: "\u{1F600}\u{202E}", field: r"\U0001F600\u202E", cell: "\"\u{1F600}\u{202E}\"" },
];

/// A board whose only component has this text wherever a user can write one.
fn hostile(text: &str) -> Package {
    let mut circuit = testing::Sample::new().with("R", &["R1"]).circuit;
    let component = Arc::make_mut(&mut circuit.components[0]);
    component.reference = text.into();
    component.value = text.into();
    component.fields.insert(text.into(), text.into());

    let mut bench = Bench::new(2);
    bench.board.name = text.into();
    let pads = vec![Pad { number: text.into(), ..pad(PadKind::Surface, round(1.0), &["F.Cu", "F.Mask"]) }];
    let mut own = footprint(pads);
    own.source = Some(LibraryRef::new(text, text));
    own.reference_text.place.hidden = false;
    component.footprint = Some(own.id);
    let footprints = Some([(own.id, Arc::new(own.clone()))].into());
    let placed = bench.place(text, own, 10.0, 10.0);
    placed.owner = FootprintOwner::Component(component.id);
    placed.value = text.into();
    placed.nets = vec![Some(text.into())];
    let circuit = CircuitState {
        circuit: Arc::new(circuit),
        symbols: Default::default(),
        footprints,
        simulation_models: Default::default(),
        netlist: Netlist::default(),
        problems: Vec::new(),
    };
    Package::open(&package(&bench.state(), Some(&circuit)).unwrap())
}

#[test]
fn t_fab_06_names_in_gerber_files_are_escaped() {
    for Case { text, field, .. } in CASES {
        let package = hostile(text);
        let copper = package.layer("F_Cu");
        let [pad] = copper.objects.as_slice() else { panic!("{text:?} changed what is drawn") };
        assert_eq!(pad.net, Some(Net::Connected(vec![field.into()])), "{text:?}");
        let pin = Pin { refdes: field.into(), name: field.into(), function: None };
        assert_eq!((&pad.pin, pad.component.as_deref()), (&Some(pin), Some(field)), "{text:?}");
        for file in package.names.iter().filter(|name| name.ends_with(".gbr")) {
            let layer = file.rsplit_once('-').unwrap().1;
            assert!(package.text(layer).is_ascii(), "{file}");
            package.layer(layer.trim_end_matches(".gbr"));
        }
    }
}

#[test]
fn t_fab_06_cells_are_quoted_and_never_formulas() {
    for Case { text, cell, .. } in CASES {
        let package = hostile(text);
        let positions =
            format!("Ref,Val,Package,PosX,PosY,Rot,Side\r\n{cell},{cell},{cell},10.000000,10.000000,0.000000,top\r\n");
        assert_eq!(package.text("positions.csv"), positions, "{text:?}");
        // The library and the name of the footprint share a cell.
        let inner = |cell: &str| cell[1..cell.len() - 1].to_owned();
        let name = inner(cell).strip_prefix('\'').filter(|_| !text.starts_with('\'')).map(str::to_owned);
        let footprint = format!("\"{}:{}\"", inner(cell), name.unwrap_or_else(|| inner(cell)));
        let bill = format!(
            "\"Refs\",\"Value\",\"Footprint\",\"Qty\",\"DNP\",{cell}\r\n{cell},{cell},{footprint},\"1\",\"\",{cell}\r\n"
        );
        assert_eq!(package.text("bom.csv"), bill, "{text:?}");
    }
}

#[test]
fn t_fab_06_the_name_of_the_board_becomes_one_that_every_system_takes() {
    let cases = [
        ("Main_v2-B", "Main_v2-B"),
        ("Main board 1.0", "Main_board_1_0"),
        ("../../etc/passwd", "______etc_passwd"),
        (r"C:\boards\*?", "C__boards___"),
        ("Stra\u{DF}e \u{6771}", "Stra_e__"),
        ("a\nb,\"%", "a_b___"),
    ];
    for (name, expected) in cases {
        let mut bench = Bench::new(2);
        bench.board.name = name.into();
        let names = bench.package().names;
        assert_eq!(names[0], format!("{expected}-F_Cu.gbr"));
        assert!(names.iter().all(|file| file.starts_with(&format!("{expected}-"))), "{names:?}");
    }
}
