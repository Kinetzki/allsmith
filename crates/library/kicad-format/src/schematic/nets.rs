//! Finds out which pins KiCad connects with each other, and what it calls them.

mod everywhere;
mod joined;
mod members;
mod names;
mod naming;
mod web;
mod written;

pub(super) use crate::runs::{Effort, Runs, Touch};
pub(super) use joined::Joined;
pub(super) use naming::NetNames;
pub(super) use web::{PlacedPin, Web, too_much};

use super::{components::Standing, losses::Losses, tree::Tree};
use crate::KicadError;

/// Everything on all sheets, joined where KiCad connects it, and the names of the nets that have one.
pub(super) fn find<'a, 's>(
    tree: &Tree<'a>,
    standing: &'s [Standing<'a>],
    pages: &[String],
    order: &[usize],
    losses: &mut Losses<'a>,
) -> Result<(Web<'s>, NetNames), KicadError> {
    let mut web = Web::new(tree, standing)?;
    let written = names::join(&mut web, tree, standing, order, losses)?;
    let names = NetNames::new(&mut web.joined, &written, tree, pages, order);
    for name in written.iter().filter(|name| name.is_shown) {
        let chosen = names.get(web.joined.first(name.item));
        if chosen.is_some_and(|chosen| chosen.written != name.text) {
            losses.add(&tree.sheets[name.sheet].file.name, "second names of nets", name.origin);
        }
    }
    Ok((web, names))
}
