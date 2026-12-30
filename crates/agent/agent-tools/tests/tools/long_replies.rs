//! Replies about large circuits and boards.

use std::sync::Arc;

use allsmith_electronics_model::{
    Board, BoardId, CopperLayer, NamedClass, NetClass, PinUse, Placement, Point,
    testing::{Sample, track, via},
};
use allsmith_session::{Actor, ChangeRequest, testing::samples::electronics};
use serde_json::{Value, json};

use crate::support::Bench;

const COMPONENTS: usize = 2_000;
/// What clients take in at once, with the fewest bytes that a token of such a reply has.
const MAX_BYTES: usize = 25_000 * 2;

fn grid(index: usize, step: i64) -> Point {
    Point::um((index as i64 % 50 + 1) * step, (index as i64 / 50 + 1) * step)
}

/// Resistors with one end on GND. The other ends are joined in pairs, by nets that all belong to one class.
fn large_circuit() -> Sample {
    let references: Vec<String> = (1..=COMPONENTS).map(|number| format!("R{number}")).collect();
    let mut sample = Sample::new().with("R", &references.iter().map(String::as_str).collect::<Vec<_>>());
    for (index, component) in sample.circuit.components.iter_mut().enumerate() {
        let component = Arc::make_mut(component);
        component.units[0].at = grid(index, 25_400);
        component.pins.insert("1".into(), PinUse::net("GND".into()));
        component.pins.insert("2".into(), PinUse::net(pair(index)));
    }
    sample
}

fn pair(index: usize) -> allsmith_electronics_model::NetName {
    format!("PAIR_{}", index / 2).as_str().into()
}

fn large_board(sample: &Sample) -> Board {
    let mut board = Board::new(BoardId::new(), "Large", Some(sample.circuit.id));
    let place = |index: usize| Placement {
        component: sample.circuit.components[index].id,
        at: grid(index, 4_000),
        angle: Default::default(),
        side: Default::default(),
        locked: false,
        reference_text: None,
        value_text: None,
    };
    board.placements = (0..COMPONENTS).map(|index| Arc::new(place(index))).collect();
    let line = |index: usize| {
        let from = grid(index, 4_000) + Point::um(0, 1_000);
        track("GND", CopperLayer::BACK, &[from, from + Point::um(1_000, 0)])
    };
    board.tracks = (0..COMPONENTS).flat_map(line).collect();
    board.vias = (0..COMPONENTS).map(|index| via("GND", grid(index, 4_000) + Point::um(0, 2_000))).collect();
    let nets = (0..COMPONENTS).step_by(2).map(pair).collect();
    board.rules.classes = vec![NamedClass { name: "Pairs".into(), class: NetClass::default(), nets }];
    board
}

#[test]
#[ignore = "slow"]
fn t_tools_10_long_lists_come_in_pages_that_say_where_the_next_one_starts() {
    let bench = Bench::new();
    let sample = large_circuit();
    let board = large_board(&sample);
    let (circuit_id, board_id) = (sample.circuit.id, board.id);
    let commands = electronics(&sample, board);
    bench.session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None }).unwrap();

    let read = |tool: &str, list: &str| -> usize {
        let (mut start, mut seen, mut pages) = (json!(0), 0, 0);
        loop {
            let mut arguments = json!({ "list": list, "start": start });
            match tool {
                "get_circuit" => arguments["circuit"] = json!(circuit_id),
                _ => arguments["board"] = json!(board_id),
            }
            let reply = bench.call(tool, arguments).unwrap();
            let size = reply.to_string().len();
            assert!(size < MAX_BYTES, "{tool} {list}: {size} bytes");
            let items = reply[list].as_array().unwrap();
            assert!(items.iter().all(|item| item.get("left_out").is_none()), "{tool} {list}");
            seen += items.len();
            pages += 1;
            match reply.get("next_start") {
                Some(next) => {
                    assert_eq!(next, seen, "{tool} {list}");
                    start = next.clone();
                }
                None => {
                    assert_eq!((&reply["total"], pages > 1), (&json!(seen), true), "{tool} {list}");
                    return seen;
                }
            }
        }
    };
    assert_eq!(["components", "pins", "nets"].map(|list| read("get_circuit", list)), [2_000, 4_000, 1_001]);
    let on_board = ["components", "pads", "nets", "tracks", "vias"].map(|list| read("get_board", list));
    assert_eq!(on_board, [2_000, 4_000, 1_001, 2_000, 2_000]);
    assert!(read("get_board", "open") > 1_000);

    let nets = json!({ "board": board_id, "list": "nets", "of": "PAIR_7" });
    let net: Value = bench.call("get_board", nets).unwrap()["nets"][0].clone();
    let pads = ["R15.2", "R16.2"];
    assert_eq!(net, json!({ "net": "PAIR_7", "pads": pads, "class": "Pairs", "length": 0.0, "vias": 0 }));
}
