//! What agents see of the app's window, and what they show there.

use allsmith_agent_tools::{BoardLook, ToShow, ToolDispatcher, ToolOutput, WindowError};
use allsmith_session::HostMode;
use serde_json::{Value, json};

use crate::{
    electronics::{TwoResistors, place, two_resistors},
    support::{Bench, PlayedWindow},
};

/// R1 and R2 at 10 and 20 mm on their board, and on the page.
struct Desk {
    bench: Bench,
    circuit: Value,
    board: Value,
}

impl Desk {
    fn new() -> Self {
        let bench = Bench::new();
        let TwoResistors { circuit, board } = two_resistors(&bench);
        let edits = json!([place("R1", [10.0, 15.0]), place("R2", [20.0, 15.0])]);
        bench.change("edit_board", json!({ "board": board, "edits": edits }));
        Self { bench, circuit, board }
    }

    fn see(&self, state: Value) -> Value {
        *self.bench.host.window.state.lock().unwrap() = serde_json::from_value(state).unwrap();
        self.bench.call("app_info", json!({})).unwrap()["window"].take()
    }

    fn show(&self, document: Value) -> ToShow {
        let shown = self.bench.call("show_in_app", json!({ "document": document }));
        assert_eq!(shown.unwrap_or_else(|error| panic!("{document}: {error}")), json!({ "shown": true }));
        self.bench.host.window.shown.lock().unwrap().pop().unwrap()
    }

    fn refused(&self, document: Value) -> (String, String) {
        let refused = self.bench.call("show_in_app", json!({ "document": document })).unwrap_err();
        assert!(self.bench.host.window.shown.lock().unwrap().is_empty());
        (refused.code, refused.message)
    }

    fn on_board(&self, items: Value) -> ToShow {
        self.show(json!({ "type": "board", "id": self.board, "items": items }))
    }

    /// The name of what is listed first.
    fn first(&self, list: &str) -> String {
        let shown = self.bench.call("get_board", json!({ "board": self.board, "list": list })).unwrap();
        shown[list][0]["item"].as_str().unwrap().to_owned()
    }

    fn edit_board(&self, edits: Value) {
        self.bench.change("edit_board", json!({ "board": self.board, "edits": edits }));
    }

    /// As the pictures call them.
    fn component(&self, kind: &str, reference: &str) -> String {
        let circuits = &self.bench.snapshot().project.circuits;
        format!("{kind}:{}", circuits[0].by_reference(reference).unwrap().id)
    }
}

fn assert_near(shown: &ToShow, [x, y]: [f64; 2]) {
    let place = shown.place.unwrap();
    let distance = (place.at[0] - x).hypot(place.at[1] - y);
    assert!(distance < 1.0 && place.is_close, "{place:?} is not at {x}, {y}");
}

fn state(document: Value, items: Value) -> Value {
    json!({
        "panes": [{ "document": document, "page": null }],
        "selected": { "items": items, "feature": null, "shapes": [], "component": null },
        "busy_with": null,
        "settings_open": false,
    })
}

#[test]
fn t_tools_33_what_is_selected_has_the_names_that_other_tools_use() {
    let desk = Desk::new();
    let (r1, title) = (desk.component("component", "R1"), format!("text:{}", uuid::Uuid::new_v4()));
    let board = json!({ "type": "board", "id": desk.board });
    let seen = desk.see(state(board.clone(), json!([format!("pad:{r1}:0"), title])));
    assert_eq!(seen["panes"], json!([{ "document": board, "page": null, "view": null }]));
    let items = json!([{ "item": format!("pad:{r1}:0"), "reference": "R1" }, { "item": title }]);
    assert_eq!(seen["selected"]["items"], json!({ "total": 2, "first": items }));

    let unit = format!("{}:1", desk.component("unit", "R2"));
    let seen = desk.see(state(json!({ "type": "circuit", "id": desk.circuit }), json!([unit])));
    assert_eq!(seen["selected"]["items"]["first"], json!([{ "item": unit, "reference": "R2" }]));
    assert_eq!((&seen["busy_with"], &seen["settings_open"]), (&Value::Null, &json!(false)));
}

#[test]
fn t_tools_33_faces_steps_and_components_in_an_assembly_are_named_too() {
    let desk = Desk::new();
    let plate = desk.bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let face = desk.bench.face(&plate.part, [0, 0, 1]);
    let mut part = state(json!({ "type": "part", "id": plate.part }), json!([]));
    part["selected"]["feature"] = plate.extrude.clone();
    part["selected"]["shapes"] = json!([{ "instance": null, "reference": face }]);
    let seen = desk.see(part)["selected"].take();
    assert_eq!((&seen["feature"], &seen["items"]), (&plate.extrude, &json!([])));
    assert_eq!(seen["shapes"]["first"], json!([{ "instance": null, "reference": face }]));

    let assembly = desk.bench.change("add_assembly", json!({ "name": "Case" }))["assembly"].clone();
    let inserted = json!([{ "type": "add_instance", "instance": { "board": desk.board, "grounded": true } }]);
    desk.bench.change("edit_assembly", json!({ "assembly": assembly, "edits": inserted }));
    let instance = desk.bench.snapshot().project.assemblies[0].instances[0].id;
    let mut whole = state(json!({ "type": "assembly", "id": assembly }), json!([]));
    let r2 = desk.component("component", "R2");
    whole["selected"]["component"] = json!({ "instance": instance, "item": r2 });
    let seen = desk.see(whole)["selected"].take();
    assert_eq!(seen["component"], json!({ "instance": instance, "item": r2, "reference": "R2" }));
}

#[test]
fn t_tools_33_things_on_a_board_are_shown_where_they_lie() {
    let desk = Desk::new();
    let shown = desk.on_board(json!(["r1"]));
    assert_eq!(
        (json!(shown.document), shown.revision),
        (json!({ "type": "board", "id": desk.board }), desk.bench.revision())
    );
    assert_eq!((&shown.items, json!(shown.layer)), (&vec![desk.component("component", "R1")], json!("F.Cu")));
    assert_near(&shown, [10.0, 15.0]);
    let both = desk.on_board(json!(["R1", "R2"]));
    assert_near(&both, [15.0, 15.0]);
    assert!(both.place.unwrap().radius > shown.place.unwrap().radius);

    let turned = json!({ "type": "place", "component": "R2", "at": [20, 15], "side": "back" });
    let track = json!({ "type": "add_track", "net": "MID", "layer": "In1.Cu", "points": [[12, 20], [18, 20]] });
    desk.edit_board(json!([turned, { "type": "set_layers", "copper_layers": 4 }, track]));
    let layer = |items: Value| json!(desk.on_board(items).layer);
    assert_eq!((layer(json!(["R2"])), layer(json!(["R1", "R2"]))), (json!("B.Cu"), Value::Null));
    let track = desk.first("tracks");
    let shown = desk.on_board(json!([track]));
    assert_eq!((&shown.items, json!(shown.layer)), (&vec![track], json!("In1.Cu")));
    assert_near(&shown, [15.0, 20.0]);

    let place = desk.show(json!({ "type": "board", "id": desk.board, "at": [3, 4] }));
    assert_eq!((place.items.len(), place.place.unwrap().at), (0, [3.0, 4.0]));
    assert_eq!(desk.show(json!({ "type": "board", "id": desk.board })).place, None);
}

#[test]
fn t_tools_59_a_board_is_shown_in_3d_with_components_selected() {
    let desk = Desk::new();
    let board = |more: Value| {
        let mut document = json!({ "type": "board", "id": desk.board });
        document.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        document
    };
    let [r1, r2] = ["R1", "R2"].map(|reference| desk.component("component", reference));
    let shown = desk.show(board(json!({ "view": "3d", "items": ["r1", r2] })));
    assert_eq!((json!(shown.document), shown.view), (board(json!({})), Some(BoardLook::InSpace)));
    assert_eq!((shown.items, shown.layer, shown.place), (vec![r1.clone(), r2], None, None));
    let shown = desk.show(board(json!({ "view": "3d" })));
    assert_eq!((shown.view, shown.items.len()), (Some(BoardLook::InSpace), 0));
    for flat in [json!({ "items": ["R1"] }), json!({ "view": "2d", "items": ["R1"] })] {
        let shown = desk.show(board(flat));
        assert_eq!((shown.view, &shown.items), (Some(BoardLook::Flat), &vec![r1.clone()]));
        assert_near(&shown, [10.0, 15.0]);
    }
    assert_eq!(desk.show(json!({ "type": "circuit", "id": desk.circuit })).view, None);

    desk.edit_board(json!([{ "type": "add_track", "net": "MID", "layer": "F.Cu", "points": [[12, 20], [18, 20]] }]));
    let plate = desk.bench.add_box("Plate", [40.0, 20.0, 10.0]);
    for (refused, code, reason) in [
        (board(json!({ "view": "4d" })), "INVALID_ARGS", "expected `2d` or `3d`"),
        (board(json!({ "view": "3d", "at": [3, 4] })), "INVALID_ARGS", "at: "),
        (board(json!({ "view": "3d", "items": ["R1", desk.first("tracks")] })), "INVALID_ARGS", "only components"),
        (board(json!({ "view": "3d", "items": [format!("pad:{r1}:0")] })), "INVALID_ARGS", "only components"),
        (board(json!({ "view": "3d", "items": ["R9"] })), "NOT_FOUND", "R9"),
        (json!({ "type": "part", "id": plate.part, "view": "3d" }), "INVALID_ARGS", "unknown field `view`"),
    ] {
        let (found, message) = desk.refused(refused.clone());
        assert!(found == code && message.contains(reason), "{refused}: {found} {message}");
    }
    desk.edit_board(json!([{ "type": "take_off", "components": ["R2"] }]));
    assert_eq!(desk.refused(board(json!({ "view": "3d", "items": ["R2"] }))).0, "NOT_FOUND", "it has no place");
}

#[test]
fn t_tools_60_every_board_says_in_which_view_it_is_shown() {
    let desk = Desk::new();
    let (board, circuit) =
        (json!({ "type": "board", "id": desk.board }), json!({ "type": "circuit", "id": desk.circuit }));
    let mut several = state(board.clone(), json!([desk.component("component", "R1")]));
    let panes = json!([
        { "document": board, "page": null, "view": "3d" },
        { "document": board, "page": null, "view": "2d" },
        { "document": circuit, "page": null, "view": null },
        { "document": null, "page": null, "view": null },
    ]);
    several["panes"] = panes.clone();
    let seen = desk.see(several);
    assert_eq!(seen["panes"], panes);
    assert_eq!(seen["selected"]["items"]["first"][0]["reference"], "R1");
}

#[test]
fn t_tools_33_a_circuit_is_turned_to_the_page_with_the_items() {
    let desk = Desk::new();
    let edit = |edits: Value| desk.bench.change("edit_circuit", json!({ "circuit": desk.circuit, "edits": edits }));
    edit(json!([{ "type": "add_page", "name": "Power" }]));
    let page = |index: usize| desk.bench.snapshot().project.circuits[0].pages[index].id;
    let third = json!({ "symbol": "Device:R", "reference": "R3", "page": page(1), "at": [50, 60] });
    edit(json!([{ "type": "add_components", "components": [third] }]));

    let circuit = |items: Value| json!({ "type": "circuit", "id": desk.circuit, "items": items });
    let shown = desk.show(circuit(json!(["R3"])));
    assert_eq!((shown.page, shown.layer), (Some(page(1)), None));
    assert_eq!(shown.items, [format!("{}:1", desk.component("unit", "R3"))]);
    assert_near(&shown, [50.0, 60.0]);
    assert_eq!(desk.show(circuit(json!(["R1", "R2"]))).page, Some(page(0)));
    assert_eq!(desk.show(circuit(json!([]))).page, None);

    let (code, message) = desk.refused(circuit(json!(["R1", "R3"])));
    assert_eq!(code, "INVALID_ARGS");
    assert!(message.contains("different pages"), "{message}");
    let (code, message) = desk.refused(circuit(json!(["R1", "R9"])));
    assert!(code == "NOT_FOUND" && message.contains("R9"), "{code} {message}");
    let mut on_first = circuit(json!(["R3"]));
    on_first["page"] = json!(page(0));
    assert_eq!(desk.refused(on_first).0, "NOT_FOUND");
    let mut somewhere = json!({ "type": "circuit", "id": desk.circuit, "at": [10, 10] });
    assert_eq!(desk.refused(somewhere.clone()).0, "INVALID_ARGS");
    somewhere["page"] = json!(page(1));
    assert_eq!(desk.show(somewhere).page, Some(page(1)));
}

#[test]
fn t_tools_33_every_kind_of_document_is_opened_if_it_is_there() {
    let desk = Desk::new();
    let plate = desk.bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let assembly = desk.bench.change("add_assembly", json!({ "name": "Case" }))["assembly"].clone();
    let drawing = desk.bench.change("add_drawing", json!({ "name": "Sheet" }))["drawing"].clone();
    let step = desk.show(json!({ "type": "part", "id": plate.part, "feature": plate.sketch }));
    assert_eq!(json!([step.document, step.feature]), json!([{ "type": "part", "id": plate.part }, plate.sketch]));
    for document in [json!({ "type": "assembly", "id": assembly }), json!({ "type": "drawing", "id": drawing })] {
        assert_eq!(json!(desk.show(document.clone()).document), document);
    }
    let project = &desk.bench.snapshot().project;
    let symbol = json!(desk.show(json!({ "type": "symbol", "name": "Device:R" })).document);
    assert_eq!(symbol, json!({ "type": "symbol", "id": project.symbols[0].id }));
    let name = "Resistor_SMD:R_0603_1608Metric";
    let footprint = json!(desk.show(json!({ "type": "footprint", "name": name })).document);
    assert_eq!(footprint, json!({ "type": "footprint", "id": project.footprints[0].id }));

    for missing in [
        json!({ "type": "part", "id": plate.sketch }),
        json!({ "type": "part", "id": plate.part, "feature": plate.part }),
        json!({ "type": "assembly", "id": drawing }),
        json!({ "type": "drawing", "id": assembly }),
        json!({ "type": "circuit", "id": desk.board }),
        json!({ "type": "board", "id": desk.circuit }),
        json!({ "type": "board", "id": desk.board, "items": ["R9"] }),
        json!({ "type": "board", "id": desk.board, "items": [format!("via:{}", uuid::Uuid::new_v4())] }),
        json!({ "type": "symbol", "name": "Device:MCU" }),
    ] {
        assert_eq!(desk.refused(missing.clone()).0, "NOT_FOUND", "{missing}");
    }
}

#[test]
fn t_tools_33_a_refusal_of_the_window_tells_the_agent_what_to_do() {
    let desk = Desk::new();
    let picture = || match desk.bench.tools.dispatch("render_app", json!({})) {
        Ok(ToolOutput::Image { png_base64 }) => Ok(png_base64),
        Ok(ToolOutput::Json { value }) => panic!("no picture: {value}"),
        Err(refused) => Err(refused),
    };
    assert_eq!(picture().unwrap(), PlayedWindow::PICTURE);
    let board = json!({ "document": { "type": "board", "id": desk.board } });
    let secret = r"C:\Users\Jo Doe".to_owned();
    for (refusal, code, words) in [
        (WindowError::Busy("a sketch".into()), "USER_BUSY", "a sketch"),
        (WindowError::Silent, "WINDOW_SILENT", "in time"),
        (WindowError::Gone, "NOT_FOUND", "no longer"),
        (WindowError::SettingsOpen, "NOT_ALLOWED", "settings"),
        (WindowError::Minimized, "RENDER_UNAVAILABLE", "minimized"),
        (WindowError::NoPicture(secret), "RENDER_UNAVAILABLE", "no picture"),
    ] {
        *desk.bench.host.window.refusal.lock().unwrap() = Some(refusal);
        let shown = desk.bench.call("show_in_app", board.clone()).unwrap_err();
        for refused in [shown, picture().unwrap_err()] {
            assert_eq!(refused.code, code);
            assert!(refused.message.contains(words) && !refused.message.contains("Jo Doe"), "{}", refused.message);
        }
        let info = desk.bench.call("app_info", json!({})).unwrap();
        assert_eq!((&info["window"], &info["runs_in"]), (&json!({ "error": code }), &json!("app")));
    }
}

#[test]
fn t_tools_33_a_server_has_no_window() {
    let bench = Bench::hosted_by(HostMode::Headless);
    let part = bench.change("add_part", json!({ "name": "Plate" }))["part"].clone();
    for (tool, arguments) in
        [("show_in_app", json!({ "document": { "type": "part", "id": part } })), ("render_app", json!({}))]
    {
        assert_eq!(bench.call(tool, arguments).unwrap_err().code, "NOT_IN_APP", "{tool}");
    }
    assert_eq!(bench.call("app_info", json!({})).unwrap()["window"], Value::Null);
}
