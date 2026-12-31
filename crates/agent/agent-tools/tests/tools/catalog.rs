//! What agents see before they call anything.

use allsmith_agent_tools::{GUIDE, ToolDefinition, tool_definitions};
use serde_json::{Value, json};

/// Some clients cut texts off soon after this.
const READABLE_CHARS: usize = 2000;

fn definition(name: &str) -> ToolDefinition {
    tool_definitions().into_iter().find(|tool| tool.name == name).unwrap()
}

#[test]
fn the_catalog_is_complete() {
    let names: Vec<_> = tool_definitions().into_iter().map(|tool| (tool.name, tool.read_only)).collect();
    let expected = [
        ("project_info", true),
        ("app_info", true),
        ("get_log", true),
        ("show_in_app", false),
        ("render_app", true),
        ("list_projects", true),
        ("create_project", false),
        ("open_project", false),
        ("reload_project", false),
        ("close_project", false),
        ("save_project", false),
        ("restore_project", false),
        ("get_model", true),
        ("get_topology", true),
        ("measure", true),
        ("add_part", false),
        ("add_assembly", false),
        ("add_drawing", false),
        ("rename_item", false),
        ("delete_item", false),
        ("set_units", false),
        ("choose_for_export", false),
        ("edit_numbers", false),
        ("add_sketch", false),
        ("edit_sketch", false),
        ("use_sketch_tool", false),
        ("add_feature", false),
        ("edit_feature", false),
        ("delete_feature", false),
        ("make_part", false),
        ("set_look", false),
        ("edit_assembly", false),
        ("check_interference", true),
        ("get_bom", true),
        ("edit_drawing", false),
        ("get_drawing", true),
        ("search_library", true),
        ("get_library_item", true),
        ("add_to_library", false),
        ("define_electronic_part", false),
        ("edit_electronic_part", false),
        ("find_shapes", true),
        ("add_shape", false),
        ("turn_shape", false),
        ("add_circuit", false),
        ("edit_circuit", false),
        ("get_circuit", true),
        ("check_cable", true),
        ("add_board", false),
        ("edit_board", false),
        ("arrange_board", false),
        ("use_board_tool", false),
        ("get_board", true),
        ("get_problems", true),
        ("route_board", false),
        ("simulate_circuit", true),
        ("get_simulation", true),
        ("add_simulation_model", false),
        ("undo", false),
        ("redo", false),
        ("render_view", true),
        ("render_sheet", true),
        ("import_step", false),
        ("import_kicad", false),
        ("export_file", false),
        ("run_script", false),
    ];
    assert_eq!(names, expected.map(|(name, read_only)| (name.to_owned(), read_only)));
}

#[test]
fn texts_stay_short_enough_to_be_read_whole() {
    assert!(GUIDE.chars().count() <= READABLE_CHARS, "{}", GUIDE.chars().count());
    for tool in tool_definitions() {
        let length = tool.description.chars().count();
        assert!((40..=READABLE_CHARS).contains(&length), "{}: {length} characters", tool.name);
    }
}

#[test]
fn t_tools_02_schemas_are_strict_and_ask_for_the_revision() {
    for tool in tool_definitions() {
        let schema = &tool.input_schema;
        assert_eq!(
            (&schema["type"], &schema["additionalProperties"]),
            (&json!("object"), &json!(false)),
            "{}",
            tool.name
        );
        assert!(schema["properties"].is_object());
        let required = schema["required"].as_array().cloned().unwrap_or_default();
        // These change no document. A call that only waits for the router has nothing to be stale.
        let is_free = [
            "add_to_library",
            "close_project",
            "create_project",
            "export_file",
            "open_project",
            "reload_project",
            "route_board",
            "show_in_app",
        ];
        let is_asked = !tool.read_only && !is_free.contains(&tool.name.as_str());
        assert_eq!(required.contains(&json!("base_revision")), is_asked, "{}", tool.name);
    }
}

#[test]
fn properties_named_like_schema_keywords_survive() {
    let export = definition("export_file").input_schema;
    assert_eq!(export["required"], json!(["item", "format", "path"]));
    assert!(export["properties"]["format"].is_object());
    assert!(definition("edit_drawing").input_schema["$defs"]["TitleBlock"]["properties"]["title"].is_object());
}

#[test]
fn schemas_are_the_same_every_time() {
    assert_eq!(tool_definitions(), tool_definitions(), "ids generated as defaults must not show up");
}

#[test]
fn schemas_offer_only_what_the_tool_accepts() {
    let schema = definition("add_feature").input_schema;
    let kinds: Vec<_> = schema["$defs"]["FeatureKind"]["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|kind| kind["properties"]["type"]["const"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        [
            "extrude",
            "revolve",
            "sweep",
            "loft",
            "fillet",
            "chamfer",
            "shell",
            "hole",
            "text",
            "thread",
            "linear_pattern",
            "circular_pattern",
            "mirror",
            "move_bodies",
            "split_body",
            "boolean"
        ]
    );
    assert!(schema["$defs"].get("SketchEntity").is_none(), "definitions nobody uses are gone");
}

#[test]
fn schemas_say_where_labels_work() {
    let help = |tool: &str, path: &str| {
        let schema = definition(tool).input_schema;
        let property = schema.pointer(path).unwrap_or_else(|| panic!("{tool} has no {path}"));
        assert_eq!(property.get("format").is_none(), property.get("description").is_some(), "{property}");
        property.get("format").is_none()
    };
    assert!(help("add_sketch", "/$defs/SketchEntity/properties/id"));
    assert!(help("edit_assembly", "/$defs/JointFrame/properties/instance"));
    assert!(help("edit_drawing", "/$defs/Dimension/properties/view"));
    assert!(!help("add_sketch", "/properties/part"));
    assert!(!help("edit_drawing", "/$defs/ModelRef/oneOf/0/properties/id"));
    assert!(!help("add_feature", "/properties/part"));
}

#[test]
fn every_reference_in_a_schema_leads_somewhere() {
    fn check(value: &Value, root: &Value, tool: &str) {
        match value {
            Value::Object(fields) => {
                if let Some(path) = fields.get("$ref").and_then(Value::as_str) {
                    assert!(root.pointer(&path[1..]).is_some(), "{tool}: {path}");
                }
                fields.values().for_each(|value| check(value, root, tool));
            }
            Value::Array(items) => items.iter().for_each(|item| check(item, root, tool)),
            _ => {}
        }
    }
    for tool in tool_definitions() {
        check(&tool.input_schema, &tool.input_schema, &tool.name);
    }
}
