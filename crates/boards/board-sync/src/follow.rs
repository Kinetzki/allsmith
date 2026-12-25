use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_electronics_model::{Board, BoardEdit, CopperIds, NetName};
use allsmith_electronics_state::{BoardState, Net, Netlist};

use crate::{
    copper::LaidCopper,
    heirs::{heirs, pins_of, successor},
};

/// A net that the board mentions and whose pins are not the same any more.
struct Changed<'a> {
    old: &'a Net,
    /// The nets that its pins belong to now. Its successor comes first.
    heirs: Vec<&'a NetName>,
}

/// What has to change on the board so that its copper and its rules stay with the pins they were made for.
///
/// A net is recognized by its pins. Its name can change even when nobody renames it, because a nameless one is called
/// after its first pin (A119). All copper of a net that was split stays together, because nobody knows here where it
/// lies.
pub fn follow(board: &Board, before: &Netlist, after: &Netlist) -> Vec<BoardEdit> {
    renaming(&changed(board, before, after)).into_iter().collect()
}

/// Like `follow`, but when a net was split, each group of its copper goes to the net of the pads that it touches.
///
/// `earlier` gives the board before the change, and is asked only when a net was split. An area that is not filled there
/// stays with the net that keeps most of the pins. In `board`, other things may have changed already.
pub fn follow_with_copper(
    board: &Board,
    before: &Netlist,
    after: &Netlist,
    earlier: impl FnOnce() -> Arc<BoardState>,
) -> Vec<BoardEdit> {
    let changed = changed(board, before, after);
    let mut edits: Vec<_> = renaming(&changed).into_iter().collect();
    let split: Vec<_> = changed.iter().filter(|net| net.heirs.len() > 1).collect();
    if split.is_empty() {
        return edits;
    }
    let earlier = earlier();
    let laid = LaidCopper::new(board, &earlier);
    let successors: BTreeSet<&NetName> = before.nets().iter().filter_map(|net| successor(net, after)).collect();
    for Changed { old, heirs } in split {
        let [main, others @ ..] = heirs.as_slice() else { continue };
        let mut shares = laid.shares(&old.name, main, after);
        let has_class = board.rules.classes.iter().any(|class| class.nets.contains(&old.name));
        for into in others {
            let copper = shares.remove(into).unwrap_or_default();
            let is_new = !successors.contains(into);
            if copper != CopperIds::default() || (is_new && has_class) {
                edits.push(BoardEdit::SplitNet { net: (*main).clone(), into: (*into).clone(), is_new, copper });
            }
        }
    }
    edits
}

fn changed<'a>(board: &Board, before: &'a Netlist, after: &'a Netlist) -> Vec<Changed<'a>> {
    let is_changed = |net: &&Net| after.net(&net.name).is_none_or(|new| new.pins != net.pins);
    let nets: BTreeMap<_, _> = before.nets().iter().filter(is_changed).map(|net| (&net.name, net)).collect();
    let mentioned: BTreeSet<&NetName> = board.nets().filter(|name| nets.contains_key(name)).collect();
    let mentioned = nets.into_iter().filter(|(name, _)| mentioned.contains(name));
    mentioned.map(|(name, old)| Changed { old, heirs: heirs(pins_of(old), name, after) }).collect()
}

fn renaming(changed: &[Changed]) -> Option<BoardEdit> {
    let renamed = changed.iter().filter_map(|Changed { old, heirs }| {
        let new = *heirs.first()?;
        (*new != old.name).then(|| (old.name.clone(), new.clone()))
    });
    let names: BTreeMap<_, _> = renamed.collect();
    (!names.is_empty()).then_some(BoardEdit::RenameNets { names })
}
