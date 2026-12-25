use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use allsmith_electronics_model::{BoardId, Length};
use allsmith_electronics_state::PlacedFootprint;
use allsmith_kernel_proto::{KernelError, StateId};
use allsmith_sketch_outline::Region;

use crate::{
    component::ComponentSolid,
    holes::holes,
    plate::{BoardSolidError, Drawing, Plate},
    shapes::Shapes,
    solid::{Body, Solid},
};

/// What the bodies of a board are made from.
#[derive(Debug, Clone, Copy)]
pub struct Source<'a> {
    pub board: BoardId,
    /// In millimetres. Its lines must not cross or touch.
    pub outline: &'a Region,
    pub thickness: Length,
    pub footprints: &'a [Arc<PlacedFootprint>],
}

/// A board as solid bodies, all in one space: x and y as on the board, z = 0 at the underside of the plate.
#[derive(Debug)]
pub struct BoardSolid {
    pub plate: Arc<Plate>,
    /// In the order of the footprints, without those that have no body.
    pub components: Vec<Arc<ComponentSolid>>,
}

impl BoardSolid {
    /// Works out what the board looks like now, with a box for every component whose 3D shapes are not loaded. What is
    /// the same as in `previous` is taken over from there. Nothing is built in the kernel yet.
    pub fn new(source: Source<'_>, shapes: &Shapes, previous: Option<&Self>) -> Result<Self, BoardSolidError> {
        let Source { board, outline, thickness, footprints } = source;
        let drawing = Drawing { board, outline: outline.clone(), thickness, holes: holes(footprints) };
        let plate = match previous.filter(|previous| previous.plate.is_made_from(&drawing)) {
            Some(previous) => previous.plate.clone(),
            None => Arc::new(Plate::new(drawing)?),
        };
        let known = previous.iter().flat_map(|previous| &previous.components);
        let known: HashMap<_, _> = known.map(|component| (component.owner, component)).collect();
        let component = |placed| ComponentSolid::new(placed, thickness, shapes, known.get(&placed.owner).copied());
        Ok(Self { plate, components: footprints.iter().filter_map(component).collect() })
    }

    /// Makes sure that the kernel holds those of the `needed` states that belong to this board, the boxes for sheets
    /// included. Requests can use up to 1,000 different states at once, because the kernel holds no more.
    pub fn restore(&self, needed: &[StateId], shapes: &Shapes) -> Result<(), KernelError> {
        let mut needed: HashSet<StateId> = needed.iter().copied().collect();
        self.solids().filter(|solid| needed.remove(&solid.state)).try_for_each(|solid| shapes.restore(solid))
    }

    fn solids(&self) -> impl Iterator<Item = &Solid> {
        let bodies = self.components.iter().flat_map(|component| component.bodies().iter().chain(component.boxes()));
        std::iter::once(&*self.plate.solid).chain(bodies.map(|Body { solid, .. }| &**solid))
    }
}
