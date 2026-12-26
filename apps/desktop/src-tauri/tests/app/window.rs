//! What agents ask of the window, and what becomes of its answers.

use std::{
    path::Path,
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use allsmith_agent_tools::{Selected, ToolDispatcher, ToolError, ToolOutput, Window as _, WindowError, WindowState};
use allsmith_attach_channel::AttachClient;
use allsmith_desktop_lib::agent_access::AppWindow;
use serde_json::{Value, json};
use tauri::Manager;

use crate::support::{PATIENCE, PICTURE, Rig};

/// The app and everything that its window was asked.
struct Desk {
    rig: Rig,
    asked: Arc<Mutex<Vec<Value>>>,
}

impl Desk {
    fn new() -> Self {
        let rig = Rig::with_access(true);
        let asked = rig.window.heard("agent-asks");
        Self { rig, asked }
    }

    fn window(&self) -> Arc<AppWindow> {
        Arc::clone(&self.rig.window.app.state::<Arc<AppWindow>>())
    }

    /// The question with this place among all of them, once it was asked.
    fn question(&self, index: usize) -> Value {
        let begun = Instant::now();
        loop {
            if let Some(question) = self.asked.lock().unwrap().get(index) {
                return question.clone();
            }
            assert!(begun.elapsed() < Duration::from_secs(10), "the window was not asked");
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn answer(&self, question: &Value, answer: Value) {
        self.rig.window.call("agent_answer", json!({ "number": question["number"], "answer": answer }));
    }

    /// An agent on the pipe of the project asks to show its part.
    fn show_part(&self) -> JoinHandle<Result<ToolOutput, ToolError>> {
        let agent = AttachClient::connect(Path::new(&self.rig.folder)).unwrap();
        let document = json!({ "type": "part", "id": self.rig.sample.part });
        thread::spawn(move || agent.dispatch("show_in_app", json!({ "document": document })))
    }
}

fn state(settings_open: bool) -> WindowState {
    let selected = Selected { items: vec!["via:1".to_owned()], ..Selected::default() };
    WindowState { panes: Vec::new(), selected, busy_with: None, settings_open }
}

fn as_answer(state: &WindowState) -> Value {
    json!({ "type": "state", "state": state })
}

#[test]
fn t_shell_24_each_answer_reaches_the_question_it_belongs_to() {
    let desk = Desk::new();
    let window = desk.window();
    let seen = thread::spawn(move || window.state());
    let first = desk.question(0);
    let shown = desk.show_part();
    let second = desk.question(1);
    assert_eq!(first["question"], json!({ "type": "state" }));
    let wanted = &second["question"]["wanted"];
    assert_eq!(wanted["document"], json!({ "type": "part", "id": desk.rig.sample.part }));
    assert_eq!(wanted["revision"], desk.rig.snapshot()["revision"]);

    desk.answer(&second, json!({ "type": "shown" }));
    assert!(matches!(shown.join().unwrap(), Ok(ToolOutput::Json { value }) if value["shown"] == true));
    desk.answer(&first, as_answer(&state(false)));
    assert_eq!(seen.join().unwrap(), Ok(state(false)));
}

#[test]
fn t_shell_24_a_refusal_reaches_the_agent() {
    let desk = Desk::new();
    let shown = desk.show_part();
    desk.answer(&desk.question(0), json!({ "type": "busy", "with": "a sketch" }));
    let refused = shown.join().unwrap().unwrap_err();
    assert_eq!((refused.code.as_str(), &refused.details), ("USER_BUSY", &json!({ "busy_with": "a sketch" })));
}

#[test]
fn t_shell_24_a_silent_window_is_given_up_and_a_late_or_foreign_answer_changes_nothing() {
    let desk = Desk::new();
    let window = desk.window();
    let begun = Instant::now();
    assert_eq!(window.state(), Err(WindowError::Silent));
    assert!(begun.elapsed() >= PATIENCE);
    desk.answer(&desk.question(0), as_answer(&state(true)));
    desk.answer(&json!({ "number": 4_711 }), json!({ "type": "gone" }));

    let seen = thread::spawn(move || window.state());
    let question = desk.question(1);
    desk.answer(&question, as_answer(&state(false)));
    desk.answer(&question, as_answer(&state(true)));
    assert_eq!(seen.join().unwrap(), Ok(state(false)));
    let refusal = desk.rig.window.refusal("agent_answer", json!({ "number": 9, "answer": { "type": "anything" } }));
    assert!(refusal.as_str().is_some_and(|refusal| refusal.contains("anything")), "{refusal}");
}

#[test]
fn t_shell_24_a_project_can_be_closed_while_an_agent_waits_for_the_window() {
    let desk = Desk::new();
    let shown = desk.show_part();
    let question = desk.question(0);
    let desktop = desk.rig.window.desktop();
    let closed = thread::spawn(move || desktop.projects.close(false));
    desk.answer(&question, json!({ "type": "gone" }));
    closed.join().unwrap().unwrap();
    let refused = shown.join().unwrap().unwrap_err();
    assert!(["NOT_FOUND", "APP_DISCONNECTED"].contains(&refused.code.as_str()), "{refused:?}");
}

#[test]
fn t_shell_24_there_is_no_picture_with_the_settings_in_it() {
    let desk = Desk::new();
    let picture = |before: bool, after: Option<bool>| {
        let begun = desk.asked.lock().unwrap().len();
        let window = desk.window();
        let picture = thread::spawn(move || window.picture());
        for (index, is_open) in [Some(before), after].into_iter().flatten().enumerate() {
            desk.answer(&desk.question(begun + index), as_answer(&state(is_open)));
        }
        picture.join().unwrap()
    };
    assert_eq!(picture(false, Some(false)).as_deref(), Ok(PICTURE));
    assert_eq!(picture(true, None), Err(WindowError::SettingsOpen));
    assert_eq!(picture(false, Some(true)), Err(WindowError::SettingsOpen), "they were opened meanwhile");
}
