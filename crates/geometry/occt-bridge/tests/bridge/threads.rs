//! The app calls OCCT on one thread only, but tests run side by side in one process.

use std::{sync::Barrier, thread};

use allsmith_occt_bridge::{PlacedShape, read_colored_step, read_step, write_step};

use crate::shapes::{IDENTITY, block};

/// OCCT prepares its tables for STEP files on first use. Without the lock in the bridge, this test alone in a process
/// ended with a crash in two or three of a hundred runs.
#[test]
fn step_files_can_be_written_and_read_on_several_threads() {
    const THREADS: usize = 8;
    let start = Barrier::new(THREADS);
    thread::scope(|threads| {
        for _ in 0..THREADS {
            threads.spawn(|| {
                let shape = block(1.0, 2.0, 3.0).shape;
                start.wait();
                let step = write_step(&[PlacedShape { shape, name: "part".into(), matrix: IDENTITY }], &[]).unwrap();
                assert_eq!(read_step(&step).unwrap().solids.len(), 1);
                assert_eq!(read_colored_step(&step, [1.0; 3]).unwrap().solids.len(), 1);
            });
        }
    });
}
