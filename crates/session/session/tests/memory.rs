//! What a long session costs on a board of the size that has to work well (D39).
#![allow(unsafe_code)]

use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
};

use allsmith_doc_model::Command;
use allsmith_electronics_model::{BoardEdit, testing::large};
use allsmith_project_store::FolderRepository;
use allsmith_session::{
    Actor, ChangeRequest, HostMode, Session, SessionDeps,
    testing::{FakeKernel, MemoryLibrary, samples::electronics},
};

struct Counting;

static USED: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static COUNTING: Counting = Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        USED.fetch_add(layout.size(), Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        USED.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(block, layout) }
    }
}

const CHANGES: usize = 1_000;

#[test]
#[ignore = "slow"]
fn t_session_29_a_thousand_changes_to_a_large_board_stay_small_and_can_all_be_undone() {
    let sample = large::circuit();
    let folder = tempfile::tempdir().unwrap();
    let deps = SessionDeps {
        kernel: Arc::new(FakeKernel::new()),
        repository: Arc::new(FolderRepository::open(folder.path()).unwrap()),
        library: Arc::new(MemoryLibrary::default()),
    };
    let session = Session::open(deps, HostMode::App).unwrap();
    let apply = |commands| {
        let request = ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None };
        session.apply(request).unwrap()
    };
    let board = large::board(&sample);
    let id = board.id;
    apply(electronics(&sample, board));
    let start = session.snapshot().project.clone();

    let before = USED.load(Relaxed);
    for change in 0..CHANGES {
        let edit = if change % 2 == 0 {
            BoardEdit::Place { placement: large::place(&sample, change % large::COMPONENTS, 100 + change as i64) }
        } else {
            BoardEdit::Lay { tracks: vec![large::piece(large::TRACKS + change)], vias: Vec::new() }
        };
        apply(vec![Command::EditBoard { board: id, edits: vec![edit] }]);
    }
    let grown = USED.load(Relaxed).saturating_sub(before);
    assert!(grown < 500_000_000, "{grown} bytes");
    println!("{} bytes for each change", grown / CHANGES);

    for _ in 0..CHANGES {
        session.undo(Actor::User, None).unwrap();
    }
    assert_eq!(session.snapshot().project, start);
}
