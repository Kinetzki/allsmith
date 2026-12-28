//! Where the parts of an assembly go when it is pulled apart.

use std::{
    collections::BTreeMap,
    iter,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use allsmith_assembly_exploder::{Item, Link, PlacedMesh, Ways, ways};
use allsmith_assembly_solver::axis;
use allsmith_board_solid::Body;
use allsmith_doc_model::{Assembly, AssemblyId, Instance, InstanceId, Joint, Member, Point3, Transform};
use allsmith_mesh_data::{SceneShape, ShapeKey};
use glam::{DQuat, DVec3};
use serde_json::json;

use crate::{
    ErrorCode, SessionError,
    assemblies::shape_of,
    bodies::within,
    model::{Model, Placed, Shown},
};

/// For each instance that can be seen, how far it goes until the assembly is fully apart, in millimetres.
pub type WaysApart = BTreeMap<InstanceId, Point3>;

/// How far an assembly can be pulled apart.
pub(crate) fn check_share(exploded: f64) -> Result<(), SessionError> {
    if (0.0..=1.0).contains(&exploded) {
        return Ok(());
    }
    let message = "exploded must be between 0 (put together) and 1 (fully apart)";
    Err(SessionError::new(ErrorCode::InvalidArgs, message).with_details(json!({ "field": "exploded" })))
}

impl Placed<'_> {
    /// Moved by this share of its way.
    pub fn on_its_way(mut self, ways: &WaysApart, exploded: f64) -> Self {
        if let Some(way) = ways.get(&self.instance.id) {
            let start = DVec3::from_array(self.transform.translation);
            self.transform.translation = (start + DVec3::from_array(*way) * exploded).to_array();
        }
        self
    }
}

/// The last ways of each assembly. Working them out can take a second, and most changes leave them as they are.
#[derive(Default)]
pub(crate) struct LastWays(Mutex<BTreeMap<AssemblyId, Arc<Mutex<Option<Known>>>>>);

struct Known {
    basis: Basis,
    ways: Arc<WaysApart>,
}

/// All that the ways of an assembly depend on.
#[derive(PartialEq)]
struct Basis {
    items: Vec<ItemBasis>,
    links: Vec<Link>,
}

#[derive(PartialEq)]
struct ItemBasis {
    instance: InstanceId,
    member: Member,
    is_grounded: bool,
    bodies: Vec<(ShapeKey, Transform)>,
}

impl LastWays {
    /// Whoever asks for the same assembly meanwhile waits for this answer.
    pub fn of(&self, model: &Model, assembly: AssemblyId) -> Result<Arc<WaysApart>, SessionError> {
        let assembly = model.assembly(assembly)?;
        let seen = model.seen(assembly);
        let basis = Basis { items: seen.iter().map(Seen::basis).collect(), links: model.links(assembly, &seen) };
        let known = Arc::clone(lock(&self.0).entry(assembly.id).or_default());
        let mut known = lock(&known);
        if let Some(known) = known.as_ref().filter(|known| known.basis == basis) {
            return Ok(Arc::clone(&known.ways));
        }
        let ways = Arc::new(work_out(&seen, &basis.links));
        *known = Some(Known { basis, ways: Arc::clone(&ways) });
        Ok(ways)
    }
}

/// What it holds is whole even after a panic, because it is only ever replaced.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An instance that can be seen: a part with all of its bodies, or a board with a box for each component (F83).
struct Seen<'a> {
    instance: &'a Instance,
    transform: Transform,
    bodies: Vec<(&'a SceneShape, Transform)>,
}

impl<'a> Seen<'a> {
    fn new(Placed { instance, shown, transform }: Placed<'a>) -> Self {
        let bodies = match shown {
            Shown::Part(built) => built.bodies.iter().map(|body| (&*body.shape, transform)).collect(),
            Shown::Board(board) => {
                let boxes = board.components.iter().flat_map(|component| component.boxes());
                let boxes =
                    boxes.map(|Body { solid, transform: on_board }| (&*solid.shape, within(&transform, on_board)));
                iter::once((&*board.plate.solid.shape, transform)).chain(boxes).collect()
            }
        };
        Self { instance, transform, bodies }
    }

    fn basis(&self) -> ItemBasis {
        let Instance { id: instance, member, grounded: is_grounded, .. } = *self.instance;
        let bodies = self.bodies.iter().map(|(shape, place)| (shape.key(), *place)).collect();
        ItemBasis { instance, member, is_grounded, bodies }
    }

    fn item(&self) -> Item<'a> {
        let bodies = self.bodies.iter().map(|(shape, place)| PlacedMesh { mesh: shape.mesh(), place: *place });
        Item { member: self.instance.member, bodies: bodies.collect(), is_grounded: self.instance.grounded }
    }
}

fn work_out(seen: &[Seen<'_>], links: &[Link]) -> WaysApart {
    let started = Instant::now();
    let items: Vec<Item<'_>> = seen.iter().map(Seen::item).collect();
    let Ways { of_items, turned } = ways(&items, links);
    let triangles: usize = items.iter().flat_map(|item| &item.bodies).map(|body| body.mesh.indices.len() / 3).sum();
    tracing::info!(parts = items.len(), triangles, turned, elapsed = ?started.elapsed(), "pulled an assembly apart");
    seen.iter().map(|seen| seen.instance.id).zip(of_items).collect()
}

impl Model {
    fn seen<'a>(&'a self, assembly: &'a Assembly) -> Vec<Seen<'a>> {
        self.placed(assembly).map(Seen::new).filter(|seen| !seen.bodies.is_empty()).collect()
    }

    /// Leaves out joints of which one side cannot be seen. A broken joint has no axis, because its parts do not lie as
    /// it says.
    fn links(&self, assembly: &Assembly, seen: &[Seen<'_>]) -> Vec<Link> {
        let state = self.built.assemblies.get(&assembly.id);
        let is_broken = |joint: &Joint| state.is_some_and(|state| state.broken_joints.contains_key(&joint.id));
        let position = |instance| seen.iter().position(|seen| seen.instance.id == instance);
        let link = |joint: &Joint| {
            let (parent, child) = (position(joint.parent.instance)?, position(joint.child.instance)?);
            let axis = if is_broken(joint) { None } else { self.axis_of(joint, &seen[parent]) };
            Some(Link { parent, child, axis })
        };
        assembly.joints.iter().filter_map(link).collect()
    }

    /// In the assembly, as the parent lies in it.
    fn axis_of(&self, joint: &Joint, parent: &Seen<'_>) -> Option<Point3> {
        let axis = axis(&joint.parent.at, || shape_of(&self.built, parent.instance.member))?;
        let rotation = DQuat::from_array(parent.transform.rotation).normalize();
        Some((rotation * DVec3::from_array(axis)).to_array())
    }
}
