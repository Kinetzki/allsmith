//! Boards that another program made for a circuit.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_builder::{OtherNet, PadNets, adopt};
use allsmith_electronics_model::{
    Board, CopperLayer, NamedClass, NetClass, NetName, Point,
    testing::{Sample, track, via},
};

/// `IN` at three resistors and `MID` between the first two.
fn divider() -> Sample {
    let sample = Sample::new().with("R", &["R1", "R2", "R3", "R4"]);
    let sample = sample.connect("IN", &[("R1", "1"), ("R3", "1"), ("R4", "1")]);
    sample.connect("MID", &[("R1", "2"), ("R2", "1")])
}

fn adopted(sample: &Sample, board: &Board, nets: &[(&str, &str, Option<&str>)]) -> (Board, Vec<OtherNet>) {
    let mut pads = PadNets::new();
    for (reference, pad, net) in nets {
        let numbers = pads.entry(sample.id_of(reference)).or_default();
        numbers.insert((*pad).to_owned(), net.map(NetName::new));
    }
    let symbols: BTreeMap<_, _> = sample.symbols.iter().map(|symbol| (symbol.id, Arc::clone(symbol))).collect();
    adopt(board, &pads, &sample.circuit, &symbols).unwrap()
}

#[test]
fn t_kicad_09_copper_gets_the_names_of_the_circuit() {
    let sample = divider();
    let mut board = sample.board();
    let corners = [Point::ORIGIN, Point::um(1000, 0)];
    for net in ["/In", "Net-(R1-Pad2)", "/Unused"] {
        board.tracks.extend(track(net, CopperLayer::FRONT, &corners));
        board.vias.push(via(net, corners[0]));
    }
    let nets = vec!["/In".into(), "/Unused".into()];
    board.rules.classes.push(NamedClass { name: "Wide".into(), class: NetClass::default(), nets });

    let kicad = [
        ("R1", "1", Some("/In")),
        ("R1", "2", Some("Net-(R1-Pad2)")),
        ("R2", "1", Some("Net-(R1-Pad2)")),
        ("R2", "2", None),
        ("R3", "1", Some("/In")),
        ("R3", "2", None),
        ("R4", "1", Some("/In")),
    ];
    let (board, others) = adopted(&sample, &board, &kicad);
    assert_eq!(others, [], "the same pins are connected, only the names differ");
    let names = board.tracks.iter().map(|track| track.net.as_ref().unwrap().as_str());
    assert_eq!(names.collect::<Vec<_>>(), ["IN", "MID", "/Unused"], "what no component has keeps its name");
    assert!(board.vias.iter().zip(&board.tracks).all(|(via, track)| via.net == track.net));
    assert_eq!(board.rules.classes[0].nets, ["IN".into(), "/Unused".into()]);
}

#[test]
fn t_kicad_09_pads_that_the_board_connects_differently_are_listed() {
    let sample = divider();
    let kicad = [
        ("R1", "1", Some("/In")),
        ("R1", "2", Some("/Mid")),
        ("R2", "1", Some("/In")),
        ("R2", "2", Some("/Out")),
        ("R3", "1", None),
        ("R3", "MP", Some("/In")),
        ("R4", "1", Some("/In")),
    ];
    let (_, others) = adopted(&sample, &sample.board(), &kicad);
    let other = |reference: &str, pad: &str, circuit: Option<&str>, board: Option<&str>| OtherNet {
        component: sample.id_of(reference),
        pad: pad.into(),
        circuit: circuit.map(NetName::new),
        board: board.map(NetName::new),
    };
    let expected = [
        other("R2", "1", Some("MID"), Some("IN")),
        other("R2", "2", None, Some("/Out")),
        other("R3", "1", Some("IN"), None),
        other("R3", "MP", None, Some("IN")),
    ];
    assert_eq!(others.len(), expected.len(), "{others:?}");
    assert!(expected.iter().all(|other| others.contains(other)), "{others:?}");
}
