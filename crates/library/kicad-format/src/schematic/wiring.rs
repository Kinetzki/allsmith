//! Puts wires, names of nets and supply symbols on the pages, so that our netlister finds KiCad's nets there.

mod bridges;
mod crossings;
mod draft;
mod ends;
mod pins;
mod spots;

use allsmith_electronics_model::PinUse;

use super::{
    components::Standing,
    losses::Losses,
    nets::{Effort, NetNames, Web, too_much},
    tree::Tree,
};
use crate::KicadError;
pub(super) use draft::Draft;
use pins::Pins;

/// What a pin of a component says about itself.
pub(super) struct Use {
    /// The index of the component.
    pub component: usize,
    pub number: String,
    pub usage: PinUse,
}

/// The drafts of the pages, sheet by sheet, and what the pins say. `order` is that of the pages, and `references` are
/// those of the components.
pub(super) fn draw<'a>(
    tree: &Tree<'a>,
    standing: &[Standing<'a>],
    order: &[usize],
    references: &[&str],
    (mut web, mut names): (Web<'_>, NetNames),
    losses: &mut Losses<'a>,
) -> Result<(Vec<Draft<'a>>, Vec<Use>), KicadError> {
    let mut effort = Effort::new();
    let mut drafts = Vec::with_capacity(tree.sheets.len());
    for (index, sheet) in tree.sheets.iter().enumerate() {
        let mut draft = Draft::new(sheet.file, &mut web, index, standing, &names, losses);
        crossings::settle(&mut draft, &mut effort, losses).ok_or_else(|| too_much(sheet.file))?;
        drafts.push(draft);
    }
    let nets = web.pins.iter().map(|pin| web.joined.first(pin.item)).collect();
    let pins = Pins { all: &web.pins, nets, standing, references };
    let error = || too_much(tree.sheets[0].file);
    bridges::name(&mut drafts, order, &pins, &mut names, &mut effort, losses).ok_or_else(error)?;
    let unused = pins::unused(&drafts, &pins, losses);
    ends::tie(&mut drafts, &pins, &unused, &mut names, &mut effort, losses).ok_or_else(error)?;
    let uses = pins::uses(&mut drafts, &pins, &unused, &mut effort).ok_or_else(error)?;
    Ok((drafts, uses))
}
