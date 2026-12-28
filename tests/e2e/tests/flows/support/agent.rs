//! An AI client that drives the built MCP server.

use std::path::Path;

use allsmith_mcp_test_client::Client;
use serde_json::{Value, json};

use super::built;

/// Whether the router has ended, whatever came of it.
pub fn is_over(report: &Value) -> bool {
    report["state"] != "running" && report["state"] != "applying"
}

/// Takes the revision from one reply to the next, as an agent does.
pub struct Agent {
    pub client: Client,
    pub revision: Value,
}

impl Agent {
    pub fn start(folder: &Path) -> Self {
        Self::at(Client::start(&built("cad-mcp"), folder))
    }

    pub fn at(mut client: Client) -> Self {
        let revision = client.call("project_info", json!({})).unwrap()["revision"].clone();
        Self { client, revision }
    }

    pub fn change(&mut self, tool: &str, mut arguments: Value) -> Value {
        arguments["base_revision"] = self.revision.clone();
        let reply = self.client.call(tool, arguments).unwrap_or_else(|error| panic!("{tool}: {error}"));
        self.revision = reply["revision"].clone();
        assert_eq!(reply["problems"], json!([]), "{tool}");
        reply
    }

    #[track_caller]
    pub fn read(&mut self, tool: &str, arguments: Value) -> Value {
        self.client.call(tool, arguments).unwrap_or_else(|error| panic!("{tool}: {error}"))
    }

    /// Lets the router work and goes on asking, as the description of the tool says.
    pub fn route(&mut self, board: &Value, is_enough: impl Fn(&Value) -> bool) -> Value {
        let start = json!({ "board": board, "base_revision": self.revision, "wait_seconds": 1 });
        let mut report = self.read("route_board", start);
        while !is_enough(&report) {
            assert!(!is_over(&report), "{report}");
            report = self.read("route_board", json!({ "job": report["job"], "wait_seconds": 1 }));
        }
        if report["state"] == "done" {
            self.revision = report["revision"].clone();
        }
        report
    }

    /// The example of the guide every agent gets, word for word.
    pub fn plate_with_a_hole(&mut self) -> Value {
        let part = self.change("add_part", json!({ "name": "Plate" }))["part"].clone();
        let base = json!([{ "type": "rectangle", "label": "base", "min": [0, 0], "max": [40, 20] }]);
        let sketch = self.change("add_sketch", json!({ "part": part, "plane": { "type": "xy" }, "shapes": base }));
        let extrude = json!({ "type": "extrude", "sketch": sketch["sketch"], "distance": 10 });
        self.change("add_feature", json!({ "part": part, "kind": extrude }));
        let spot = json!([{ "id": "spot", "geometry": { "type": "point", "at": [20, 10] } }]);
        let above = json!({ "type": "xy", "offset": 10 });
        let sketch = self.change("add_sketch", json!({ "part": part, "plane": above, "entities": spot }));
        let hole = json!({ "type": "hole", "sketch": sketch["sketch"], "diameter": 6, "depth": { "type": "through" } });
        self.change("add_feature", json!({ "part": part, "kind": hole }));
        part
    }

    pub fn picture(&mut self, part: &Value) -> String {
        self.view(json!({ "model": { "type": "part", "id": part } }))
    }

    /// What `render_view` shows.
    pub fn view(&mut self, arguments: Value) -> String {
        let answer = self.client.request("tools/call", json!({ "name": "render_view", "arguments": arguments }));
        let image = &answer["result"]["content"][0];
        assert_eq!((&image["type"], &image["mimeType"]), (&json!("image"), &json!("image/png")), "{answer}");
        image["data"].as_str().unwrap().to_owned()
    }
}
