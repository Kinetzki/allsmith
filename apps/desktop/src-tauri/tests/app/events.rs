use std::sync::mpsc;

use allsmith_doc_model::Command;
use allsmith_session::{Actor, ChangeRequest, ErrorCode};
use serde_json::json;

use crate::support::Rig;

#[test]
fn t_shell_02_the_window_hears_who_changed_what_at_which_revision() {
    let rig = Rig::with_access(true);
    let session = rig.window.session();
    let base = session.snapshot().revision;
    let heard = rig.window.heard("session");
    let commands = vec![Command::RenamePart { part: rig.sample.part, name: "Lid".to_owned() }];
    let label = Some("Rename the box".to_owned());
    session.apply(ChangeRequest { actor: Actor::Agent, base_revision: Some(base), commands, label }).unwrap();
    rig.window.call("project_save", json!({}));
    let part = json!({ "type": "part", "id": rig.sample.part });
    let changed = json!({
        "type": "changed", "revision": base + 1, "actor": "agent", "label": "Rename the box", "changed": [part],
    });
    assert_eq!(*heard.lock().unwrap(), [changed, json!({ "type": "saved", "revision": base + 1 })]);
}

#[test]
fn t_shell_02_a_refused_change_is_not_announced() {
    let rig = Rig::with_access(true);
    let heard = rig.window.heard("session");
    let commands = vec![Command::RenamePart { part: rig.sample.part, name: "Lid".to_owned() }];
    let stale = ChangeRequest { actor: Actor::Agent, base_revision: Some(0), commands, label: None };
    assert_eq!(rig.window.session().apply(stale).unwrap_err().code, ErrorCode::StaleRevision);
    assert!(heard.lock().unwrap().is_empty());
}

#[test]
fn t_shell_02_the_user_can_stop_a_running_agent_script() {
    let rig = Rig::with_access(true);
    let session = rig.window.session();
    let before = rig.snapshot();
    let base = session.snapshot().revision;
    let heard = rig.window.heard("session");
    let (started, is_started) = mpsc::channel();
    let (stopped, is_stopped) = mpsc::channel();
    let part = rig.sample.part;
    let script = std::thread::spawn(move || {
        session.transaction(Actor::Agent, Some(base), "Drill holes", |transaction| {
            transaction.apply(vec![Command::RenamePart { part, name: "Half done".to_owned() }])?;
            started.send(()).unwrap();
            is_stopped.recv().unwrap();
            transaction.apply(vec![Command::RenamePart { part, name: "Done".to_owned() }])
        })
    });
    is_started.recv().unwrap();
    rig.window.call("change_cancel_transaction", json!({}));
    stopped.send(()).unwrap();
    assert!(script.join().unwrap().is_err());
    assert_eq!(rig.snapshot(), before);
    let kinds: Vec<_> = heard.lock().unwrap().iter().map(|event| event["type"].clone()).collect();
    assert_eq!(kinds, ["transaction_started", "transaction_ended"]);
}
