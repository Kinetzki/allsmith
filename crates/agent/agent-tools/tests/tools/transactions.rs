use allsmith_doc_model::{Command, PartId};
use allsmith_session::{Actor, ChangeRequest};
use serde_json::json;

use crate::support::Bench;

#[test]
fn t_seam_15_a_stale_change_is_rejected_and_works_after_reading_again() {
    let bench = Bench::new();
    let read = bench.call("get_model", json!({})).unwrap()["revision"].clone();
    let by_user = vec![Command::AddPart { id: PartId::new(), name: "By the user".into() }];
    let request = ChangeRequest { actor: Actor::User, base_revision: None, commands: by_user, label: None };
    bench.session.apply(request).unwrap();

    let before = bench.state();
    let add = |revision| bench.call("add_part", json!({ "base_revision": revision, "name": "By the agent" }));
    let error = add(read).unwrap_err();
    assert_eq!(error.code, "STALE_REVISION");
    assert!(error.message.contains("get_model"), "{}", error.message);
    assert_eq!(bench.state(), before);

    let current = bench.call("get_model", json!({})).unwrap()["revision"].as_u64().unwrap();
    assert_eq!(add(json!(current)).unwrap()["revision"], current + 1);
    let names: Vec<_> = bench.snapshot().project.parts.iter().map(|part| part.name.clone()).collect();
    assert_eq!(names, ["By the user", "By the agent"]);
}

#[test]
fn t_seam_16_a_stale_script_never_starts() {
    let bench = Bench::new();
    bench.change("add_part", json!({ "name": "a" }));
    let before = bench.state();
    let code = "console.log('ran'); design.add_part({ name: 'b' })";
    let error = bench.call("run_script", json!({ "base_revision": 1, "code": code })).unwrap_err();
    assert_eq!(error.code, "STALE_REVISION");
    assert_eq!(bench.state(), before);
}
