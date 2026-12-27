//! Simulations that are started while another one runs.

use std::{
    collections::VecDeque,
    io,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread::{self, JoinHandle},
};

use allsmith_simulator_client::Simulator;

use crate::{
    JobState,
    job::{Job, Task},
};

/// One is simulated, the others wait in line (A323).
pub const MOST_AT_ONCE: usize = 9;

/// Whoever comes first gets the simulator first.
pub struct Line {
    simulator: Arc<dyn Simulator>,
    places: Mutex<Places>,
}

#[derive(Default)]
struct Places {
    waiting: VecDeque<(Arc<Job>, Task)>,
    is_simulating: bool,
    /// Whether the thread comes back for the next one. Otherwise there is none, or it is about to end.
    has_worker: bool,
    worker: Option<JoinHandle<()>>,
}

pub enum Refusal {
    Full,
    NoThread(io::Error),
}

impl Line {
    pub fn new(simulator: Arc<dyn Simulator>) -> Self {
        Self { simulator, places: Mutex::default() }
    }

    pub fn join(self: &Arc<Self>, job: &Arc<Job>, task: Task) -> Result<(), Refusal> {
        let mut places = self.places();
        if places.waiting.len() + usize::from(places.is_simulating) >= MOST_AT_ONCE {
            return Err(Refusal::Full);
        }
        if places.has_worker {
            job.enter(JobState::Waiting);
        } else {
            let line = Arc::clone(self);
            let worker = thread::Builder::new().name("simulation".to_owned()).spawn(move || line.work());
            places.worker = Some(worker.map_err(Refusal::NoThread)?);
            places.has_worker = true;
            job.enter(JobState::Running);
        }
        places.waiting.push_back((Arc::clone(job), task));
        Ok(())
    }

    /// One that waits is over at once, one that runs as soon as the simulator is gone.
    pub fn stop(&self, job: &Job) {
        job.stop();
        let mut places = self.places();
        if let Some(place) = places.waiting.iter().position(|(waiting, _)| waiting.id() == job.id()) {
            places.waiting.remove(place);
            job.end_before_its_turn();
        }
    }

    /// Until the thread has nothing to do any more.
    pub fn finish(&self) {
        let worker = self.places().worker.take();
        if worker.is_some_and(|worker| worker.join().is_err()) {
            tracing::error!("the thread of the simulations ended with a panic");
        }
    }

    fn work(&self) {
        loop {
            let next = {
                let mut places = self.places();
                let next = places.waiting.pop_front();
                places.is_simulating = next.is_some();
                places.has_worker = next.is_some();
                next
            };
            let Some((job, task)) = next else { return };
            job.run(task, &*self.simulator);
        }
    }

    fn places(&self) -> MutexGuard<'_, Places> {
        self.places.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
