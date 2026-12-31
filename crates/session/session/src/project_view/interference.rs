//! What collides in an assembly, and what comes too close.

use std::{
    collections::{HashMap, HashSet},
    iter,
};

use allsmith_doc_model::{AssemblyId, DocError};
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse, Near, Overlap, PlacedState};

use super::ProjectView;
use crate::{
    Interference, InterferenceReport, SessionError, TooClose,
    bodies::{AssemblyBodies, AssemblyBody},
    model::Model,
};

/// What is further apart, in millimetres, cannot be called close. The search takes much longer the further it looks:
/// 4 s without a gap, 7 s up to 2 mm and 53 s up to this one in an assembly of 130 parts and boards.
pub const LARGEST_GAP: f64 = 10.0;

/// What a comparison of items has found.
#[derive(Debug, Default, PartialEq)]
struct Found {
    overlaps: Vec<Overlap>,
    near: Vec<Near>,
}

impl ProjectView<'_> {
    /// Also lists what comes closer to each other than `gap` millimetres without touching, unless that is 0. Waits
    /// for 3D shapes that are still loading, but for 45 seconds at most (A180).
    pub fn interference(&self, assembly: AssemblyId, gap: f64) -> Result<InterferenceReport, SessionError> {
        if !(0.0..=LARGEST_GAP).contains(&gap) {
            let reason = format!("it has to be between 0 and {LARGEST_GAP} mm");
            return Err(DocError::InvalidArgs { field: "gap".to_owned(), reason }.into());
        }
        self.with_shapes(&[assembly], |model| self.compared(model, assembly, gap))
    }

    /// Compares everything in an assembly, but not what lies on a board with the rest of that board (A139).
    fn compared(&self, model: &Model, assembly: AssemblyId, gap: f64) -> Result<InterferenceReport, SessionError> {
        let AssemblyBodies { bodies, unknown_heights, uncertain_heights, boxes } = model.assembly_bodies(assembly)?;
        let state = model.built.assemblies.get(&assembly);
        let without_body = state.map(|state| state.without_body.clone()).unwrap_or_default();
        let mut report =
            InterferenceReport { unknown_heights, uncertain_heights, boxes, without_body, ..Default::default() };
        let instances = (0..).zip(bodies.chunk_by(|a, b| a.instance == b.instance));
        let groups: Vec<u32> = instances.flat_map(|(group, bodies)| iter::repeat_n(group, bodies.len())).collect();
        if groups.last().is_none_or(|last| *last == 0) {
            return Ok(report);
        }
        let items: Vec<PlacedState> = bodies.iter().map(|body| body.placed.clone()).collect();
        let before_each = || self.session.workshop.loader.let_changes_go_first();
        let Found { overlaps, near } = compare(&self.kernel(model), &items, &groups, gap, &before_each)?;
        report.overlaps = by_component(&bodies, &overlaps)?;
        report.too_close = closest_first(&bodies, near, &report.overlaps)?;
        Ok(report)
    }
}

/// The two things that a pair of bodies belongs to.
fn things(bodies: &[AssemblyBody], a: u32, b: u32) -> Result<[&AssemblyBody; 2], KernelError> {
    let body = |index: u32| bodies.get(index as usize).ok_or(KernelError::Crash);
    Ok([body(a)?, body(b)?])
}

/// A component can have several shapes, but it is one thing that collides.
fn by_component(bodies: &[AssemblyBody], overlaps: &[Overlap]) -> Result<Vec<Interference>, KernelError> {
    let mut found: Vec<Interference> = Vec::new();
    let mut known = HashMap::new();
    for Overlap { a, b, volume } in overlaps {
        let [a, b] = things(bodies, *a, *b)?;
        let place = *known.entry([a, b].map(|body| (body.instance, &body.component))).or_insert(found.len());
        match found.get_mut(place) {
            Some(interference) => interference.volume += volume,
            None => found.push(Interference {
                a: a.instance,
                a_component: a.component.clone(),
                b: b.instance,
                b_component: b.component.clone(),
                volume: *volume,
            }),
        }
    }
    Ok(found)
}

/// Of the shapes of two things the closest ones count, and only if the two collide nowhere.
fn closest_first(
    bodies: &[AssemblyBody],
    mut near: Vec<Near>,
    overlaps: &[Interference],
) -> Result<Vec<TooClose>, KernelError> {
    near.sort_by(|one, another| one.distance.total_cmp(&another.distance));
    let colliding = overlaps.iter().map(|found| [(found.a, &found.a_component), (found.b, &found.b_component)]);
    let mut known: HashSet<_> = colliding.collect();
    let mut found = Vec::new();
    for Near { a, b, distance, points } in near {
        let [a, b] = things(bodies, a, b)?;
        if known.insert([a, b].map(|body| (body.instance, &body.component))) {
            let (a_component, b_component) = (a.component.clone(), b.component.clone());
            found.push(TooClose { a: a.instance, a_component, b: b.instance, b_component, distance, points });
        }
    }
    Ok(found)
}

/// Compares every item with those of other groups. The worker does it in portions, and `before_each` lets others at it
/// in between.
fn compare(
    kernel: &impl Kernel,
    items: &[PlacedState],
    groups: &[u32],
    gap: f64,
    before_each: &dyn Fn(),
) -> Result<Found, KernelError> {
    let (mut all, mut from) = (Found::default(), 0);
    loop {
        before_each();
        let request = KernelRequest::Interference { items: items.to_vec(), groups: groups.to_vec(), gap, from };
        let KernelResponse::Overlaps { found, near, next } = kernel.call(request)? else {
            return Err(KernelError::Crash);
        };
        all.overlaps.extend(found);
        all.near.extend(near);
        match next {
            None => return Ok(all),
            Some(next) if next > from => from = next,
            // Asking for the same pairs over and over would never end.
            Some(_) => return Err(KernelError::Crash),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use allsmith_doc_model::Transform;
    use allsmith_kernel_proto::{ShapeFile, StateId};

    use super::*;
    use crate::testing::FakeKernel;

    #[test]
    fn interference_is_put_together_from_portions() {
        let (kernel, state) = (FakeKernel::new(), StateId([1; 32]));
        let shape = ShapeFile::Step { file: b"a box of 10 mm".to_vec(), scale: [1.0; 3] };
        kernel.call(KernelRequest::LoadShape { output: state, shape }).unwrap();
        let items = [0.0, 5.0, 50.0, 9.0].map(|x| {
            let transform = Transform { translation: [x, 0.0, 0.0], ..Transform::IDENTITY };
            PlacedState { name: "box".into(), state, transform }
        });
        let shared = |a: u32, b: u32, width: f64| Overlap { a, b, volume: width * 100.0 };
        let near = |a: u32, b: u32, ends: [f64; 2]| Near {
            a,
            b,
            distance: (ends[0] - ends[1]).abs(),
            points: ends.map(|x| [x, 5.0, 5.0]),
        };
        let expected = Ok(Found {
            overlaps: vec![shared(0, 1, 5.0), shared(0, 3, 1.0), shared(1, 3, 6.0)],
            near: vec![near(1, 2, [15.0, 50.0]), near(2, 3, [50.0, 19.0])],
        });
        let portions = Cell::new(0);
        let compare = |groups| compare(&kernel, &items, groups, 40.0, &|| portions.set(portions.get() + 1));
        let apart = &[0, 1, 2, 3];
        assert_eq!(compare(apart), expected);
        for (pairs, calls) in [(1, 6), (4, 2), (6, 1), (100, 1)] {
            kernel.compare_in_portions(pairs);
            kernel.reset_counts();
            portions.set(0);
            assert_eq!(compare(apart), expected, "{pairs} pairs at a time");
            assert_eq!([kernel.calls(), portions.get()], [calls; 2], "{pairs} pairs at a time");
        }
        assert_eq!(compare(&[0, 0, 1, 1]).unwrap().overlaps, [shared(0, 3, 1.0), shared(1, 3, 6.0)]);
        kernel.compare_in_portions(0);
        assert_eq!(compare(apart), Err(KernelError::Crash));
    }
}
