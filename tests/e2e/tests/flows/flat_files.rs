//! How an agent gets a part to a laser cutter and back, and a case to a 3D printer.

use std::{f64::consts::PI, fs::File, io::Read, path::Path};

use serde_json::{Value, json};

use crate::support::{agent::Agent, assert_near};

/// Makes a plate of this sketch and gives its volume.
fn plate(agent: &mut Agent, part: &Value, sketch: &Value, thickness: f64) -> f64 {
    let kind = json!({ "type": "extrude", "sketch": sketch, "distance": thickness });
    agent.change("add_feature", json!({ "part": part, "kind": kind }));
    let bodies = agent.read("get_topology", json!({ "part": part }))["bodies"].take();
    assert_eq!(bodies.as_array().unwrap().len(), 1, "{bodies}");
    bodies[0]["volume"].as_f64().unwrap()
}

#[test]
fn t_e2e_62_a_plate_comes_back_from_its_cutting_file() {
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    let xy = json!({ "type": "xy" });
    let part = agent.change("add_part", json!({ "name": "Plate" }))["part"].clone();
    let shapes = json!([
        { "type": "rectangle", "label": "plate", "min": [0, 0], "max": [60, 40] },
        { "type": "circle", "label": "left", "center": [10, 10], "radius": 2.5 },
        { "type": "circle", "label": "right", "center": [50, 10], "radius": 2.5 },
    ]);
    let drawn = agent.change("add_sketch", json!({ "part": part, "plane": xy, "shapes": shapes }));
    let slot = json!({ "type": "slot", "from": [20, 30], "to": [40, 30], "width": 6 });
    agent.change("use_sketch_tool", json!({ "part": part, "sketch": drawn["sketch"], "tool": slot }));
    let expected = (60.0 * 40.0 - 2.0 * PI * 2.5_f64.powi(2) - 20.0 * 6.0 - PI * 3.0_f64.powi(2)) * 5.0;
    assert_near(plate(&mut agent, &part, &drawn["sketch"], 5.0), expected);

    let upwards = json!({ "part": part, "surface": "plane", "direction": [0, 0, 1] });
    let top = agent.read("get_topology", upwards)["shapes"][0]["reference"].take();
    let item = json!({ "type": "part", "id": part });
    let cutting = json!({ "item": item, "format": "cutting", "face": top, "path": "laser/plate.dxf" });
    assert_eq!(agent.read("export_file", cutting)["size"], json!([60.0, 40.0]));

    let copy = agent.change("add_part", json!({ "name": "Copy" }))["part"].clone();
    let empty = agent.change("add_sketch", json!({ "part": copy, "plane": xy }))["sketch"].clone();
    let file = json!({ "type": "insert_dxf", "path": "laser/plate.dxf" });
    let inserted = agent.change("use_sketch_tool", json!({ "part": copy, "sketch": empty, "tool": file }));
    assert_eq!((&inserted["size"], &inserted["file_names_unit"]), (&json!([60.0, 40.0]), &json!(true)));
    assert_eq!((&inserted["left_out"], &inserted["closed_gaps"]), (&json!([]), &json!(0)));
    assert_near(plate(&mut agent, &copy, &empty, 5.0), expected);
    agent.client.finish();
}

/// What the parts are called in a file for a 3D printer.
fn names_in(file: &Path) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(File::open(file).unwrap()).unwrap();
    let mut model = String::new();
    archive.by_name("3D/3dmodel.model").unwrap().read_to_string(&mut model).unwrap();
    let objects = model.split("<object ").skip(1);
    objects.map(|object| object.split_once("name=\"").unwrap().1.split_once('"').unwrap().0.to_owned()).collect()
}

#[test]
#[ignore = "slow"]
fn t_e2e_63_a_board_gets_a_case_from_the_3d_printer() {
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    let circuit = agent.change("add_circuit", json!({ "name": "Sensor" }))["circuit"].clone();
    let plug = json!({
        "symbol": "Connector_Generic:Conn_01x04",
        "value": "Supply",
        "footprint": "Connector_PinHeader_2.54mm:PinHeader_1x04_P2.54mm_Horizontal",
    });
    let edits = json!([{ "type": "add_components", "components": [plug] }]);
    agent.change("edit_circuit", json!({ "circuit": circuit, "edits": edits }));

    let hole = |[x, y]: [i32; 2]| json!({ "type": "circle", "center": [x, y], "radius": 1.6 });
    let mut outline = vec![json!({ "type": "rectangle", "from": [0, 0], "to": [50, 30] })];
    outline.extend([[4, 4], [46, 4], [46, 26], [4, 26]].map(hole));
    let board = json!({ "name": "Sensor", "circuit": circuit, "outline": outline });
    let board = agent.change("add_board", board)["board"].clone();
    // Its pins stand out over the right edge.
    let edits = json!([{ "type": "place", "component": "J1", "at": [42, 19] }]);
    agent.change("edit_board", json!({ "board": board, "edits": edits }));

    let made = agent.change("make_part", json!({ "what": { "type": "case", "board": board } }));
    assert_eq!(made["plan"]["screws"], true, "{made}");
    assert_eq!(made["plan"]["openings"], json!([{ "component": "J1", "is_open": true }]));
    let found = agent.read("check_interference", json!({ "assembly": made["assembly"] }));
    assert_eq!((&found["overlaps"], &found["without_body"]), (&json!([]), &json!({})), "{found}");

    let item = json!({ "type": "parts", "id": [made["part"], made["lid"]] });
    let printing = json!({ "item": item, "format": "3mf", "path": "print/case.3mf" });
    let written = agent.read("export_file", printing);
    agent.client.finish();
    assert_eq!(names_in(&folder.path().join("print/case.3mf")), ["Sensor case", "Sensor lid"], "{written}");
}
