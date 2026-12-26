//! Results as the simulator writes them, whole and damaged.

use std::collections::BTreeMap;

use allsmith_curve_reader::{ReadError, no_solution, read};
use allsmith_electronics_model::NetName;
use allsmith_simulation_state::{Axis, Curves, Names, Values};

fn names() -> Names {
    Names {
        nets: vec!["OUT".into(), "VIN".into()],
        components: vec!["R1".into(), "L7".into()],
        sources: vec!["supply".into()],
        loads: vec!["lamp".into()],
        pins: Vec::new(),
    }
}

fn file(plot: &str, flags: &str, points: usize, variables: &[&str], numbers: &[f64]) -> Vec<u8> {
    let mut header = format!(
        "Title: * allsmith\nDate: Sun Dec 27 03:34:17  2026\nCommand: ngspice-47, Build Dec 27 2026   03:26:21\n\
         Plotname: {plot}\nFlags: {flags}\nNo. Variables: {}\nNo. Points: {points}    \nVariables:\n",
        variables.len()
    );
    for (index, name) in variables.iter().enumerate() {
        header += &format!("\t{index}\t{name}\tvoltage\n");
    }
    let numbers = numbers.iter().flat_map(|number| number.to_le_bytes());
    (header + "Binary:\n").bytes().chain(numbers).collect()
}

/// Three points of the RC circuit.
fn over_time() -> Vec<u8> {
    let numbers = [0.0, 0.0, 5.0, 1e-3, 3.16, 5.0, 5e-3, 4.97, 5.0];
    file("Transient Analysis", "real", 3, &["time", "v(n1)", "v(n2)"], &numbers)
}

fn curves(axis: Axis, out: Values, vin: Values) -> Curves {
    let nets = [("OUT".into(), out), ("VIN".into(), vin)].into_iter().collect();
    Curves { axis, nets, currents: BTreeMap::new() }
}

#[test]
fn t_raw_01_curves_have_the_names_of_our_nets_and_all_points() {
    use Values::{Complex, Real};
    let expected = curves(Axis::Time(vec![0.0, 1e-3, 5e-3]), Real(vec![0.0, 3.16, 4.97]), Real(vec![5.0; 3]));
    assert_eq!(read(&over_time(), "", &names()), Ok(expected));

    let at_rest = file("Operating Point", "real", 1, &["v(n1)", "v(n2)"], &[4.0, 5.0]);
    assert_eq!(read(&at_rest, "", &names()), Ok(curves(Axis::AtRest, Real(vec![4.0]), Real(vec![5.0]))));

    let variables = ["frequency", "v(n2)", "v(n1)"];
    let numbers = [10.0, 5e-317, 1.0, 0.0, 0.9, -0.1, 100.0, 0.0, 1.0, 0.0, 0.5, -0.5];
    let over_frequency = file("AC Analysis", "complex", 2, &variables, &numbers);
    let expected = curves(
        Axis::Frequency(vec![10.0, 100.0]),
        Complex(vec![[0.9, -0.1], [0.5, -0.5]]),
        Complex(vec![[1.0, 0.0]; 2]),
    );
    assert_eq!(read(&over_frequency, "", &names()), Ok(expected));
}

#[test]
fn t_raw_01_the_current_into_a_pin_is_known_by_its_name() {
    let names = Names { pins: vec!["R1.1".into()], ..names() };
    let variables = ["v(n1)", "v(n2)", "i(vp1)"];
    let result = file("Operating Point", "real", 1, &variables, &[4.0, 5.0, 1e-3]);
    let read_back = read(&result, "", &names).unwrap();
    assert_eq!(read_back.currents, [("R1.1".into(), Values::Real(vec![1e-3]))].into_iter().collect());
    for variables in [["v(n1)", "v(n2)", "v(vp1)"], ["v(n1)", "v(n2)", "i(v1)"], ["v(n1)", "v(n2)", "i(vp2)"]] {
        let other = file("Operating Point", "real", 1, &variables, &[4.0, 5.0, 1e-3]);
        assert!(matches!(read(&other, "", &names), Err(ReadError::Damaged { .. })), "{variables:?}");
    }
    let without = file("Operating Point", "real", 1, &variables[..2], &[4.0, 5.0]);
    assert!(matches!(read(&without, "", &names), Err(ReadError::Damaged { .. })));
}

#[test]
fn t_raw_02_a_damaged_result_is_refused() {
    let whole = over_time();
    let text = |from: &str, to: &str| {
        let end = whole.windows(8).position(|bytes| bytes == b"Binary:\n").unwrap();
        let header = String::from_utf8(whole[..end].to_vec()).unwrap();
        assert!(header.contains(from), "{from}");
        [header.replace(from, to).as_bytes(), &whole[end..]].concat()
    };
    let with_number = |place: usize, number: f64| {
        let mut damaged = whole.clone();
        let start = damaged.len() - 9 * 8 + place * 8;
        damaged[start..start + 8].copy_from_slice(&number.to_le_bytes());
        damaged
    };
    for (name, damaged) in [
        ("empty", Vec::new()),
        ("cut off in its header", whole[..100].to_vec()),
        ("cut off in its numbers", whole[..whole.len() - 1].to_vec()),
        ("more than promised", [&*whole, &[0]].concat()),
        ("more points than there are", text("No. Points: 3", "No. Points: 4")),
        ("as many points as no computer has", text("No. Points: 3", "No. Points: 18446744073709551615")),
        ("a count that is no number", text("No. Points: 3", "No. Points: -3")),
        ("no variables", text("No. Variables: 3", "No. Variables: 0")),
        ("without its variables", text("\t0\ttime\tvoltage\n\t1\tv(n1)\tvoltage\n\t2\tv(n2)\tvoltage\n", "")),
        ("an unknown net", text("v(n2)", "v(n3)")),
        ("a net twice", text("v(n2)", "v(n1)")),
        ("a component", text("v(n2)", "v(r1)")),
        ("no time", text("\ttime\t", "\tv(n1)\t")),
        ("another plot", text("Transient Analysis", "Noise Spectral Density Curves")),
        ("another kind of numbers", text("Flags: real", "Flags: complex")),
        ("no number", with_number(4, f64::NAN)),
        ("without an end", with_number(4, f64::INFINITY)),
        ("back in time", with_number(3, 6e-3)),
    ] {
        assert!(matches!(read(&damaged, "", &names()), Err(ReadError::Damaged { .. })), "{name}");
    }
}

#[test]
fn t_raw_03_a_run_without_a_solution_says_where_and_when() {
    let nowhere = ReadError::NoSolution { places: Vec::new(), time: None };
    for (log, places, time, text) in [
        (
            "Warning: singular matrix:  check node n2\n\nWarning: singular matrix:  check node n2\n",
            vec!["VIN"],
            None,
            "the simulator found no solution at VIN",
        ),
        (
            "Warning: singular matrix:  check nodes n1 and l2#branch\nWarning: singular matrix:  check node v1#branch\n",
            vec!["OUT", "L7", "source supply"],
            None,
            "the simulator found no solution at OUT, L7, source supply",
        ),
        (
            "doAnalyses: TRAN:  Timestep too small; time = 1.25e-05, timestep = 1e-18: trouble with node \"n1\"\n",
            vec!["OUT"],
            Some(1.25e-5),
            "the simulator found no solution at OUT after 0.0000125 s",
        ),
        (
            "Warning: singular matrix:  check nodes inner1 and iload1\n",
            vec!["source supply", "load lamp"],
            None,
            "the simulator found no solution at source supply, load lamp",
        ),
        (
            "Error: The operating point could not be simulated successfully.\n",
            vec![],
            None,
            "the simulator found no solution",
        ),
    ] {
        let expected = ReadError::NoSolution { places: places.into_iter().map(str::to_owned).collect(), time };
        assert_eq!(expected.to_string(), text);
        assert_eq!(no_solution(log, &names()), Some(expected), "{log}");
    }
    let without_points = file("Operating Point", "real", 0, &["v(n1)", "v(n2)"], &[]);
    assert_eq!(read(&without_points, "", &names()), Err(nowhere));
    assert_eq!(no_solution("Note: Compatibility modes selected: ps lt a\nNo. of Data Rows : 1011\n", &names()), None);
}

#[test]
fn t_raw_04_numbers_do_not_count_when_the_log_warns_of_them() {
    let log =
        "Note: Starting dynamic gmin stepping\nWarning: singular matrix:  check node n1\n\nNo. of Data Rows : 3\n";
    assert_eq!(
        read(&over_time(), log, &names()),
        Err(ReadError::NoSolution { places: vec!["OUT".into()], time: None })
    );
}

#[test]
fn nets_keep_any_name() {
    let odd: NetName = "Net-(U1-PadA1) µ\"".into();
    let names = Names { nets: vec![odd.clone()], ..Names::default() };
    let result = file("Operating Point", "real", 1, &["v(n1)"], &[1.0]);
    assert_eq!(read(&result, "", &names).unwrap().nets.into_keys().collect::<Vec<_>>(), [odd]);
}
