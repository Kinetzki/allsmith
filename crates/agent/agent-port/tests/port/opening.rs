use allsmith_agent_port::{AgentPort, Key, Limits, PortError};
use rmcp::ServerHandler;
use serde_json::json;

use crate::{
    http::{Connection, Request},
    server::Rig,
};

#[derive(Clone)]
struct Nobody;

impl ServerHandler for Nobody {}

fn open(number: u16) -> Result<AgentPort, PortError> {
    AgentPort::open(number, Key::random().unwrap(), Limits::default(), Nobody)
}

#[test]
fn t_port_07_a_number_that_is_taken_is_named() {
    let mut rig = Rig::new();
    match open(rig.number) {
        Err(PortError::Taken(number)) => assert_eq!(number, rig.number),
        Err(error) => panic!("{error}"),
        Ok(_) => panic!("two listen on the same port"),
    }
    assert_eq!(Request::call(&rig, "echo", json!({})).send(&rig).status, 200, "the first one is not disturbed");
    rig.close();
    assert_eq!(open(rig.number).unwrap().number(), rig.number);
}

#[test]
fn t_port_07_a_port_with_clients_can_be_opened_again_at_once() {
    let mut rig = Rig::new();
    let mut clients: Vec<_> = (0..5).map(|_| Connection::to(&rig)).collect();
    for client in &mut clients {
        client.write(&Request::call(&rig, "echo", json!({})).text());
        assert_eq!(client.answer().status, 200);
    }
    rig.close();
    for _ in 0..5 {
        drop(open(rig.number).unwrap());
    }
}
