use std::{cell::RefCell, f64::consts::PI, rc::Rc};

use allsmith_doc_model::{BodyOperation, Transform};
use allsmith_kernel_proto::{KernelError, KernelRequest, KernelResponse, Overlap, PlacedState};
use kernel_worker::Worker;

use crate::{
    checks::assert_close,
    part::{GROUND, Kernel, Part},
    shapes::{JOIN, add_block, block, extrude},
};

fn overlaps(kernel: &Kernel, items: Vec<PlacedState>) -> Vec<Overlap> {
    match kernel.call(KernelRequest::Interference { items }).unwrap() {
        KernelResponse::Overlaps(overlaps) => overlaps,
        other => panic!("{other:?}"),
    }
}

/// The block is 10 x 20 x 30 mm.
#[test]
fn t_worker_05_only_shared_volume_counts() {
    let (part, _) = block();
    let cases = [
        ("overlapping", [9.0, 0.0, 0.0], Some(1.0 * 20.0 * 30.0)),
        ("inside each other", [0.0; 3], Some(6000.0)),
        ("touching at a face", [10.0, 0.0, 0.0], None),
        ("touching at an edge", [10.0, 20.0, 0.0], None),
        ("disjoint", [50.0, 0.0, 0.0], None),
    ];
    for (name, offset, expected) in cases {
        let found = overlaps(&part.kernel, vec![part.placed("a", [0.0; 3]), part.placed("b", offset)]);
        assert_eq!(found.len(), usize::from(expected.is_some()), "{name}: {found:?}");
        for (overlap, volume) in found.iter().zip(expected) {
            assert_eq!((overlap.a, overlap.b), (0, 1));
            assert_close(overlap.volume, volume);
        }
    }
}

/// Two of the pairs lie the same way to each other, the others do not.
#[test]
fn t_worker_05_every_pair_is_compared() {
    let (part, _) = block();
    let row = [0.0, 100.0, 105.0, 5.0, 108.0].map(|x| part.placed("block", [x, 0.0, 0.0]));
    let found = overlaps(&part.kernel, row.to_vec());
    let pairs: Vec<(u32, u32)> = found.iter().map(|overlap| (overlap.a, overlap.b)).collect();
    assert_eq!(pairs, [(0, 3), (1, 2), (1, 4), (2, 4)]);
    for (overlap, width) in found.iter().zip([5.0, 5.0, 2.0, 7.0]) {
        assert_close(overlap.volume, width * 20.0 * 30.0);
    }
}

#[test]
fn t_worker_05_a_pin_that_fills_its_hole_only_touches() {
    let kernel = Kernel::default();
    let round = |radius: f64, hole: Option<f64>| {
        let mut part = Part::on(&kernel);
        let sketch = part.sketch(GROUND, |draw| {
            draw.circle([0.0, 0.0], radius);
            if let Some(hole) = hole {
                draw.circle([0.0, 0.0], hole);
            }
        });
        part.add(extrude(sketch, 10.0, BodyOperation::NewBody));
        part
    };
    let (ring, snug, tight) = (round(20.0, Some(5.0)), round(5.0, None), round(6.0, None));
    let origin = [0.0; 3];
    assert_eq!(overlaps(&kernel, vec![ring.placed("ring", origin), snug.placed("pin", origin)]), []);
    let found = overlaps(&kernel, vec![ring.placed("ring", origin), tight.placed("pin", origin)]);
    assert_close(found[0].volume, PI * (36.0 - 25.0) * 10.0);
}

/// Each part takes four steps, so all steps together are more than the worker keeps.
#[test]
fn t_worker_05_parts_are_compared_although_their_steps_do_not_all_fit_in_memory() {
    const PARTS: usize = 4;
    let steps = Rc::new(RefCell::new(Vec::new()));
    let (mut worker, log) = (Worker::with_capacity(PARTS), steps.clone());
    let kernel = Kernel::new(move |request| {
        if matches!(request, KernelRequest::Build { .. }) {
            log.borrow_mut().push(request.clone());
        }
        worker.handle(request)
    });
    let row = [0.0, 9.0, 18.0, 27.0].map(|x| {
        let mut part = Part::on(&kernel);
        add_block(&mut part, [0.0, 0.0], [10.0, 20.0], 30.0, BodyOperation::NewBody);
        add_block(&mut part, [0.0, 0.0], [5.0, 5.0], 40.0, JOIN);
        part.placed("part", [x, 0.0, 0.0])
    });
    let expected = overlaps(&kernel, row.to_vec());
    assert_eq!(expected.len(), PARTS - 1);

    let steps = steps.take();
    assert!(steps.len() > 2 * PARTS);
    let mut restarted = Worker::with_capacity(PARTS);
    // The second round finds some of the steps in memory.
    for step in steps.iter().chain(&steps) {
        restarted.handle(step.clone()).unwrap();
    }
    assert_eq!(overlaps(&Kernel::new(move |request| restarted.handle(request)), row.to_vec()), expected);
}

#[test]
fn placements_turn_and_are_checked() {
    let kernel = Kernel::default();
    let mut part = Part::on(&kernel);
    add_block(&mut part, [0.0, 0.0], [10.0, 2.0], 2.0, BodyOperation::NewBody);
    let half = 0.5_f64.sqrt();
    let mut turned = part.placed("turned", [0.0; 3]);
    // A quarter turn about Z lays the block along Y, from x = -2 to 0. Moving it back by 2
    // leaves a common corner of 2 x 2 x 2 mm.
    turned.transform = Transform { translation: [2.0, 0.0, 0.0], rotation: [0.0, 0.0, half, half] };
    let found = overlaps(&kernel, vec![part.placed("block", [0.0; 3]), turned.clone()]);
    assert_close(found[0].volume, 8.0);

    turned.transform.rotation = [0.0; 4];
    let refused = kernel.call(KernelRequest::Interference { items: vec![turned] });
    assert!(matches!(refused, Err(KernelError::Rejected { .. })), "{refused:?}");
}
