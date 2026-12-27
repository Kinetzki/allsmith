//! The name `GND`, which most simulators take for 0 V (A435).

use crate::{element, inside, model, reason, refusal};

#[test]
fn t_reader_15_gnd_is_0_volts_where_it_is_no_pin() {
    for (written, expected) in [
        ("R1 a GND 1k", "R1 a 0 1k"),
        ("R1 a gnd! 1k", "R1 a gnd! 1k"),
        ("R1 a agnd 1k", "R1 a agnd 1k"),
        ("E1 a b (a,Gnd) 2", "E1 a b a 0 2"),
        ("B1 a gnd V={V(b,GND)+V(gnd)}", "B1 a 0 V={V(b,0)+V(0)}"),
    ] {
        assert_eq!(element(written), expected);
    }
    let with_part = inside(".subckt x a b\nX1 a gnd LOW\n.ends\n.subckt LOW p q\nR1 p q 1k\n.ends");
    assert_eq!(with_part, ["X1 a 0 LOW"]);
}

#[test]
fn t_reader_15_a_pin_called_gnd_stays_a_pin() {
    let file = "\
.subckt x a GND
R1 a gnd 1k
E1 b gnd VALUE={V(a,GND)}
X1 b INNER
.subckt INNER a
R1 a gnd 1k
.ends
.ends
";
    let model = model(file);
    let expected = [
        ".subckt x a GND",
        "R1 a gnd 1k",
        "E1 b gnd VALUE={V(a,GND)}",
        "X1 b INNER",
        ".subckt INNER a",
        "R1 a 0 1k",
        ".ends INNER",
        ".ends x",
    ];
    assert_eq!(model.pins, ["a", "GND"]);
    assert_eq!(model.lines, expected);
}

/// The simulator would put a 0 there.
#[test]
fn t_reader_15_values_called_gnd_get_a_mark() {
    let lines = inside(".subckt x a b\nE1 a b VALUE={max(gnd,f(2))}\n.param gnd=5\n.func f(GND) {GND*3}\n.ends");
    assert_eq!(lines, [".param gnd_=5", ".func f(gnd_) {GND_*3}", "E1 a b VALUE={max(gnd_,f(2))}"]);
}

/// Whether it is a pin depends on the part that calls the function.
#[test]
fn t_reader_15_other_uses_of_gnd_are_refused() {
    let function = "B1 a b V={f(1)}\n.func f(q) {q*V(gnd)}";
    assert_eq!(reason(function), "a function that uses the net gnd is not supported");
    assert_eq!(refusal(".model GND D").reason, "it cannot be called GND");
}
