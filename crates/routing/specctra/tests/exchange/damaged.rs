//! T-DSN-04: results that nothing is taken from.

use allsmith_copper_geometry::testing::{NET, round, surface_pad};
use allsmith_electronics_model::Side;
use allsmith_specctra::{BadResult, RouterInput, read};

use crate::support::{board, input, result, routed};

/// N1 is to be routed and N2 is not.
fn sample() -> RouterInput {
    let mut scene = board(2);
    scene.pad(surface_pad(round(0.5)), [0.0, 0.0], Side::Front);
    scene.pad_of("GND", surface_pad(round(0.5)), [5.0, 0.0], Side::Front);
    input(&scene, &[NET])
}

fn wire(net: &str, layer: &str, width: &str, end: &str) -> String {
    format!("(net {net} (wire (path {layer} {width} 0 0 {end}) (type protect)))")
}

#[test]
fn t_dsn_04_a_result_that_was_cut_off_is_refused() {
    let whole = result(&wire("N1", "L1", "2000", "10000 0"));
    let input = sample();
    assert_eq!(read(whole.as_bytes(), &input.names).unwrap().tracks.len(), 1);
    for length in 0..whole.trim_end().len() {
        let refused = read(&whole.as_bytes()[..length], &input.names).unwrap_err();
        assert!(matches!(refused, BadResult::CutOff | BadResult::Unreadable), "after {length} bytes: {refused}");
    }
}

#[test]
fn t_dsn_04_what_the_board_does_not_have_is_refused() {
    let input = sample();
    let good = wire("N1", "L1", "2000", "10000 0");
    let via = |kind: &str, place: &str| format!("(net N1 (via {kind} {place} (type protect)))");
    let mut cases = vec![];
    for net in ["N2", "N3", "N0", "N01", "N+1", "N", "SDA", "W1", "N99999999999999999999", "\"\"", "Ω1"] {
        cases.push((wire(net, "L1", "2000", "10000 0"), BadResult::UnknownNet));
        cases.push((format!("(net {net} (via V1 0 0 (type protect)))"), BadResult::UnknownNet));
    }
    for layer in ["L3", "L0", "signal", "F.Cu", "\"\""] {
        cases.push((wire("N1", layer, "2000", "10000 0"), BadResult::UnknownLayer));
    }
    for kind in ["V2", "V0", "T1", "\"\""] {
        cases.push((via(kind, "0 0"), BadResult::UnknownVia));
    }
    // The board reaches from -20 to 20 mm and from -15 to 15 mm, and the router rounds what it is given.
    for place in ["200011 0", "0 -150011", "1e9 0", "0 -1e300", "nan 0", "0 inf", "99999999999999999999999999 0"] {
        cases.push((wire("N1", "L1", "2000", place), BadResult::OutsideBoard));
        cases.push((via("V1", place), BadResult::OutsideBoard));
    }
    for width in ["0", "-2000", "0.001", "10000001", "1e300", "nan", "-inf"] {
        cases.push((wire("N1", "L1", width, "10000 0"), BadResult::BadWidth));
    }
    for (width, end) in [("wide", "0 0"), ("2000", "10000"), ("2000", "10000 0 5"), ("2000", "a b"), ("(2000)", "0 0")]
    {
        cases.push((wire("N1", "L1", width, end), BadResult::Unreadable));
    }
    for (bad, expected) in cases {
        for nets in [bad.clone(), format!("{good} {bad}"), format!("{bad} {good}")] {
            assert_eq!(routed(&input, &nets), Err(expected.clone()), "{nets}");
        }
    }
}

#[test]
fn t_dsn_04_places_up_to_the_edge_are_accepted() {
    let input = sample();
    for end in ["200000 150000", "-200002 -150002"] {
        assert_eq!(routed(&input, &wire("N1", "L1", "10000000", end)).unwrap().tracks.len(), 1, "{end}");
    }
}

#[test]
fn t_dsn_04_only_results_in_the_right_unit_are_read() {
    let input = sample();
    let good = result(&wire("N1", "L1", "2000", "10000 0"));
    let unit = "(routes\n    (resolution um 10)";
    assert_eq!(good.matches(unit).count(), 1);
    for other in ["(resolution um 100)", "(resolution mil 10)", "(resolution um 10 10)", ""] {
        let text = good.replace(unit, &format!("(routes\n    {other}"));
        assert_eq!(read(text.as_bytes(), &input.names), Err(BadResult::UnknownUnit), "{other:?}");
    }
    for (name, text) in [
        ("a board", "(pcb board (routes (resolution um 10)))".to_owned()),
        ("without routes", "(session board.ses (base_design board.dsn))".to_owned()),
        ("more behind the end", format!("{good} (session x)")),
        ("a page", "<html><body>404</body></html>".to_owned()),
    ] {
        let refused = read(text.as_bytes(), &input.names).unwrap_err();
        assert!(matches!(refused, BadResult::Unreadable | BadResult::CutOff), "{name}: {refused}");
    }
}

#[test]
fn t_dsn_04_a_result_that_is_far_too_large_is_refused() {
    let input = sample();
    let good = result(&wire("N1", "L1", "2000", "10000 0"));
    let mut large = good.clone().into_bytes();
    large.resize(50_000_001, b' ');
    assert_eq!(read(&large, &input.names), Err(BadResult::TooLarge));

    let tracks = |count: usize| {
        // Far enough apart that no two of them can mean the same place.
        let end = |index: usize| (100 * (index % 400) + 100, 100 * (index / 400));
        let wires = (0..count).map(end).map(|(x, y)| format!("(wire (path L1 2000 {x} {y} 0 0))"));
        format!("(net N1 {})", wires.collect::<String>())
    };
    assert_eq!(routed(&input, &tracks(100_000)).unwrap().tracks.len(), 100_000);
    assert_eq!(routed(&input, &tracks(100_001)), Err(BadResult::TooManyTracks));
    let vias = |count: usize| {
        let vias = (0..count).map(|index| format!("(via V1 {} {})", 100 * (index % 200), 100 * (index / 200)));
        format!("(net N1 {})", vias.collect::<String>())
    };
    assert_eq!(routed(&input, &vias(20_000)).unwrap().vias.len(), 20_000);
    assert_eq!(routed(&input, &vias(20_001)), Err(BadResult::TooManyVias));
}

/// However deep the lists are, nothing overflows.
#[test]
fn t_dsn_04_nested_lists_do_no_harm() {
    let input = sample();
    let depth = 5_000_000;
    let (open, closed) = ("(".repeat(depth), ")".repeat(depth));
    assert_eq!(read(open.as_bytes(), &input.names), Err(BadResult::Unreadable));
    let good = result(&wire("N1", "L1", "2000", "10000 0"));
    let deep = good.replace("(was_is\n", &format!("(was_is {open}{closed}\n"));
    assert_eq!(read(deep.as_bytes(), &input.names).unwrap().tracks.len(), 1);
    assert_eq!(read(b"(session (a (((", &input.names), Err(BadResult::CutOff));
    assert_eq!(read(&[b'(', 0xff, 0xfe, b')'], &input.names), Err(BadResult::Unreadable));
}
