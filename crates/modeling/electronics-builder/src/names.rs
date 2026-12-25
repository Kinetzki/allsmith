//! A net has one name (A118).

use std::collections::BTreeSet;

use allsmith_doc_model::DocError;
use allsmith_electronics_model::NetName;
use allsmith_electronics_state::Netlist;

type Names = [NetName; 2];

/// Fails when two names now stand at one net that did not before. Some projects from KiCad bring nets with several
/// names along (A153). They stay as they are, and their names can still be changed.
pub fn stay_apart(before: &Netlist, after: &Netlist) -> Result<(), DocError> {
    let known = met(before);
    let is_renamed = |names: &Names| {
        let renamed = |stays: &NetName, new: &NetName| {
            let is_gone = |other: &NetName| !stands_somewhere(after, other);
            let mut others =
                known.iter().filter_map(|[a, b]| if a == stays { Some(b) } else { (b == stays).then_some(a) });
            !stands_somewhere(before, new) && others.any(is_gone)
        };
        renamed(&names[0], &names[1]) || renamed(&names[1], &names[0])
    };
    match met(after).into_iter().find(|names| !known.contains(names) && !is_renamed(names)) {
        Some(names) => Err(DocError::NetsWouldJoin { names: names.map(|name| name.to_string()) }),
        None => Ok(()),
    }
}

fn met(netlist: &Netlist) -> BTreeSet<Names> {
    let sorted = netlist.meetings.iter().map(|meeting| {
        let mut names = meeting.names.clone();
        names.sort();
        names
    });
    sorted.collect()
}

fn stands_somewhere(netlist: &Netlist, name: &NetName) -> bool {
    netlist.net(name).is_some() || netlist.meetings.iter().any(|meeting| meeting.names.contains(name))
}
