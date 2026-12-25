//! Text a script hands over leaves the engine, where the engine's own memory limit cannot count it.
#![allow(unsafe_code)]

#[path = "sandbox/support/mod.rs"]
mod support;

use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

use support::run_script;

/// Sees only what Rust allocates, because the engine takes its memory from C.
struct Counting;

static USED: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static COUNTING: Counting = Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        PEAK.fetch_max(USED.fetch_add(layout.size(), Relaxed) + layout.size(), Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        USED.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(block, layout) }
    }
}

#[test]
#[ignore = "slow"]
fn t_script_05_text_that_leaves_the_engine_is_bounded_as_well() {
    let cases = [
        ("console", "console.log(big, big, big)"),
        ("console with an object", "console.log({ big })"),
        ("message", "throw new Error(big)"),
        ("code", "throw Object.assign(new Error('e'), { code: big })"),
        ("stack", "throw Object.assign(new Error('e'), { stack: big })"),
        ("thrown text", "throw big"),
        ("promises nobody handles", "for (let i = 0; i < 5; i++) Promise.reject(new Error(big))"),
        ("result", "return big"),
        ("arguments", "design.echo({ big })"),
    ];
    for (name, source) in cases {
        let before = USED.load(Relaxed);
        PEAK.store(before, Relaxed);
        let outcome = run_script(&format!("const big = 'x'.repeat(40e6); {source}"));
        let copied = PEAK.load(Relaxed) - before;
        assert!(copied < 10_000_000, "{name}: {copied} bytes for {:.200}", format!("{outcome:?}"));
    }
}
