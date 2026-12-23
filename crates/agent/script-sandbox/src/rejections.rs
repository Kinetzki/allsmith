use std::{cell::RefCell, rc::Rc};

use rquickjs::{Persistent, Runtime, Value};

use crate::failure::Thrown;

const MAX_TRACKED: usize = 100;

/// Rejected promises that nothing handles yet. Without this, a failed design command inside an
/// `async` function that nobody awaits would go unnoticed and the rest would still commit.
#[derive(Clone, Default)]
pub struct Rejections(Rc<RefCell<Vec<Rejection>>>);

struct Rejection {
    promise: Persistent<Value<'static>>,
    thrown: Thrown,
}

impl Rejections {
    pub fn watch(runtime: &Runtime) -> Self {
        let rejections = Self::default();
        let tracked = rejections.clone();
        runtime.set_host_promise_rejection_tracker(Some(Box::new(move |ctx, promise, reason, is_handled| {
            let promise = Persistent::save(&ctx, promise);
            if is_handled {
                tracked.0.borrow_mut().retain(|rejection| rejection.promise != promise);
            } else if tracked.0.borrow().len() < MAX_TRACKED {
                let thrown = Thrown::read(&ctx, reason);
                tracked.0.borrow_mut().push(Rejection { promise, thrown });
            }
        })));
        rejections
    }

    pub fn first(&self) -> Option<Thrown> {
        self.0.borrow().first().map(|rejection| rejection.thrown.clone())
    }

    /// Must run before the engine goes away, because it owns the saved promises.
    pub fn clear(&self) {
        let released = self.0.take();
        drop(released);
    }
}
