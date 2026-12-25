//! What collides in an assembly.

use std::{collections::HashMap, iter};

use allsmith_doc_model::AssemblyId;
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse, Overlap, PlacedState};

use super::ProjectView;
use crate::{
    Interference, InterferenceReport, SessionError,
    bodies::{AssemblyBodies, AssemblyBody},
    model::Model,
};

impl ProjectView<'_> {
    /// Waits for 3D shapes that are still loading, but for 45 seconds at most (A180).
    pub fn interference(&self, assembly: AssemblyId) -> Result<InterferenceReport, SessionError> {
        self.with_shapes(&[assembly], |model| self.compared(model, assembly))
    }

    /// Compares everything in an assembly, but not what lies on a board with the rest of that board (A139).
    fn compared(&self, model: &Model, assembly: AssemblyId) -> Result<InterferenceReport, SessionError> {
        let AssemblyBodies { bodies, unknown_heights, boxes } = model.assembly_bodies(assembly)?;
        let state = model.built.assemblies.get(&assembly);
        let without_body = state.map(|state| state.without_body.clone()).unwrap_or_default();
        let mut report = InterferenceReport { overlaps: Vec::new(), unknown_heights, boxes, without_body };
        let instances = (0..).zip(bodies.chunk_by(|a, b| a.instance == b.instance));
        let groups: Vec<u32> = instances.flat_map(|(group, bodies)| iter::repeat_n(group, bodies.len())).collect();
        if groups.last().is_none_or(|last| *last == 0) {
            return Ok(report);
        }
        let items: Vec<PlacedState> = bodies.iter().map(|body| body.placed.clone()).collect();
        let before_each = || self.session.workshop.loader.let_changes_go_first();
        let overlaps = overlaps(&self.kernel(model), &items, &groups, &before_each)?;
        report.overlaps = by_component(&bodies, &overlaps)?;
        Ok(report)
    }
}

/// A component can have several shapes, but it is one thing that collides.
fn by_component(bodies: &[AssemblyBody], overlaps: &[Overlap]) -> Result<Vec<Interference>, KernelError> {
    let body = |index: u32| bodies.get(index as usize).ok_or(KernelError::Crash);
    let mut found: Vec<Interference> = Vec::new();
    let mut known = HashMap::new();
    for Overlap { a, b, volume } in overlaps {
        let (a, b) = (body(*a)?, body(*b)?);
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

/// Compares every item with those of other groups. The worker does it in portions, and `before_each` lets others at it
/// in between.
fn overlaps(
    kernel: &impl Kernel,
    items: &[PlacedState],
    groups: &[u32],
    before_each: &dyn Fn(),
) -> Result<Vec<Overlap>, KernelError> {
    let (mut overlaps, mut from) = (Vec::new(), 0);
    loop {
        before_each();
        let request = KernelRequest::Interference { items: items.to_vec(), groups: groups.to_vec(), from };
        let KernelResponse::Overlaps { found, next } = kernel.call(request)? else {
            return Err(KernelError::Crash);
        };
        overlaps.extend(found);
        match next {
            None => return Ok(overlaps),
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
        let expected = Ok(vec![shared(0, 1, 5.0), shared(0, 3, 1.0), shared(1, 3, 6.0)]);
        let portions = Cell::new(0);
        let overlaps = |groups| overlaps(&kernel, &items, groups, &|| portions.set(portions.get() + 1));
        let apart = &[0, 1, 2, 3];
        assert_eq!(overlaps(apart), expected);
        for (pairs, calls) in [(1, 6), (4, 2), (6, 1), (100, 1)] {
            kernel.compare_in_portions(pairs);
            kernel.reset_counts();
            portions.set(0);
            assert_eq!(overlaps(apart), expected, "{pairs} pairs at a time");
            assert_eq!([kernel.calls(), portions.get()], [calls; 2], "{pairs} pairs at a time");
        }
        assert_eq!(overlaps(&[0, 0, 1, 1]), Ok(vec![shared(0, 3, 1.0), shared(1, 3, 6.0)]));
        kernel.compare_in_portions(0);
        assert_eq!(overlaps(apart), Err(KernelError::Crash));
    }
}
