use std::collections::BTreeMap;

use allsmith_board_sync::follow;
use allsmith_electronics_model::{
    Area, AreaFill, AreaId, AreaKind, Board, BoardEdit, BoardId, Catalog, ComponentId, CopperLayer, LayerSet,
    NamedClass, NetClass, NetName, Point, apply,
    testing::{track, via},
};
use allsmith_electronics_state::{Net, NetPin, Netlist};

/// Six components with two pins each, called by letters: `b2` is pin 2 of the second one.
struct Bench([ComponentId; 6]);

impl Bench {
    fn new() -> Self {
        Self(std::array::from_fn(|_| ComponentId::new()))
    }

    fn netlist(&self, nets: &[(&str, &str)]) -> Netlist {
        let pin = |text: &str| {
            let (letter, number) = text.split_at(1);
            NetPin { component: self.0[usize::from(letter.as_bytes()[0] - b'a')], number: number.into() }
        };
        let nets = nets.iter().map(|(name, pins)| Net {
            name: NetName::new(name),
            is_named: true,
            pins: pins.split(' ').map(pin).collect(),
            wires: Vec::new(),
        });
        Netlist::new(nets.collect(), Vec::new(), BTreeMap::new())
    }
}

/// A track, a via and an area of each net, and a net class for it.
fn board(nets: &[&str]) -> Board {
    let mut board = Board::new(BoardId::new(), "Main", None);
    for net in nets {
        let corners = [Point::ORIGIN, Point::um(1000, 0), Point::um(1000, 1000)];
        board.tracks.extend(track(net, CopperLayer::FRONT, &corners[..2]));
        board.vias.push(via(net, corners[0]));
        let kind = AreaKind::Copper { net: Some(NetName::new(net)), priority: 0, fill: AreaFill::default() };
        let layers = LayerSet::from_names(["F.Cu"]).unwrap();
        let (id, name, outline) = (AreaId::new(), String::new(), corners.to_vec());
        board.areas.push(Area { id, name, layers, outline, cutouts: Vec::new(), kind }.into());
        let (name, nets) = (format!("Class of {net}"), vec![NetName::new(net)]);
        board.rules.classes.push(NamedClass { name, class: NetClass::default(), nets });
    }
    board
}

/// The nets that everything on the board belongs to afterwards, one entry for each of `nets`.
fn followed(nets: &[&str], before: &Netlist, after: &Netlist) -> Vec<String> {
    let board = board(nets);
    let edits = follow(&board, before, after);
    let board = apply::edited_board(&board, None, Catalog { symbols: &[], footprints: &[] }, &edits).unwrap();
    let names =
        |found: Vec<Option<&NetName>>| found.into_iter().map(|net| net.unwrap().to_string()).collect::<Vec<_>>();
    let tracks = names(board.tracks.iter().map(|track| track.net.as_ref()).collect());
    assert_eq!(names(board.vias.iter().map(|via| via.net.as_ref()).collect()), tracks);
    assert_eq!(names(board.areas.iter().map(|area| area.kind.net()).collect()), tracks);
    let classes = board.rules.classes.iter().zip(&tracks).filter(|(class, _)| !class.nets.is_empty());
    classes.for_each(|(class, net)| assert_eq!(class.nets, [NetName::new(net)], "the net keeps its class"));
    tracks
}

#[test]
fn t_sync_01_copper_and_class_follow_a_net_to_its_new_name() {
    let bench = Bench::new();
    let cases = [
        ("somebody named it", vec![("Net-(R1-1)", "a1 b1")], vec![("OUT", "a1 b1")], vec!["OUT"]),
        ("its first pin is gone", vec![("Net-(R1-1)", "a1 b1 c1")], vec![("Net-(R2-1)", "b1 c1")], vec!["Net-(R2-1)"]),
        ("a pin came", vec![("Net-(R2-1)", "b1 c1")], vec![("Net-(R1-1)", "a1 b1 c1")], vec!["Net-(R1-1)"]),
        ("two swapped", vec![("A", "a1 b1"), ("B", "c1 d1")], vec![("B", "a1 b1"), ("A", "c1 d1")], vec!["B", "A"]),
        ("two became one", vec![("A", "a1 b1"), ("B", "c1 d1")], vec![("B", "a1 b1 c1 d1")], vec!["B", "B"]),
        (
            "a KiCad board that is older than its schematic",
            vec![("/SDA", "a1 b1 c1"), ("/SCL", "a2 b2 c2")],
            vec![("SDA", "a1 b1 c2"), ("SCL", "a2 b2 c1")],
            vec!["SDA", "SCL"],
        ),
    ];
    for (name, before, after, expected) in cases {
        let nets: Vec<&str> = before.iter().map(|(net, _)| *net).collect();
        assert_eq!(followed(&nets, &bench.netlist(&before), &bench.netlist(&after)), expected, "{name}");
    }
}

#[test]
fn a_name_stays_when_nothing_better_is_known() {
    let bench = Bench::new();
    let before = bench.netlist(&[("A", "a1 b1 c1 d1"), ("GONE", "e1 f1")]);
    let after = bench.netlist(&[("A", "c1 d1"), ("NEW", "a1 b1")]);
    assert_eq!(followed(&["A", "GONE", "STRANGER"], &before, &after), ["A", "GONE", "STRANGER"]);
    let first_pin = bench.netlist(&[("X", "c1 d1"), ("Y", "a1 b1")]);
    assert_eq!(followed(&["A"], &before, &first_pin), ["Y"]);
}

#[test]
fn a_board_that_names_none_of_the_changed_nets_stays_as_it_is() {
    let bench = Bench::new();
    let (before, after) = (bench.netlist(&[("A", "a1 b1")]), bench.netlist(&[("B", "a1 b1")]));
    assert_eq!(follow(&board(&["C"]), &before, &after), []);
    let names = [("A".into(), "B".into())].into();
    assert_eq!(follow(&board(&["A", "C"]), &before, &after), [BoardEdit::RenameNets { names }]);
}
