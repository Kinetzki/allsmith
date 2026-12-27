//! T-ELEC-26: the value of a component as a number.

use allsmith_electronics_model::Passive::{self, Capacitor, Inductor, Resistor};

fn read(part: Passive, value: &str) -> Option<f64> {
    part.read(value).map(f64::from)
}

#[test]
fn t_elec_26_the_usual_ways_to_write_a_value_are_read() {
    for (part, value, expected) in [
        (Resistor, "4k7", 4700.0),
        (Resistor, "4.7k", 4700.0),
        (Resistor, "4.7 kΩ", 4700.0),
        (Resistor, "4K7", 4700.0),
        (Resistor, "0R1", 0.1),
        (Resistor, "R47", 0.47),
        (Resistor, "10R", 10.0),
        (Resistor, "10", 10.0),
        (Resistor, " 10 Ohm ", 10.0),
        (Resistor, "10\u{2126}", 10.0),
        (Resistor, "1M", 1e6),
        (Resistor, "2Meg", 2e6),
        (Resistor, "1G", 1e9),
        (Resistor, "1g", 1e9),
        (Resistor, "1m", 1e-3),
        (Resistor, "0", 0.0),
        (Resistor, "10k 1%", 1e4),
        (Resistor, "10k ±0.1% 63mW", 1e4),
        (Capacitor, "100n", 1e-7),
        (Capacitor, "100n 50V", 1e-7),
        (Capacitor, "10uF/25V", 1e-5),
        (Capacitor, "10 uF / 25 V", 1e-5),
        (Capacitor, "10\u{B5}", 1e-5),
        (Capacitor, "10\u{3BC}F", 1e-5),
        (Capacitor, "2n2", 2.2e-9),
        (Capacitor, "2n2F", 2.2e-9),
        (Capacitor, "100nf X7R", 1e-7),
        (Capacitor, "0.1F", 0.1),
        (Inductor, "4u7", 4.7e-6),
        (Inductor, "10mH 500mA", 1e-2),
    ] {
        assert_eq!(read(part, value), Some(expected), "{part:?} {value}");
    }
}

#[test]
fn t_elec_26_a_value_with_any_doubt_about_it_is_not_read() {
    for value in [
        "",
        " ",
        "DNP",
        "2,2k",
        "1,000",
        "-5",
        "+5",
        "1e999",
        "1e3",
        "inf",
        "NaN",
        ".",
        "1.2.3k",
        "4k7k",
        "4.7k7",
        "k",
        "10k or 22k",
        "10k DNP",
        "10k 25",
        "10k 25 DNP",
        "10kF",
        "10x",
        "10k\n.end",
        "R",
        "4k7.5",
    ] {
        assert_eq!(read(Resistor, value), None, "{value}");
    }
    for value in ["10", "0", "0u", "10M", "10k", "10f", "1R5", "10H", "22", "100 50V"] {
        assert_eq!(read(Capacitor, value), None, "{value}");
    }
    assert_eq!(read(Resistor, &"9".repeat(400)), None, "larger than any number");
    assert_eq!(read(Inductor, "R47"), None);
}

#[test]
fn only_the_letters_of_a_resistor_capacitor_or_inductor_need_no_model() {
    assert_eq!(["R", "C", "L"].map(Passive::from_prefix), [Some(Resistor), Some(Capacitor), Some(Inductor)]);
    assert_eq!(["RN", "r", "", "U"].map(Passive::from_prefix), [None; 4]);
}
