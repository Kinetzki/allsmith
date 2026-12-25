//! Two resistors of the library on a board, made by an agent.

use serde_json::{Value, json};

use super::agent::Agent;

/// Gives the circuit and its board, on which both resistors stand and nothing is connected yet.
pub fn placed_divider(agent: &mut Agent) -> (Value, Value) {
    for (kind, text, name) in
        [("symbol", "resistor", "Device:R"), ("footprint", "resistor 0603", "Resistor_SMD:R_0603_1608Metric")]
    {
        let found = agent.read("search_library", json!({ "kind": kind, "text": text }));
        assert_eq!(found["entries"][0]["name"], name, "{found}");
    }

    let circuit = agent.change("add_circuit", json!({ "name": "Divider" }))["circuit"].clone();
    let resistor = json!({ "symbol": "Device:R", "value": "10k", "footprint": "Resistor_SMD:R_0603_1608Metric" });
    let edits = json!([
        { "type": "add_components", "components": [resistor, resistor] },
        { "type": "connect", "net": "IN", "pins": ["R1.1", "R2.1"] },
        { "type": "connect", "net": "OUT", "pins": ["R1.2", "R2.2"] },
    ]);
    agent.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));

    let outline = json!([{ "type": "rectangle", "from": [0, 0], "to": [50, 30] }]);
    let board = json!({ "name": "Divider", "circuit": circuit, "outline": outline });
    let board = agent.change("add_board", board)["board"].clone();
    let edits = json!([
        { "type": "place", "component": "R1", "at": [10, 15] },
        { "type": "place", "component": "R2", "at": [20, 15] },
    ]);
    let placed = agent.change("edit_board", json!({ "board": board, "edits": edits }));
    assert_eq!(placed["open_connections"], 2);
    (circuit, board)
}

/// The same with all its tracks.
pub fn routed_divider(agent: &mut Agent) -> (Value, Value) {
    let (circuit, board) = placed_divider(agent);
    let pads = agent.read("get_board", json!({ "board": board, "list": "pads" }))["pads"].clone();
    let at = |name: String| pads.as_array().unwrap().iter().find(|pad| pad["pad"] == name).unwrap()["at"].clone();
    // Straight from R1 to R2 they would cross the other pads.
    let track = |net: &str, number: u8, y: f64| {
        let (from, to) = (at(format!("R1.{number}")), at(format!("R2.{number}")));
        json!({ "type": "add_track", "net": net, "layer": "F.Cu", "points": [from, [from[0], y], [to[0], y], to] })
    };
    let edits = json!([track("IN", 1, 18.0), track("OUT", 2, 12.0)]);
    let laid = agent.change("edit_board", json!({ "board": board, "edits": edits }));
    assert_eq!(laid["open_connections"], 0);
    (circuit, board)
}
