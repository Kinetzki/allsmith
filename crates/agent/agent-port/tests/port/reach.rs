use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream, UdpSocket},
    time::Duration,
};

use serde_json::json;

use crate::{http::Request, server::Rig};

/// The address that other computers would use. Nothing is sent to find it out.
fn in_the_network() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    Some(socket.local_addr().unwrap().ip()).filter(|address| !address.is_loopback())
}

#[test]
fn t_port_04_only_this_computer_gets_an_answer() {
    let rig = Rig::new();
    let others = [Some(IpAddr::V6(Ipv6Addr::LOCALHOST)), in_the_network()];
    for address in others.into_iter().flatten() {
        let there = SocketAddr::new(address, rig.number);
        let answered = TcpStream::connect_timeout(&there, Duration::from_millis(500));
        assert!(answered.is_err(), "someone answers at {there}");
    }
    assert_eq!(Request::call(&rig, "echo", json!({})).send(&rig).status, 200);
}
