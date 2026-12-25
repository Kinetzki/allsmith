use std::collections::BTreeMap;

use allsmith_electronics_model::ComponentId;
use allsmith_electronics_state::{Net, NetPin, Netlist};

fn net(name: &str, pins: &[(ComponentId, &str)]) -> Net {
    let pins = pins.iter().map(|(component, number)| NetPin { component: *component, number: (*number).into() });
    Net { name: name.into(), is_named: true, pins: pins.collect(), wires: Vec::new() }
}

#[test]
fn nets_are_found_by_name_and_by_pin() {
    let (r1, r2) = (ComponentId::new(), ComponentId::new());
    let nets = vec![net("VCC", &[(r1, "1")]), net("GND", &[(r1, "2"), (r2, "2")])];
    let netlist = Netlist::new(nets, Vec::new(), BTreeMap::new());
    let names: Vec<_> = netlist.nets().iter().map(|net| net.name.as_str()).collect();
    assert_eq!(names, ["GND", "VCC"]);
    assert_eq!(netlist.net(&"GND".into()).unwrap().pins.len(), 2);
    assert_eq!(netlist.net(&"gnd".into()), None);
    assert_eq!(netlist.net_at(r1, "1").unwrap().name, "VCC".into());
    assert_eq!(netlist.net_at(r2, "1"), None);
    assert_eq!(netlist.net_at(ComponentId::new(), "1"), None);
}
