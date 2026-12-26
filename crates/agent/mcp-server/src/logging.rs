use std::{
    collections::VecDeque,
    io::{self, Write},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use tracing::level_filters::LevelFilter;
use tracing_subscriber::{
    Layer,
    filter::Targets,
    fmt::{self, writer::Tee},
    layer::SubscriberExt,
    util::SubscriberInitExt,
};

const KEPT_BYTES: usize = 256 * 1024;

/// What was logged lately, for agents that ask. It is only in memory, because this server writes no files besides the
/// project's.
#[derive(Default)]
pub struct RecentLog(Mutex<VecDeque<u8>>);

/// To stderr, because stdout belongs to MCP.
pub fn start() -> Arc<RecentLog> {
    let recent = Arc::new(RecentLog::default());
    // The protocol library logs whole messages below warnings, and those hold the user's designs.
    let filter = Targets::new().with_default(LevelFilter::INFO).with_target("rmcp", LevelFilter::WARN);
    let writer = Tee::new(io::stderr, Arc::clone(&recent));
    tracing_subscriber::registry().with(fmt::layer().with_writer(writer).with_ansi(false).with_filter(filter)).init();
    recent
}

impl RecentLog {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(self.lock().make_contiguous()).into_owned()
    }

    fn lock(&self) -> MutexGuard<'_, VecDeque<u8>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Write for &RecentLog {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut kept = self.lock();
        kept.extend(bytes);
        let excess = kept.len().saturating_sub(KEPT_BYTES);
        kept.drain(..excess);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_mcp_11_only_the_latest_part_of_the_log_is_kept() {
        let log = RecentLog::default();
        let entries = 40_000;
        for number in 0..entries {
            writeln!(&log, "entry {number} ü").unwrap();
        }
        let text = log.text();
        assert!((KEPT_BYTES - 4..=KEPT_BYTES + 4).contains(&text.len()), "{}", text.len());
        assert!(text.ends_with(&format!("entry {} ü\n", entries - 1)) && !text.contains("entry 1 ü"));
    }
}
