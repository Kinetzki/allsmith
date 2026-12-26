//! Saving and restoring the open project, and the way to another one.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use allsmith_agent_tools::{
    KnownProject, KnownProjects, Opened, ProjectDesk, ProjectTools, ToolDispatcher, ToolError, ToolOutput,
};
use allsmith_session::{HostMode, Recovery};
use allsmith_simulator_client::testing::FakeSimulator;
use serde_json::{Value, json};

use crate::support::{Bench, no_router};

const PLACE: &str = r"D:\Agents";

/// Writes down what it is asked, unless it has something against it.
#[derive(Default)]
struct PlayedDesk {
    asked: Mutex<Vec<String>>,
    refusal: Mutex<Option<ToolError>>,
}

impl PlayedDesk {
    fn note(&self, asked: String) -> Result<(), ToolError> {
        self.asked.lock().unwrap().push(asked);
        self.refusal.lock().unwrap().clone().map_or(Ok(()), Err)
    }

    fn opened(&self, asked: String) -> Result<Opened, ToolError> {
        self.note(asked).map(|()| Opened {
            folder: PathBuf::from(PLACE).join("Lamp"),
            revision: 7,
            recovery: Recovery::Available,
            unsaved_changes: false,
            from_kicad: None,
        })
    }
}

impl ProjectDesk for PlayedDesk {
    fn known(&self) -> Result<KnownProjects, ToolError> {
        let lamp = KnownProject { name: "Lamp".to_owned(), folder: PathBuf::from(PLACE).join("Lamp"), is_open: true };
        self.note("known".to_owned())
            .map(|()| KnownProjects { projects: vec![lamp], new_projects_in: Some(PLACE.into()) })
    }

    fn create(&self, name: &str, kicad: Option<&str>) -> Result<Opened, ToolError> {
        self.opened(format!("create {name} {}", kicad.unwrap_or("empty")))
    }

    fn open(&self, project: &str) -> Result<Opened, ToolError> {
        self.opened(format!("open {project}"))
    }

    fn reload(&self) -> Result<Opened, ToolError> {
        self.opened("reload".to_owned())
    }

    fn close(&self) -> Result<(), ToolError> {
        self.note("close".to_owned())
    }
}

/// Every tool that leads to another project, what it is given, and what the app is asked then.
fn calls() -> [(&'static str, Value, &'static str); 6] {
    [
        ("list_projects", json!({}), "known"),
        ("create_project", json!({ "name": "Lamp" }), "create Lamp empty"),
        ("create_project", json!({ "name": "Lamp", "kicad": "old/l.kicad_pro" }), "create Lamp old/l.kicad_pro"),
        ("open_project", json!({ "project": "Lamp" }), "open Lamp"),
        ("reload_project", json!({}), "reload"),
        ("close_project", json!({}), "close"),
    ]
}

fn value(answer: Result<ToolOutput, ToolError>) -> Result<Value, ToolError> {
    answer.map(|output| match output {
        ToolOutput::Json { value } => value,
        ToolOutput::Image { .. } => panic!("it returned a picture"),
    })
}

fn after_a_crash(bench: &Bench) -> Bench {
    Bench::on(bench.repository.clone(), HostMode::App, no_router(), FakeSimulator::at_rest(&[]))
}

#[test]
fn t_tools_34_each_tool_asks_the_app_once_with_what_it_was_given() {
    let desk = Arc::new(PlayedDesk::default());
    let tools = ProjectTools::new(desk.clone());
    for (tool, arguments, asked) in calls() {
        assert!(tools.has(tool));
        let answer = value(tools.dispatch(tool, arguments)).unwrap();
        assert_eq!(std::mem::take(&mut *desk.asked.lock().unwrap()), [asked]);
        match tool {
            "list_projects" => {
                let lamp = json!({ "name": "Lamp", "folder": r"D:\Agents\Lamp", "is_open": true });
                assert_eq!(answer["projects"], json!({ "total": 1, "first": [lamp] }));
                assert_eq!(answer["new_projects_in"], PLACE);
            }
            "close_project" => assert_eq!(answer, json!({ "closed": true })),
            _ => assert_eq!((&answer["revision"], &answer["recovery"]), (&json!(7), &json!("available"))),
        }
    }
    assert!(!tools.has("get_model") && !tools.has("save_project"), "those need the project that is open");
    assert_eq!(value(tools.dispatch("get_model", json!({}))).unwrap_err().code, "UNKNOWN_TOOL");
}

#[test]
fn t_tools_34_a_refusal_of_the_app_reaches_the_agent_and_wrong_arguments_do_not_reach_the_app() {
    let desk = Arc::new(PlayedDesk::default());
    let tools = ProjectTools::new(desk.clone());
    let refusal =
        ToolError { code: "USER_BUSY".to_owned(), message: "Later.".to_owned(), details: json!({ "busy_with": "x" }) };
    *desk.refusal.lock().unwrap() = Some(refusal.clone());
    for (tool, arguments, _) in calls() {
        assert_eq!(value(tools.dispatch(tool, arguments)).unwrap_err(), refusal, "{tool}");
    }
    desk.asked.lock().unwrap().clear();
    let wrong = [
        ("create_project", json!({})),
        ("create_project", json!({ "name": 7 })),
        ("create_project", json!({ "name": "Lamp", "folder": "D:/" })),
        ("open_project", json!({ "project": "Lamp", "discard": true })),
        ("close_project", json!({ "discard": true })),
        ("reload_project", json!({ "discard": true })),
    ];
    for (tool, arguments) in wrong {
        assert_eq!(value(tools.dispatch(tool, arguments)).unwrap_err().code, "INVALID_ARGS", "{tool}");
    }
    assert!(desk.asked.lock().unwrap().is_empty());
}

#[test]
fn t_tools_34_other_projects_are_out_of_reach_of_a_connection_to_one_and_of_scripts() {
    for host in [HostMode::App, HostMode::Headless] {
        let bench = Bench::hosted_by(host);
        for (tool, arguments, _) in calls() {
            let refused = bench.call(tool, arguments).unwrap_err();
            assert_eq!(refused.code, "NOT_IN_APP", "{tool}");
            assert!(refused.message.contains("port"), "{refused}");
        }
    }
    let bench = Bench::new();
    for call in ["close_project({})", "save_project({ base_revision: 1 })", "restore_project({ base_revision: 1 })"] {
        let refused = bench.refused("run_script", json!({ "code": format!("design.{call};") }));
        assert_eq!((&*refused.code, &refused.details["cause"]), ("SCRIPT_ERROR", &json!("NOT_IN_SCRIPTS")), "{call}");
    }
}

#[test]
fn t_tools_34_saving_takes_the_revision_that_was_read() {
    let bench = Bench::new();
    let read = bench.revision();
    bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let stale = bench.call("save_project", json!({ "base_revision": read })).unwrap_err();
    assert_eq!((stale.code.as_str(), bench.repository.saves()), ("STALE_REVISION", 0));
    let saved = bench.change("save_project", json!({}));
    assert_eq!(saved, json!({ "saved": true, "revision": bench.revision() }));
    assert_eq!((bench.snapshot().dirty, bench.repository.saves()), (false, 1));
}

#[test]
fn t_tools_34_without_a_window_everything_is_saved_and_nothing_to_restore() {
    let bench = Bench::hosted_by(HostMode::Headless);
    bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let saves = bench.repository.saves();
    let saved = bench.change("save_project", json!({}));
    assert_eq!(saved["revision"], bench.revision());
    assert!(saved["remark"].as_str().unwrap().contains("at once"), "{saved}");
    assert_eq!(bench.repository.saves(), saves);
    assert_eq!(bench.refused("restore_project", json!({})).code, "NOT_IN_APP");
}

#[test]
fn t_tools_34_work_that_a_crash_has_left_comes_back_as_one_step() {
    let first = Bench::new();
    first.add_box("Plate", [40.0, 20.0, 10.0]);
    let bench = after_a_crash(&first);
    let pending = bench.refused("add_part", json!({ "name": "Too early" }));
    assert!(pending.code == "RECOVERY_PENDING" && pending.message.contains("restore_project"), "{pending}");
    let restored = bench.change("restore_project", json!({}));
    assert_eq!(restored["revision"], bench.revision());
    assert_eq!(bench.snapshot().project, first.snapshot().project);
    assert_eq!(bench.call("app_info", json!({})).unwrap()["recovery"], "none");

    first.repository.change_outside("project.json");
    let bench = after_a_crash(&first);
    let refused = bench.refused("restore_project", json!({}));
    assert_eq!(refused.code, "EXTERNAL_CHANGE_CONFLICT");
    assert!(refused.message.contains("Only the user") && !refused.message.contains("repeat"), "{refused}");
    assert_eq!(refused.details["files"], json!(["project.json"]));
}
