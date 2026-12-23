//! A disk that fails on demand.

use std::{
    fs::{self, OpenOptions},
    io::{self, Seek, SeekFrom, Write},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use crate::disk::{Disk, RealDisk};

/// Fails chosen operations, counted from 0. A failing write leaves half of its content behind.
#[derive(Clone)]
pub struct FaultyDisk {
    calls: Arc<AtomicUsize>,
    fails: Arc<dyn Fn(usize) -> bool + Send + Sync>,
}

impl FaultyDisk {
    pub fn new(fails: impl Fn(usize) -> bool + Send + Sync + 'static) -> Self {
        Self { calls: Arc::default(), fails: Arc::new(fails) }
    }

    /// As if the process died: nothing works from that operation on, not even cleaning up.
    pub fn killed_at(call: usize) -> Self {
        Self::new(move |current| current >= call)
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn next_fails(&self) -> bool {
        (self.fails)(self.calls.fetch_add(1, Ordering::SeqCst))
    }

    fn run(&self, operation: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        if self.next_fails() { Err(io::ErrorKind::StorageFull.into()) } else { operation() }
    }
}

impl Disk for FaultyDisk {
    fn create_folder(&self, path: &Path) -> io::Result<()> {
        self.run(|| RealDisk.create_folder(path))
    }

    fn write_file(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        if self.next_fails() {
            fs::write(path, &bytes[..bytes.len() / 2])?;
            return Err(io::ErrorKind::StorageFull.into());
        }
        RealDisk.write_file(path, bytes)
    }

    /// Fails only after writing everything, as when the last sync goes wrong.
    fn write_from(&self, path: &Path, start: u64, bytes: &[u8]) -> io::Result<()> {
        if self.next_fails() {
            let mut file = OpenOptions::new().write(true).create(true).truncate(false).open(path)?;
            file.seek(SeekFrom::Start(start))?;
            file.write_all(bytes)?;
            return Err(io::ErrorKind::StorageFull.into());
        }
        RealDisk.write_from(path, start, bytes)
    }

    fn sync_file(&self, path: &Path) -> io::Result<()> {
        self.run(|| RealDisk.sync_file(path))
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.run(|| RealDisk.rename(from, to))
    }

    fn rename_new(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.run(|| RealDisk.rename_new(from, to))
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.run(|| RealDisk.remove_file(path))
    }

    fn remove_folder(&self, path: &Path) -> io::Result<()> {
        self.run(|| RealDisk.remove_folder(path))
    }
}
