//! Drawing a schematic in the window.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_doc_model::{Command, PageId};
use allsmith_electronics_model::{Circuit, CircuitId, Page};
use serde_json::{Value, json};

use crate::support::Rig;

struct Drawing {
    rig: Rig,
    circuit: CircuitId,
    page: PageId,
}

impl Drawing {
    fn new() -> Self {
        let (rig, circuit, page) = (Rig::new(), CircuitId::new(), PageId::new());
        let pages = vec![Arc::new(Page::new(page, "Page 1"))];
        let new = Circuit { id: circuit, name: "Main".into(), pages, components: Vec::new(), accepted: Vec::new() };
        let commands = [Command::AddCircuit { circuit: Arc::new(new) }];
        rig.window.call("change_apply", json!({ "commands": commands, "label": null }));
        Self { rig, circuit, page }
    }

    fn draft(&self, steps: Value, label: Value) -> Value {
        self.rig.window.call("change_draft", json!({ "circuit": self.circuit, "steps": steps, "label": label }))
    }

    fn place(&self) -> Value {
        json!({ "type": "page", "circuit": self.circuit, "page": self.page })
    }

    fn net(&self, item: &str) -> Value {
        self.rig.window.call("query_nets", json!({ "request": self.place(), "items": [item] }))[0].clone()
    }
}

#[test]
fn t_seam_47_what_is_drawn_changes_the_page() {
    let drawing = Drawing::new();
    let resistors = json!([{ "type": "add_components", "components": [
        { "symbol": "Device:R", "at": [50.8, 101.6] }, { "symbol": "Device:R", "at": [76.2, 101.6] },
    ] }]);
    let outcome = drawing.draft(resistors, json!("Place R"));
    assert_eq!(outcome["changed"][0], json!({ "type": "circuit", "id": drawing.circuit }));
    let shown = drawing.rig.snapshot();
    assert_eq!(shown["undo"], json!({ "label": "Place R", "actor": "user" }));
    let components = shown["project"]["circuits"][0]["components"].clone();
    let [first, second] = [0, 1].map(|index| components[index]["id"].as_str().unwrap().to_owned());

    let before = drawing.rig.flat_scene(&drawing.place(), &BTreeMap::new());
    let known: BTreeMap<_, _> = before.pieces.iter().map(|piece| (piece.name.clone(), piece.mark)).collect();
    let wire = json!([{ "type": "add_wires", "page": drawing.page, "wires": [[[50.8, 97.79], [76.2, 97.79]]] }]);
    drawing.draft(wire, Value::Null);
    assert!(!drawing.rig.flat_scene(&drawing.place(), &known).pieces.is_empty(), "the wire is on the page");
    let net = drawing.net(&format!("pin:{first}:2"));
    assert!(net.is_string());
    assert_eq!(drawing.net(&format!("pin:{second}:2")), net);
    assert_eq!(drawing.net(&format!("pin:{first}:1")), Value::Null);
}

#[test]
fn t_circuitui_02_names_that_would_join_are_told_to_the_window() {
    let drawing = Drawing::new();
    let steps = json!([
        { "type": "add_components", "components": [{ "symbol": "Device:R", "reference": "R1" }] },
        { "type": "connect", "net": "SDA", "pins": ["R1.1"] },
        { "type": "connect", "net": "SCL", "pins": ["R1.2"] },
    ]);
    drawing.draft(steps, Value::Null);
    let before = drawing.rig.snapshot();
    let joining = json!({ "circuit": drawing.circuit, "steps": [{ "type": "rename_net", "from": "SDA", "to": "SCL" }], "label": null });
    let refused = drawing.rig.window.refusal("change_draft", joining);
    assert_eq!(refused["code"], "NETS_WOULD_JOIN", "{refused}");
    let mut names: Vec<_> =
        refused["details"]["names"].as_array().unwrap().iter().map(|name| name.as_str().unwrap()).collect();
    names.sort_unstable();
    assert_eq!(names, ["SCL", "SDA"]);
    assert_eq!(drawing.rig.snapshot(), before);
}
