use allsmith_model_reader::ModelKind;

use crate::{model, names, read_file};

#[test]
fn t_reader_01_each_model_has_its_name_its_kind_and_its_pins() {
    let found = read_file(
        "\
.model D1 D(IS=1n)
.MODEL Q1 npn (BF=200)
.model Q2 PNP
.model Q3 lpnp BF=50
.model M1 NMOS(LEVEL=1 VTO=2)
.model M2 PMOS VTO=-2
.model M3 VDMOS(VTO=3 KP=20)
.model M4 VDMOS pchan VTO=-3
.model J1 NJF(VTO=-2)
.model J2 PJF
.model R1 RES(TC1=1m)
.model C1 CAP
.model L1 IND(IL1=0)
.model S1 VSWITCH(RON=10m VON=2 VOFF=1)
.model S2 SW(VT=1 VH=0.1)
.model S3 ISWITCH(ION=10m IOFF=5m)
.model S4 CSW(IT=1m)
.subckt REG in out gnd
R1 in out 10
R2 out gnd 1k
.ends REG
",
    );
    assert_eq!(found.refused, []);
    let kinds: Vec<_> = found.models.iter().map(|model| (&*model.name, model.kind, model.pins.join(" "))).collect();
    let expected = [
        ("D1", ModelKind::Diode, "A K"),
        ("Q1", ModelKind::Npn, "C B E"),
        ("Q2", ModelKind::Pnp, "C B E"),
        ("Q3", ModelKind::Pnp, "C B E"),
        ("M1", ModelKind::Nmos, "D G S"),
        ("M2", ModelKind::Pmos, "D G S"),
        ("M3", ModelKind::Nmos, "D G S"),
        ("M4", ModelKind::Pmos, "D G S"),
        ("J1", ModelKind::Njf, "D G S"),
        ("J2", ModelKind::Pjf, "D G S"),
        ("R1", ModelKind::Resistor, "1 2"),
        ("C1", ModelKind::Capacitor, "1 2"),
        ("L1", ModelKind::Inductor, "1 2"),
        ("S1", ModelKind::Switch, "1 2 C+ C-"),
        ("S2", ModelKind::Switch, "1 2 C+ C-"),
        ("S3", ModelKind::CurrentSwitch, "1 2 C+ C-"),
        ("S4", ModelKind::CurrentSwitch, "1 2 C+ C-"),
        ("REG", ModelKind::Part, "in out gnd"),
    ];
    assert_eq!(kinds, expected.map(|(name, kind, pins)| (name, kind, pins.to_owned())));
}

#[test]
fn t_reader_01_a_bare_model_comes_out_as_a_part() {
    let diode = model(".model FAST D(IS=2n N=1.5)");
    assert_eq!(diode.lines, [".subckt FAST A K", "D1 A K FAST", ".model FAST D(IS=2n N=1.5)", ".ends FAST"]);
    let resistor = model(".model WIRE R(TC1=4m)");
    let expected = [".subckt WIRE 1 2", "R1 1 2 WIRE {value}", ".model WIRE R(TC1=4m)", ".ends WIRE"];
    assert_eq!((resistor.lines, resistor.needs), (expected.map(str::to_owned).to_vec(), vec!["value".to_owned()]));
}

#[test]
fn t_reader_01_a_model_inside_a_part_is_not_one_of_the_file() {
    let found = read_file(
        "\
.subckt OUTER a b
D1 a b INSIDE
X1 a b HALF
.model INSIDE D(IS=1n)
.subckt HALF p q
R1 p q 1k
.ends HALF
.ends OUTER
",
    );
    assert_eq!(names(&found.models), ["OUTER"]);
    assert_eq!(found.models[0].kind, ModelKind::Part);
}

#[test]
fn t_reader_01_letters_line_ends_and_encoding_do_not_matter() {
    let expected = [".subckt Amp in out", "R1 in out 1k", ".ends Amp"];
    let text = "* für 1 µA\r\n.SubCkt Amp in out\r\nR1 in out 1K ; 5 µV\r\n.ENDS\r\n";
    let latin_1: Vec<u8> = text.chars().map(|sign| u8::try_from(sign).unwrap()).collect();
    let with_mark = format!("\u{feff}{text}");
    let old_mac = text.replace("\r\n", "\r");
    for file in [text.as_bytes(), &latin_1, with_mark.as_bytes(), old_mac.as_bytes()] {
        assert_eq!(read_file(file).models[0].lines, expected);
    }
}

/// Whoever places a transistor by its pins has to be sure of their order.
#[test]
fn a_part_with_one_transistor_is_only_one_when_its_pins_have_the_usual_order() {
    let part = |pins: &str| model(&format!(".subckt T {pins}\nM1 D G S S T\n.model T NMOS\n.ends"));
    assert_eq!(part("D G S").kind, ModelKind::Nmos);
    assert_eq!(part("G D S").kind, ModelKind::Part);
}
