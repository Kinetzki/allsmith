//! Parts that build but cannot be shown.

mod common;

use std::{
    collections::BTreeSet,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use allsmith_doc_model::{FeatureId, Part};
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse, StateId};
use allsmith_rebuilder::{FailureCode, ImportSource, RebuildError, Rebuilder};
use allsmith_session::testing::FakeKernel;
use common::{cube, ids, part, rebuild};

struct NoImports;

impl ImportSource for NoImports {
    fn read(&self, file: &str) -> Result<Vec<u8>, String> {
        Err(file.to_owned())
    }
}

/// Builds everything, but every look at a part that contains `culprit` ends the worker.
struct BadShape {
    inner: FakeKernel,
    culprit: FeatureId,
    error: KernelError,
    spoiled: Mutex<BTreeSet<StateId>>,
    failed_looks: AtomicUsize,
}

impl BadShape {
    fn new(culprit: FeatureId, error: KernelError) -> Arc<Self> {
        let failed_looks = AtomicUsize::new(0);
        Arc::new(Self { inner: FakeKernel::new(), culprit, error, spoiled: Mutex::default(), failed_looks })
    }

    fn failed_looks(&self) -> usize {
        self.failed_looks.load(Ordering::SeqCst)
    }
}

impl Kernel for BadShape {
    fn call(&self, request: KernelRequest) -> Result<KernelResponse, KernelError> {
        let mut spoiled = self.spoiled.lock().unwrap();
        if let KernelRequest::Build { input, output, feature, .. } = &request
            && (feature.id == self.culprit || input.is_some_and(|input| spoiled.contains(&input)))
        {
            spoiled.insert(*output);
        }
        let is_bad_look = matches!(&request, KernelRequest::Topology { state } if spoiled.contains(state));
        let answer = self.inner.call(request)?;
        if is_bad_look {
            self.failed_looks.fetch_add(1, Ordering::SeqCst);
            self.inner.restart();
            return Err(self.error.clone());
        }
        Ok(answer)
    }
}

/// Eight separate blocks, so 16 features.
fn blocks() -> Part {
    part((0..8).flat_map(|at| cube(f64::from(at) * 20.0, [30.0, 20.0, 10.0])))
}

#[test]
fn t_rebuild_05_a_part_that_cannot_be_shown_is_the_fault_of_one_feature() {
    let original = blocks();
    let all = ids(&original);
    let errors = [
        (KernelError::Rejected { reason: "the shape is invalid".into() }, FailureCode::BuildFailed),
        (KernelError::Timeout, FailureCode::KernelTimeout),
    ];
    // Each failed look can take as long as the worker is given to answer.
    let cases = [
        ("found while opening", 5, None, 4),
        ("made by the last feature", 15, None, 4),
        ("exposed by an earlier edit", 5, Some(1), 5),
        ("made by the edit", 5, Some(5), 2),
        ("made by an edit of the last feature", 15, Some(15), 1),
    ];
    for (error, code) in errors {
        for (name, culprit, edited, most_looks) in cases {
            let kernel = BadShape::new(all[culprit], error.clone());
            let rebuilder = Rebuilder::new(kernel.clone(), Arc::new(NoImports));
            let result = rebuild(&rebuilder, &original, None, edited.map(|at: usize| all[at]));
            assert!(kernel.failed_looks() <= most_looks, "{name}: {}", kernel.failed_looks());
            if edited == Some(culprit) {
                let failure = result.unwrap_err();
                assert_eq!((failure.feature, failure.code), (all[culprit], code), "{name}");
                assert_eq!(failure.message, error.to_string(), "{name}");
                continue;
            }
            let built = result.unwrap();
            assert_eq!(built.failures.keys().collect::<Vec<_>>(), [&all[culprit]], "{name}");
            assert_eq!(built.failures[&all[culprit]].code, code, "{name}");
            assert_eq!(built.topology.bodies.len(), 7, "{name}: the rest is still shown");
            let looks = kernel.failed_looks();
            rebuild(&rebuilder, &original, Some(&built), None).unwrap();
            assert_eq!(kernel.failed_looks(), looks, "{name}: the next rebuild knows about it");
        }
    }
}

#[test]
fn a_search_for_the_broken_feature_can_be_stopped() {
    let original = blocks();
    let kernel = BadShape::new(ids(&original)[5], KernelError::Timeout);
    let rebuilder = Rebuilder::new(kernel.clone(), Arc::new(NoImports));
    let stopped = rebuilder.rebuild(&original, None, None, &|| kernel.failed_looks() == 0);
    assert_eq!(stopped.map(drop), Err(RebuildError::Stopped));
    assert_eq!(kernel.failed_looks(), 1);
}
