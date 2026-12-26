//! What the edits of one call work with.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_doc_model::{DocError, Project};
use allsmith_electronics_model::{
    Board, BoardEdit, BoardOutline, Bounds, Footprint, LibraryRef, LooseFootprint, LooseId, NetName, Point, Shelf,
    apply::BoardEditor,
};
use allsmith_electronics_state::{BoardItem, BoardState, FootprintOwner, Outline};
use allsmith_part_library::PartSource;
use allsmith_session::SessionError;

use crate::{errors, tool::Outcome};

/// The board as the edits so far have left it, so that a track gets the width that one of them has set.
pub struct Desk<'a> {
    state: &'a BoardState,
    editor: BoardEditor<'a>,
    library: &'a dyn PartSource,
    shelf: Shelf,
    /// By reference in small letters. Footprints without a component can share one.
    owners: BTreeMap<String, Vec<FootprintOwner>>,
    nets: BTreeSet<NetName>,
}

impl<'a> Desk<'a> {
    pub fn new(project: &'a Project, state: &'a BoardState, library: &'a dyn PartSource) -> Self {
        let board = &*state.board;
        let circuit = project.circuits.iter().find(|circuit| board.circuit == Some(circuit.id));
        let pads = state.footprints.iter().flat_map(|footprint| footprint.nets.iter().flatten());
        let mut desk = Self {
            state,
            editor: BoardEditor::new(board.clone(), circuit.map(AsRef::as_ref)),
            library,
            shelf: Shelf::new(project.catalog()),
            owners: BTreeMap::new(),
            nets: pads.chain(board.nets()).cloned().collect(),
        };
        state.footprints.iter().for_each(|footprint| desk.know(&footprint.reference, footprint.owner));
        desk
    }

    pub fn board(&self) -> &Board {
        self.editor.board()
    }

    /// As it is before the edits.
    pub fn state(&self) -> &BoardState {
        self.state
    }

    pub fn carry_out(&mut self, edit: &BoardEdit) -> Result<(), DocError> {
        self.editor.carry_out(self.shelf.catalog(), edit)
    }

    /// From now on, the footprint can be called by its reference.
    pub fn know(&mut self, reference: &str, owner: FootprintOwner) {
        if !reference.is_empty() {
            self.owners.entry(reference.to_lowercase()).or_default().push(owner);
        }
    }

    /// Whose footprint is meant by a reference or by the name of an item.
    pub fn owner(&self, name: &str) -> Outcome<FootprintOwner> {
        if let Ok(BoardItem::Footprint(owner)) = name.parse() {
            return Ok(owner);
        }
        let owners = self.owners.get(&name.to_lowercase()).map_or(&[][..], Vec::as_slice);
        let component = owners.iter().find(|owner| matches!(owner, FootprintOwner::Component(_)));
        match (component, owners) {
            (Some(owner), _) | (None, [owner]) => Ok(*owner),
            (None, []) => {
                let message = format!(
                    "{name} is not on this board. A component gets there when it is in the board's circuit and has a \
                     footprint"
                );
                Err(errors::error("NOT_FOUND", message))
            }
            (None, _) => Err(errors::invalid(format!(
                "several footprints are called {name}. Name the `item` of one, such as loose:<uuid>, from get_board"
            ))),
        }
    }

    /// The project's copy of what this one stands on, as it is before the edits.
    pub fn footprint(&self, owner: FootprintOwner) -> Outcome<Arc<Footprint>> {
        if let FootprintOwner::Loose(id) = owner {
            let footprint = self.shelf.catalog().footprint(self.loose(id)?.footprint);
            return Ok(Arc::clone(footprint.map_err(SessionError::from)?));
        }
        let placed = self.state.footprints.iter().find(|placed| placed.owner == owner);
        let missing = || errors::error("NOT_FOUND", format!("{owner} is not on this board"));
        Ok(Arc::clone(&placed.ok_or_else(missing)?.footprint))
    }

    pub fn loose(&self, id: LooseId) -> Outcome<&LooseFootprint> {
        let found = self.board().loose.iter().find(|loose| loose.id == id);
        found.map(AsRef::as_ref).ok_or_else(|| errors::error("NOT_FOUND", format!("loose:{id} is not on this board")))
    }

    /// The project's own copy, which is made if there is none yet.
    pub fn copy_of(&mut self, footprint: &LibraryRef) -> Outcome<Arc<Footprint>> {
        let original = self.library.footprint(footprint).map_err(SessionError::from)?;
        Ok(self.shelf.take_footprint(original))
    }

    pub fn new_footprints(&self) -> &[Arc<Footprint>] {
        self.shelf.new_footprints()
    }

    /// A misspelt net would end up as copper that belongs to nothing.
    pub fn check_net(&self, net: &NetName) -> Outcome<()> {
        if self.nets.contains(net) {
            return Ok(());
        }
        let message = format!("nothing on this board belongs to a net `{net}`. get_board lists the nets");
        Err(errors::error("NOT_FOUND", message))
    }

    /// For the pad of a footprint without a component. A board without a circuit has no nets but those of such pads.
    pub fn check_or_add_net(&mut self, net: &NetName) -> Outcome<()> {
        if self.board().circuit.is_some() {
            return self.check_net(net);
        }
        self.nets.insert(net.clone());
        Ok(())
    }

    /// The corners of the rectangle around the board.
    pub fn around_board(&self) -> Outcome<Vec<Point>> {
        let bounds = match (&self.board().outline, &self.state.outline) {
            (BoardOutline::Own { shapes }, _) => Bounds::of(shapes.iter().flat_map(|shape| shape.path())),
            // What a sketch gives that was chosen in the same call is not known yet.
            (same, Outline::Closed { edge, .. }) if *same == self.state.board.outline => {
                Bounds::of(edge.iter().copied())
            }
            _ => None,
        };
        let missing = || errors::error("NO_OUTLINE", "the board has no outline yet, so give the area one of its own");
        let Bounds { min, max } = bounds.ok_or_else(missing)?;
        Ok(vec![min, Point::nm(max.x, min.y), max, Point::nm(min.x, max.y)])
    }
}
