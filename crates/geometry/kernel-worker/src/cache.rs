use std::{collections::HashMap, rc::Rc};

use allsmith_kernel_proto::StateId;

use crate::state::PartState;

/// Built parts by id. An assembly needs the finished states of all its parts at once, so they are
/// kept apart from the intermediate ones, which a later step was built on.
pub struct StateCache {
    finished: Pool,
    intermediate: Pool,
}

impl StateCache {
    /// Keeps at most `states` of each kind, and the intermediate ones only up to `faces` in total.
    pub fn new(states: usize, faces: usize) -> Self {
        Self { finished: Pool::new(states, usize::MAX), intermediate: Pool::new(states, faces) }
    }

    pub fn get(&mut self, id: StateId) -> Option<Rc<PartState>> {
        self.finished.get(id).or_else(|| self.intermediate.get(id))
    }

    /// Must follow every build, even of a known state: it may have become the last step again.
    pub fn insert(&mut self, input: Option<StateId>, output: StateId, state: Rc<PartState>) {
        if let Some((id, entry)) = input.and_then(|id| self.finished.states.remove_entry(&id)) {
            self.intermediate.insert(id, entry.state);
        }
        self.intermediate.states.remove(&output);
        self.finished.insert(output, state);
    }
}

/// Drops the states unused for longest when there are too many or they have too many faces.
struct Pool {
    states: HashMap<StateId, Entry>,
    max_states: usize,
    max_faces: usize,
    clock: u64,
}

struct Entry {
    state: Rc<PartState>,
    last_use: u64,
}

impl Pool {
    fn new(max_states: usize, max_faces: usize) -> Self {
        Self { states: HashMap::new(), max_states, max_faces, clock: 0 }
    }

    fn get(&mut self, id: StateId) -> Option<Rc<PartState>> {
        self.clock += 1;
        let entry = self.states.get_mut(&id)?;
        entry.last_use = self.clock;
        Some(entry.state.clone())
    }

    fn insert(&mut self, id: StateId, state: Rc<PartState>) {
        self.clock += 1;
        self.states.insert(id, Entry { state, last_use: self.clock });
        while self.is_too_full() {
            let Some(oldest) = self.states.iter().min_by_key(|(_, entry)| entry.last_use).map(|(id, _)| *id) else {
                return;
            };
            self.states.remove(&oldest);
        }
    }

    /// The newest state stays however large it is, because the step being edited is built on it.
    fn is_too_full(&self) -> bool {
        let faces = |state: &PartState| state.bodies.iter().map(|body| body.solid.names.len()).sum::<usize>();
        self.states.len() > 1
            && (self.states.len() > self.max_states
                || self.states.values().map(|entry| faces(&entry.state)).sum::<usize>() > self.max_faces)
    }
}

#[cfg(test)]
mod tests {
    use allsmith_doc_model::{BodyId, FeatureId};
    use allsmith_occt_bridge::compound;

    use super::*;
    use crate::{named::NamedShape, state::Body};

    fn id(n: u8) -> StateId {
        StateId([n; 32])
    }

    /// Builds the states one on top of the other.
    fn build(cache: &mut StateCache, steps: &[u8]) {
        let mut input = None;
        for step in steps {
            cache.insert(input, id(*step), Rc::default());
            input = Some(id(*step));
        }
    }

    #[test]
    fn the_least_recently_used_state_goes_first() {
        let mut cache = StateCache::new(2, usize::MAX);
        cache.insert(None, id(1), Rc::default());
        cache.insert(None, id(2), Rc::default());
        assert!(cache.get(id(1)).is_some());
        cache.insert(None, id(3), Rc::default());
        assert!(cache.get(id(2)).is_none());
        assert!(cache.get(id(1)).is_some() && cache.get(id(3)).is_some());
    }

    #[test]
    fn building_a_state_again_replaces_it() {
        let mut cache = StateCache::new(2, usize::MAX);
        cache.insert(None, id(7), Rc::default());
        cache.insert(None, id(7), Rc::default());
        cache.insert(None, id(8), Rc::default());
        assert!(cache.get(id(7)).is_some());
    }

    #[test]
    fn the_steps_of_one_part_do_not_push_out_another() {
        let mut cache = StateCache::new(2, usize::MAX);
        build(&mut cache, &[1, 2, 3]);
        build(&mut cache, &[11, 12, 13, 14, 15]);
        assert!(cache.get(id(3)).is_some() && cache.get(id(15)).is_some());
        assert!(cache.get(id(14)).is_some() && cache.get(id(13)).is_some());
        assert!(cache.get(id(12)).is_none());
    }

    #[test]
    fn a_step_that_became_the_last_one_again_is_finished() {
        let mut cache = StateCache::new(2, usize::MAX);
        build(&mut cache, &[1, 2, 3]);
        build(&mut cache, &[1, 2]);
        build(&mut cache, &[11, 12, 13, 14]);
        assert!(cache.get(id(2)).is_some());
    }

    #[test]
    fn intermediate_states_are_limited_by_their_faces_but_the_newest_stays() {
        let with_faces = |count: usize| {
            let mut state = PartState::default();
            let solid = NamedShape { shape: compound(&[]).unwrap(), names: vec![String::new(); count].into() };
            state.bodies.push(Body { id: BodyId { feature: FeatureId::new(), index: 0 }, solid });
            Rc::new(state)
        };
        let mut cache = StateCache::new(100, 10);
        cache.insert(None, id(1), with_faces(6));
        cache.insert(Some(id(1)), id(2), with_faces(4));
        cache.insert(Some(id(2)), id(3), with_faces(40));
        assert!(cache.get(id(1)).is_some() && cache.get(id(2)).is_some());
        cache.insert(Some(id(3)), id(4), with_faces(40));
        assert!(cache.get(id(1)).is_none() && cache.get(id(2)).is_none());
        assert!(cache.get(id(3)).is_some() && cache.get(id(4)).is_some());
    }
}
