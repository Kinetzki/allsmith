//! The nets that a board's copper belongs to.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_doc_checks::{Check, Identified, find_mut};

use super::items::none_left;
use crate::{AreaKind, Board, CopperIds, NetName, check};

type NewNames = BTreeMap<NetName, NetName>;

pub fn rename_nets(board: &mut Board, names: &NewNames) -> Check {
    names.values().try_for_each(|name| check::net("names", name))?;
    rename(&mut board.tracks, names, |track| track.net.as_mut());
    rename(&mut board.vias, names, |via| via.net.as_mut());
    rename(&mut board.drawings, names, |drawing| drawing.net.as_mut());
    rename(&mut board.areas, names, |area| match &mut area.kind {
        AreaKind::Copper { net, .. } => net.as_mut(),
        AreaKind::Keepout { .. } => None,
    });
    let replace = |net: &mut NetName| {
        if let Some(new) = names.get(net) {
            *net = new.clone();
        }
    };
    for loose in &mut board.loose {
        if loose.pads.values().any(|net| names.contains_key(net)) {
            Arc::make_mut(loose).pads.values_mut().for_each(replace);
        }
    }
    let mut claimed = BTreeSet::new();
    for class in &mut board.rules.classes {
        class.nets.iter_mut().for_each(replace);
        class.nets.retain(|net| claimed.insert(net.clone()));
    }
    Ok(())
}

/// Items without one of the old names stay shared with the board from before.
fn rename<T: Clone>(items: &mut [Arc<T>], names: &NewNames, net_of: fn(&mut T) -> Option<&mut NetName>) {
    for item in items {
        let mut renamed = T::clone(item);
        if let Some(net) = net_of(&mut renamed)
            && let Some(new) = names.get(net)
        {
            *net = new.clone();
            *item = Arc::new(renamed);
        }
    }
}

pub fn split_net(board: &mut Board, net: &NetName, into: &NetName, is_new: bool, copper: &CopperIds) -> Check {
    check::net("into", into)?;
    hand_over(&mut board.tracks, &copper.tracks, |track| track.net = Some(into.clone()))?;
    hand_over(&mut board.vias, &copper.vias, |via| via.net = Some(into.clone()))?;
    hand_over(&mut board.drawings, &copper.drawings, |drawing| drawing.net = Some(into.clone()))?;
    hand_over(&mut board.areas, &copper.areas, |area| {
        if let AreaKind::Copper { net, .. } = &mut area.kind {
            *net = Some(into.clone());
        }
    })?;
    for pad in &copper.pads {
        let loose = find_mut(&mut board.loose, pad.footprint)?;
        Arc::make_mut(loose).pads.insert(pad.number.clone(), into.clone());
    }
    let classes = &mut board.rules.classes;
    let has_class = classes.iter().any(|class| class.nets.contains(into));
    if is_new
        && !has_class
        && let Some(class) = classes.iter_mut().find(|class| class.nets.contains(net))
    {
        class.nets.push(into.clone());
    }
    Ok(())
}

fn hand_over<T: Identified + Clone>(items: &mut [Arc<T>], ids: &[T::Id], change: impl Fn(&mut T)) -> Check {
    let mut wanted: BTreeSet<T::Id> = ids.iter().copied().collect();
    for item in items.iter_mut().filter(|item| wanted.remove(&item.id())) {
        change(Arc::make_mut(item));
    }
    none_left::<T>(&wanted)
}
