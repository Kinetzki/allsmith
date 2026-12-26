//! The app's own log, of this run and the one before it.

use std::{
    fs::{self, File, OpenOptions},
    io,
    os::windows::fs::FileExt,
    path::{Path, PathBuf},
    sync::Arc,
};

use allsmith_agent_tools::Run;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::{Layer, filter::Targets, fmt, layer::SubscriberExt, util::SubscriberInitExt};

const CURRENT: &str = "allsmith.log";
const PREVIOUS: &str = "allsmith-previous.log";
/// Agents are shown the end of a log only, and that of a long run would take much memory.
const SHOWN_BYTES: u64 = 1024 * 1024;

pub struct AppLog {
    /// Another window of the app renames the file when it starts, and this one goes on writing into it.
    file: Arc<File>,
    previous: PathBuf,
}

impl AppLog {
    /// Begins a new log. The one that lies there becomes that of the previous run, whose log is given up.
    pub fn open(folder: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let [current, previous] = [CURRENT, PREVIOUS].map(|name| folder.join(name));
        match fs::rename(&current, &previous) {
            Err(cause) if cause.kind() != io::ErrorKind::NotFound => {
                eprintln!("the log of the previous run could not be kept: {cause}");
            }
            _ => {}
        }
        File::create(&current)?;
        // Entries always go to the end, wherever somebody reads.
        let file = OpenOptions::new().read(true).append(true).open(&current)?;
        Ok(Self { file: Arc::new(file), previous })
    }

    /// Lets the whole program write here.
    pub fn start(&self) {
        // The protocol library logs whole messages below warnings, and those hold the user's designs.
        let filter = Targets::new().with_default(LevelFilter::INFO).with_target("rmcp", LevelFilter::WARN);
        let to_file = fmt::layer().with_ansi(false).with_writer(self.writer()).with_filter(filter);
        if let Err(cause) = tracing_subscriber::registry().with(to_file).try_init() {
            eprintln!("logging was already set up: {cause}");
        }
    }

    /// Where new entries go.
    pub fn writer(&self) -> Arc<File> {
        Arc::clone(&self.file)
    }

    /// The end of the log, which may begin in the middle of an entry.
    pub fn end_of(&self, run: Run) -> io::Result<Option<String>> {
        match run {
            Run::Current => end(&self.file).map(Some),
            Run::Previous => match File::open(&self.previous) {
                Ok(file) => end(&file).map(Some),
                Err(cause) if cause.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(cause) => Err(cause),
            },
        }
    }
}

fn end(file: &File) -> io::Result<String> {
    let length = file.metadata()?.len();
    let start = length.saturating_sub(SHOWN_BYTES);
    let mut bytes = vec![0; (length - start) as usize];
    let mut read = 0;
    while read < bytes.len() {
        match file.seek_read(&mut bytes[read..], start + read as u64)? {
            0 => break,
            more => read += more,
        }
    }
    Ok(String::from_utf8_lossy(&bytes[..read]).into_owned())
}
