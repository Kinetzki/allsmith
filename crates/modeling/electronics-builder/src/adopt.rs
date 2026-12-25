use std::{collections::BTreeMap, sync::Arc};

use allsmith_board_sync::{follow, successor};
use allsmith_doc_model::{ComponentId, DocError, SymbolId};
use allsmith_electronics_model::{Board, Catalog, Circuit, NetName, Symbol, apply::edited_board};
use allsmith_electronics_state::{Net, NetPin, Netlist};

/// The net that another program has at each pad of a component, by the pad's number. `None` where it has none.
pub type PadNets = BTreeMap<ComponentId, BTreeMap<String, Option<NetName>>>;

/// A pad that the board of another program connects with something else than the circuit does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherNet {
    pub component: ComponentId,
    pub pad: String,
    pub circuit: Option<NetName>,
    pub board: Option<NetName>,
}

/// Gives a board that another program made for this circuit the circuit's names for its nets. Also tells which pads
/// the two connect differently; there the circuit counts (A155).
pub fn adopt(
    board: &Board,
    pads: &PadNets,
    circuit: &Circuit,
    symbols: &BTreeMap<SymbolId, Arc<Symbol>>,
) -> Result<(Board, Vec<OtherNet>), DocError> {
    let before = netlist(pads);
    let after = allsmith_netlister::nets(circuit, symbols);
    let nothing = Catalog { symbols: &[], footprints: &[] };
    let adopted = edited_board(board, Some(circuit), nothing, &follow(board, &before, &after))?;

    let successors = before.nets().iter().filter_map(|net| Some((&net.name, successor(net, &after)?)));
    let names: BTreeMap<&NetName, &NetName> = successors.collect();
    let mut others = Vec::new();
    for (component, pads) in pads {
        for (pad, net) in pads {
            let on_board = net.as_ref().map(|net| names.get(net).copied().unwrap_or(net));
            let in_circuit = after.net_at(*component, pad).map(|net| &net.name);
            if on_board != in_circuit {
                let (circuit, board) = (in_circuit.cloned(), on_board.cloned());
                others.push(OtherNet { component: *component, pad: pad.clone(), circuit, board });
            }
        }
    }
    Ok((adopted, others))
}

fn netlist(pads: &PadNets) -> Netlist {
    let mut nets: BTreeMap<&NetName, Vec<NetPin>> = BTreeMap::new();
    for (component, pads) in pads {
        for (number, net) in pads {
            if let Some(net) = net {
                nets.entry(net).or_default().push(NetPin { component: *component, number: number.clone() });
            }
        }
    }
    let nets = nets.into_iter().map(|(name, pins)| Net { name: name.clone(), is_named: true, pins, wires: Vec::new() });
    Netlist::new(nets.collect(), Vec::new(), BTreeMap::new())
}
