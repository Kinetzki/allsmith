//! T-TOOLS-122: two plugs are compared pin by pin.

use serde_json::{Value, json};

use crate::support::Bench;

/// A circuit whose plug `J1` has its pins on these nets. The first one feeds a controller.
fn with_plug(bench: &Bench, name: &str, nets: [&str; 2]) -> Value {
    let circuit = bench.change("add_circuit", json!({ "name": name }))["circuit"].clone();
    let parts = [json!({ "symbol": "Device:R", "reference": "J1" }), json!({ "symbol": "Device:MCU" })];
    let edits = json!([
        { "type": "add_components", "components": parts },
        { "type": "connect", "net": nets[0], "pins": ["J1.1", "U1.VDD"] },
        { "type": "connect", "net": nets[1], "pins": ["J1.2"] },
    ]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));
    circuit
}

fn plug(circuit: &Value, component: &str) -> Value {
    json!({ "circuit": circuit, "component": component })
}

#[test]
fn t_tools_122_two_plugs_are_compared() {
    let bench = Bench::new();
    let (power, brain) = (with_plug(&bench, "Power", ["+5V", "GND"]), with_plug(&bench, "Brain", ["VSYS", "GND"]));
    let (one, other) = (plug(&power, "J1"), plug(&brain, "J1"));
    let wire = |fit: &str, [one, other]: [(&str, &str); 2]| {
        let [one, other] = [one, other].map(|(number, net)| json!({ "number": number, "net": net }));
        json!({ "fit": fit, "one": one, "other": other })
    };
    let revision = bench.revision();
    let compared = bench.call("check_cable", json!({ "one": one, "other": other })).unwrap();
    let expected = [wire("different", [("1", "+5V"), ("1", "VSYS")]), wire("same", [("2", "GND"), ("2", "GND")])];
    assert_eq!(compared, json!({ "revision": revision, "no_plugs": [], "wires": expected }));

    let reversed = bench.call("check_cable", json!({ "one": one, "other": other, "reversed": true })).unwrap();
    let expected =
        [[("1", "+5V"), ("2", "GND")], [("2", "GND"), ("1", "VSYS")]].map(|ends| wire("supply_on_ground", ends));
    assert_eq!(reversed["wires"], json!(expected));
    assert_eq!(bench.revision(), revision, "nothing has changed");
}

#[test]
fn t_tools_122_any_two_components_can_be_compared() {
    let bench = Bench::new();
    let circuit = with_plug(&bench, "Power", ["+5V", "GND"]);
    let shown = bench.call("check_cable", json!({ "one": plug(&circuit, "j1"), "other": plug(&circuit, "U1") }));
    let shown = shown.unwrap();
    assert_eq!(shown["no_plugs"], json!(["U1"]), "but one that is no plug is named");
    let fits: Vec<_> = shown["wires"].as_array().unwrap().iter().map(|wire| wire["fit"].clone()).collect();
    assert_eq!(fits, ["one_side", "same", "open", "open", "open"]);
    assert_eq!(shown["wires"][4], json!({ "fit": "open", "one": null, "other": { "number": "5", "net": null } }));

    let unknown = [
        (plug(&circuit, "J9"), "J9"),
        (plug(&json!("8a0f3a3e-4c39-4a2b-9f0c-6f1f0c7f4d10"), "J1"), "8a0f3a3e-4c39-4a2b-9f0c-6f1f0c7f4d10"),
    ];
    for (other, id) in unknown {
        let error = bench.call("check_cable", json!({ "one": plug(&circuit, "J1"), "other": other })).unwrap_err();
        assert_eq!(error.code, "NOT_FOUND");
        assert!(error.message.contains(id), "{}", error.message);
    }
}
