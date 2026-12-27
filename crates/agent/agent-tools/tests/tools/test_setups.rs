//! Test setups that are saved with a circuit, as an agent uses them.

use allsmith_ids::TestSetupId;
use allsmith_session::Actor;
use allsmith_simulation_jobs::{Setup, SimulationRequest};
use allsmith_simulator_client::testing::FakeSimulator;
use serde_json::{Value, json};

use crate::{
    electronics::{TwoResistors, two_resistors},
    support::Bench,
};

/// 5 V over both resistors, and what is there of them in the middle.
fn at_rest() -> Value {
    json!({
        "sources": [
            { "name": "supply", "plus": { "net": "VIN" }, "gives": { "voltage": { "type": "constant", "value": 5.0 } } },
        ],
        "calculation": { "type": "at_rest" },
        "measurements": [
            { "name": "middle", "of": { "voltage": { "plus": { "net": "MID" } } }, "value": { "type": "at_rest" } },
        ],
    })
}

struct Desk {
    bench: Bench,
    circuit: Value,
}

impl Desk {
    /// With 2.5 V at MID and 5 V at VIN.
    fn new() -> Self {
        let bench = Bench::simulated_by(FakeSimulator::at_rest(&[2.5, 5.0]));
        let TwoResistors { circuit, .. } = two_resistors(&bench);
        let ends = json!([
            { "type": "connect", "net": "VIN", "pins": ["R1.1"] },
            { "type": "connect", "net": "GND", "pins": ["R2.2"] },
        ]);
        let desk = Self { bench, circuit };
        desk.edit(ends);
        desk
    }

    fn edit(&self, edits: Value) -> Value {
        self.bench.change("edit_circuit", json!({ "circuit": self.circuit, "edits": edits }))
    }

    fn saved(&self) -> Value {
        self.bench.call("get_circuit", json!({ "circuit": self.circuit, "list": "test_setups" })).unwrap()
    }

    fn save(&self, name: &str) -> Value {
        let made = self.edit(json!([{ "type": "set_test_setup", "name": name, "setup": at_rest() }]));
        made["test_setups"][0]["id"].clone()
    }

    fn read(&self, saved: &Value) -> Result<Value, allsmith_agent_tools::ToolError> {
        self.bench.call("get_simulation", json!({ "circuit": self.circuit, "saved_setup": saved }))
    }
}

#[test]
fn t_tools_24_test_setups_are_added_changed_deleted_and_listed() {
    let desk = Desk::new();
    let made = desk.edit(json!([
        { "type": "set_test_setup", "name": "At rest", "setup": at_rest() },
        { "type": "set_test_setup", "name": "Twice", "setup": at_rest() },
    ]));
    let [first, second] = &made["test_setups"].as_array().unwrap()[..] else { panic!("{made}") };
    assert_eq!((&first["name"], &second["name"]), (&json!("At rest"), &json!("Twice")));
    let listed = desk.saved();
    assert_eq!((&listed["total"], &listed["revision"]), (&json!(2), &made["revision"]));
    let setup = |index: usize| &listed["test_setups"][index];
    assert_eq!((&setup(0)["id"], &setup(0)["name"]), (&first["id"], &json!("At rest")));
    assert_eq!(setup(0)["setup"]["sources"][0]["gives"], at_rest()["sources"][0]["gives"]);

    let mut warm = at_rest();
    warm["sources"][0]["gives"]["voltage"]["value"] = json!(12);
    let changed = desk.edit(json!([
        { "type": "set_test_setup", "id": first["id"], "name": "At 12 V", "setup": warm },
        { "type": "delete_test_setup", "id": second["id"] },
    ]));
    assert_eq!(changed.get("test_setups"), None, "nothing is new");
    let listed = desk.saved();
    assert_eq!((&listed["total"], &listed["test_setups"][0]["name"]), (&json!(1), &json!("At 12 V")));
    assert_eq!(listed["test_setups"][0]["setup"]["sources"][0]["gives"]["voltage"]["value"], 12.0);

    let mut wrong = at_rest();
    wrong["sources"][0]["name"] = json!("");
    let edits = json!([{ "type": "set_test_setup", "name": "Wrong", "setup": wrong }]);
    let refused = desk.bench.refused("edit_circuit", json!({ "circuit": desk.circuit, "edits": edits }));
    let field = json!({ "field": "edits[0].setup.sources[0].name" });
    assert_eq!((&*refused.code, &refused.details), ("SETUP_INVALID", &field));

    let edits = json!([{ "type": "delete_test_setup", "id": first["id"] }]);
    let stale = json!({ "base_revision": desk.bench.revision() - 1, "circuit": desk.circuit, "edits": edits });
    assert_eq!(desk.bench.call("edit_circuit", stale).unwrap_err().code, "STALE_REVISION");
}

#[test]
fn t_tools_24_a_saved_test_setup_is_simulated_and_read_whoever_started_it() {
    let desk = Desk::new();
    let saved = desk.save("At rest");
    let early = desk.read(&saved).unwrap_err();
    assert!(early.code == "NOT_FOUND" && early.message.contains("simulate_circuit"), "{early}");

    let done = desk.bench.call("simulate_circuit", json!({ "circuit": desk.circuit, "saved_setup": saved })).unwrap();
    assert_eq!((&done["state"], &done["test_setup"]), (&json!("done"), &saved));
    assert_eq!(done["measurements"][0]["value"], 2.5);
    let read = desk.read(&saved).unwrap();
    assert_eq!((&read["job"], &read["actor"], &read["outdated"]), (&done["job"], &json!("agent"), &json!(false)));
    assert_eq!(read["curves"][0], json!({ "net": "MID", "unit": "V", "value": 2.5 }));

    let (circuit, setup) = (&desk.circuit, &saved);
    let id: TestSetupId = serde_json::from_value(setup.clone()).unwrap();
    let circuit = serde_json::from_value(circuit.clone()).unwrap();
    let request = SimulationRequest { actor: Actor::User, circuit, setup: Setup::Saved(id) };
    let job = desk.bench.simulations.start(request).unwrap().job;
    desk.bench.call("simulate_circuit", json!({ "job": job })).unwrap();
    let read = desk.read(&saved).unwrap();
    assert_eq!((&read["job"], &read["actor"]), (&json!(job), &json!("user")));
    desk.edit(json!([{ "type": "change_component", "component": "R1", "value": "22k" }]));
    assert_eq!(desk.read(&saved).unwrap()["outdated"], true);

    let both = json!({ "circuit": desk.circuit, "saved_setup": saved, "job": job });
    assert_eq!(desk.bench.call("get_simulation", both).unwrap_err().code, "INVALID_ARGS");
    let both = json!({ "circuit": desk.circuit, "saved_setup": saved, "test_setup": at_rest() });
    assert_eq!(desk.bench.call("simulate_circuit", both).unwrap_err().code, "INVALID_ARGS");
    let gone = json!({ "circuit": desk.circuit, "saved_setup": TestSetupId::new() });
    assert_eq!(desk.bench.call("simulate_circuit", gone).unwrap_err().code, "NOT_FOUND");
}

/// The user may have saved more of them than an agent could send.
#[test]
fn many_measurements_are_cut_off_with_their_number() {
    let desk = Desk::new();
    let mut setup = at_rest();
    let one = setup["measurements"][0].clone();
    let named = |index: usize| {
        let mut measurement = one.clone();
        measurement["name"] = json!(format!("middle {index}"));
        measurement
    };
    setup["measurements"] = json!((0..130).map(named).collect::<Vec<_>>());
    let made = desk.edit(json!([{ "type": "set_test_setup", "name": "Many", "setup": setup }]));
    let saved = &made["test_setups"][0]["id"];
    let done = desk.bench.call("simulate_circuit", json!({ "circuit": desk.circuit, "saved_setup": saved })).unwrap();
    assert_eq!(done["measurements"].as_array().unwrap().len(), 100);
    assert_eq!(done["measurements_not_shown"], 30);
}
