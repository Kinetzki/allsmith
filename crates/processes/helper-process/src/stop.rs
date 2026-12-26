use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// Ends the work of a helper from another thread. Its copies belong together.
#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn set(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}
