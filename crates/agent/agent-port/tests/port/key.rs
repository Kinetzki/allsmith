use serde_json::json;

use crate::{
    http::{Connection, Request},
    server::Rig,
};

#[test]
fn t_port_02_without_the_key_nobody_gets_in() {
    let rig = Rig::new();
    let key = &rig.key;
    let other = "0".repeat(64);
    let wrong = [
        format!("Bearer {other}"),
        format!("Bearer {}", &key[..63]),
        format!("Bearer {key}0"),
        format!("Bearer {key} {key}"),
        format!("Bearer {}", key.to_uppercase()),
        format!("Bearer{key}"),
        format!("Basic {key}"),
        format!("Digest {key}"),
        key.clone(),
        "Bearer".to_owned(),
        "Bearer ".to_owned(),
        String::new(),
    ];
    let mut requests: Vec<Request> = wrong
        .iter()
        .map(|value| Request::call(&rig, "echo", json!({})).without("Authorization").with("Authorization", value))
        .collect();
    requests.push(Request::call(&rig, "echo", json!({})).without("Authorization"));
    let right = format!("Bearer {key}");
    requests.push(Request::call(&rig, "echo", json!({})).with("Authorization", &right));
    requests.push(Request::call(&rig, "echo", json!({})).with("Authorization", &format!("Bearer {other}")));
    for request in requests {
        let sent = request.head();
        let answer = request.send(&rig);
        assert_eq!((answer.status, answer.header("www-authenticate")), (401, Some("Bearer")), "{sent}");
        assert!(answer.body.contains("key") && !answer.body.contains(key), "{answer:?}");
    }
    assert_eq!(rig.calls(), 0);
}

#[test]
fn t_port_02_the_refusal_does_not_wait_for_the_body() {
    let rig = Rig::new();
    let request = Request::call(&rig, "echo", json!({})).without("Authorization").with("Content-Length", "30000000");
    let mut connection = Connection::to(&rig);
    connection.write(&request.head());
    assert_eq!(connection.answer().status, 401);
    assert!(connection.is_closed());
}

#[test]
fn t_port_02_the_server_behind_the_port_does_not_see_the_key() {
    let rig = Rig::new();
    let request = Request::call(&rig, "echo", json!({})).without("Authorization");
    let answer = request.with("Authorization", &format!("bearer  {}", rig.key)).with("X-Seen", "yes").send(&rig);
    let seen = answer.echo()["headers"].to_string();
    assert!(seen.contains("x-seen") && !seen.contains("authorization"), "{seen}");
}
