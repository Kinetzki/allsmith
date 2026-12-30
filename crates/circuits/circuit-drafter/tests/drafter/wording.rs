//! How the window and agents write the steps.

use std::collections::BTreeMap;

use allsmith_circuit_drafter::{
    CircuitStep, ComponentChange, ItemName, NewComponent, NewLabel, NewSupply, NewText, NumberOrder, WithoutModel,
};
use allsmith_electronics_model::*;

use crate::common::*;

#[test]
fn every_step_is_read_as_it_is_written() {
    let id = PageId::new();
    let page = format!(r#""page": "{id}""#);
    let at = Point::um(50_800, 101_600);
    let test_setup = TestSetupId::new();
    let at_rest = TestSetup {
        zero: None,
        sources: Vec::new(),
        loads: Vec::new(),
        calculation: Calculation::AtRest,
        currents: Vec::new(),
        measurements: Vec::new(),
        variation: None,
    };
    let cases = [
        (r#""add_components", "components": [{ "symbol": "Device:R" }]"#.into(), resistors(1)),
        (
            format!(
                r#""add_components", "components": [{{ "symbol": "Device:R", "reference": null, "value": "10k",
                "footprint": "Samples:R_0603", "unit": 2, {page}, "at": [50.8, 101.6], "turn": 90, "mirrored": true }}]"#
            ),
            add([NewComponent {
                value: Some("10k".into()),
                footprint: Some(LibraryRef::new("Samples", "R_0603")),
                unit: 2,
                page: Some(id),
                at: Some(at),
                turn: Turn::Quarter,
                mirrored: true,
                ..part("Device:R")
            }]),
        ),
        (
            r#""change_component", "component": "R1", "value": "10k", "in_bill": false, "fields": { "Maker": null }"#
                .into(),
            CircuitStep::ChangeComponent(ComponentChange {
                component: "R1".into(),
                value: Some("10k".into()),
                in_bill: Some(false),
                fields: BTreeMap::from([("Maker".into(), None)]),
                ..ComponentChange::default()
            }),
        ),
        (
            r#""delete_components", "components": ["R1"]"#.into(),
            CircuitStep::DeleteComponents { components: vec!["R1".into()] },
        ),
        (
            format!(
                r#""place", "component": "R1", "unit": 2, {page}, "at": [50.8, 101.6], "turn": 0, "mirrored": true"#
            ),
            CircuitStep::Place {
                component: "R1".into(),
                unit: 2,
                page: Some(id),
                at: Some(at),
                turn: Some(Turn::None),
                mirrored: Some(true),
            },
        ),
        (
            r#""place", "component": "R1""#.into(),
            CircuitStep::Place { component: "R1".into(), unit: 1, page: None, at: None, turn: None, mirrored: None },
        ),
        (
            r#""place_text", "component": "R1", "unit": 2, "which": "value", "at": [50.8, 101.6], "turn": 90, "hidden": false,
            "reset": true"#
                .into(),
            CircuitStep::PlaceText {
                component: "R1".into(),
                unit: 2,
                which: Caption::Value,
                at: Some(at),
                turn: Some(Turn::Quarter),
                hidden: Some(false),
                reset: true,
            },
        ),
        (r#""place_text", "component": "R1", "which": "reference""#.into(), place_text("R1", Caption::Reference)),
        (
            r#""move", "items": ["R1"], "by": [0, 1.27], "turn": 0, "mirrored": false, "around": null"#.into(),
            move_by(&["R1"], (0, 1_270)),
        ),
        (
            r#""move", "items": ["R1"], "turn": 270, "around": [50.8, 101.6]"#.into(),
            turn(&["R1"], Turn::ThreeQuarters, false, (50_800, 101_600)),
        ),
        (r#""duplicate", "items": ["R1"]"#.into(), duplicate(&["R1"])),
        (
            format!(
                r#""duplicate", "items": ["R1"], "by": [0, 1.27], "turn": 90, "mirrored": true, "around": [50.8, 101.6],
                {page}"#
            ),
            CircuitStep::Duplicate {
                items: vec![ItemName("R1".into())],
                by: Some(Point::um(0, 1_270)),
                turn: Turn::Quarter,
                mirrored: true,
                around: Some(at),
                page: Some(id),
            },
        ),
        (r#""renumber""#.into(), renumber(NumberOrder::Rows, None)),
        (
            r#""renumber", "order": "columns", "components": ["R1"]"#.into(),
            renumber(NumberOrder::Columns, Some(&["R1"])),
        ),
        (r#""connect", "net": "SDA", "pins": ["R1.1", "U1.SDA"]"#.into(), connect("SDA", &["R1.1", "U1.SDA"])),
        (r#""disconnect", "pins": ["R1.1"]"#.into(), disconnect(&["R1.1"])),
        (r#""leave_open", "pins": ["R1.1"]"#.into(), leave_open(&["R1.1"])),
        (
            r#""rename_net", "from": "SDA", "to": "SCL""#.into(),
            CircuitStep::RenameNet { from: "SDA".into(), to: "SCL".into(), joins: false },
        ),
        (r#""add_page""#.into(), CircuitStep::AddPage { name: None, size: None }),
        (
            format!(r#""change_page", {page}, "name": "Power", "size": [420, 297]"#),
            CircuitStep::ChangePage {
                page: id,
                name: Some("Power".into()),
                size: Some(Size::new(Length::from_um(420_000), Length::from_um(297_000))),
            },
        ),
        (format!(r#""delete_page", {page}"#), CircuitStep::DeletePage { page: id }),
        (
            format!(r#""add_wires", {page}, "wires": [[[0, 0], [50.8, 101.6]]]"#),
            CircuitStep::AddWires { page: id, wires: vec![vec![Point::ORIGIN, at]] },
        ),
        (
            format!(r#""add_labels", {page}, "labels": [{{ "net": "SDA", "at": [50.8, 101.6], "turn": 180 }}]"#),
            CircuitStep::AddLabels { page: id, labels: vec![NewLabel { net: "SDA".into(), at, turn: Turn::Half }] },
        ),
        (
            format!(
                r#""add_supplies", {page}, "supplies": [{{ "symbol": "power:GND", "net": null, "at": [50.8, 101.6],
                "turn": 0, "mirrored": false }}]"#
            ),
            CircuitStep::AddSupplies {
                page: id,
                supplies: vec![NewSupply {
                    symbol: LibraryRef::new("power", "GND"),
                    net: None,
                    at,
                    turn: Turn::None,
                    mirrored: false,
                }],
            },
        ),
        (
            format!(
                r#""add_texts", {page}, "texts": [{{ "text": "Power", "at": [50.8, 101.6], "turn": 0, "size": null }}]"#
            ),
            CircuitStep::AddTexts {
                page: id,
                texts: vec![NewText { text: "Power".into(), at, turn: Turn::None, size: None }],
            },
        ),
        (r#""delete", "items": ["R1"]"#.into(), delete(&["R1"])),
        (
            r#""set_test_setup", "name": "At rest", "setup": { "sources": [], "calculation": { "type": "at_rest" } }"#
                .into(),
            CircuitStep::SetTestSetup { id: None, name: "At rest".into(), setup: at_rest },
        ),
        (format!(r#""delete_test_setup", "id": "{test_setup}""#), CircuitStep::DeleteTestSetup { id: test_setup }),
        (
            r#""set_simulation", "components": ["U1"], "simulation": "left_out""#.into(),
            CircuitStep::SetSimulation { components: vec!["U1".into()], simulation: WithoutModel::LeftOut },
        ),
    ];
    for (words, expected) in cases {
        let json = format!(r#"{{ "type": {words} }}"#);
        let read: CircuitStep = serde_json::from_str(&json).unwrap_or_else(|error| panic!("{json}: {error}"));
        assert_eq!(read, expected, "{json}");
        let again: CircuitStep = serde_json::from_value(serde_json::to_value(&read).unwrap()).unwrap();
        assert_eq!(again, expected, "written and read again");
        let unknown = format!(r#"{{ "colour": 1, "type": {words} }}"#);
        assert!(serde_json::from_str::<CircuitStep>(&unknown).is_err(), "{unknown}");
    }
}

#[test]
fn agents_see_every_step_with_its_fields() {
    let schema = serde_json::to_value(schemars::schema_for!(CircuitStep)).unwrap();
    let steps = schema["oneOf"].as_array().expect("one schema for each step");
    let names: Vec<&str> = steps.iter().filter_map(|step| step["properties"]["type"]["const"].as_str()).collect();
    assert_eq!(names.len(), 23, "{names:?}");
    let change = steps.iter().find(|step| step["properties"]["type"]["const"] == "change_component").unwrap();
    assert!(change["properties"]["fields"].is_object(), "its fields stand beside its name: {change}");
}
