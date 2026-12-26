use serde_json::json;

use crate::{http::Request, server::Rig};

#[test]
fn t_port_03_a_page_is_not_let_in_even_with_the_key() {
    let rig = Rig::new();
    let own = format!("http://127.0.0.1:{}", rig.number);
    for origin in ["https://example.org", &own, "null", ""] {
        let answer = Request::call(&rig, "echo", json!({})).with("Origin", origin).send(&rig);
        assert_eq!(answer.status, 403, "{origin}");
        assert_eq!(answer.header("access-control-allow-origin"), None, "{origin}");
    }
    assert_eq!(rig.calls(), 0);
}

#[test]
fn t_port_03_another_host_name_is_refused() {
    let rig = Rig::new();
    let own = format!("127.0.0.1:{}", rig.number);
    let foreign = [
        format!("example.org:{}", rig.number),
        "127.0.0.1".to_owned(),
        "localhost".to_owned(),
        "127.0.0.1:1".to_owned(),
    ];
    for host in foreign {
        let answer = Request::call(&rig, "echo", json!({})).without("Host").with("Host", &host).send(&rig);
        assert_eq!(answer.status, 403, "{host}");
    }
    let doubled = Request::call(&rig, "echo", json!({})).with("Host", &own);
    assert_eq!(doubled.send(&rig).status, 403);
    let missing = Request::call(&rig, "echo", json!({})).without("Host");
    assert_eq!(missing.send(&rig).status, 403);
    assert_eq!(rig.calls(), 0);
}

#[test]
fn t_port_03_a_browser_that_asks_first_is_told_no() {
    let rig = Rig::new();
    let asks = Request::call(&rig, "echo", json!({})).line("OPTIONS /mcp HTTP/1.1").without("Authorization");
    let asks = asks
        .with("Origin", "https://example.org")
        .with("Access-Control-Request-Method", "POST")
        .with("Access-Control-Request-Headers", "authorization, content-type");
    let answer = asks.send(&rig);
    assert_eq!(answer.status, 403);
    let allowed = answer.headers.iter().any(|(name, _)| name.to_lowercase().starts_with("access-control-"));
    assert!(!allowed, "{answer:?}");
}
