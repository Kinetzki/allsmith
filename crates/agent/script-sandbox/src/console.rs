const MAX_LINES: usize = 1000;
const MAX_TOTAL_BYTES: usize = 64 * 1024;
const TRUNCATED: &str = "(further output was dropped)";

/// Bounds what a script can print.
#[derive(Default)]
pub struct LogBudget {
    lines: usize,
    bytes: usize,
    closed: bool,
}

impl LogBudget {
    /// How many more bytes fit, or `None` once the budget is spent.
    pub fn room(&self) -> Option<usize> {
        (!self.closed).then(|| MAX_TOTAL_BYTES - self.bytes)
    }

    /// The text to print for `line`, or `None` once the budget is spent.
    pub fn admit(&mut self, line: String) -> Option<String> {
        if self.closed {
            return None;
        }
        self.lines += 1;
        self.bytes = self.bytes.saturating_add(line.len());
        if self.lines > MAX_LINES || self.bytes > MAX_TOTAL_BYTES {
            self.closed = true;
            return Some(TRUNCATED.to_owned());
        }
        Some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_stops_after_the_line_limit() {
        let mut budget = LogBudget::default();
        let printed: Vec<_> = (0..1500).filter_map(|i| budget.admit(i.to_string())).collect();
        assert_eq!(printed.len(), 1001);
        assert_eq!(printed[999], "999");
        assert_eq!(printed[1000], "(further output was dropped)");
    }

    #[test]
    fn one_huge_line_closes_the_log() {
        let mut budget = LogBudget::default();
        assert_eq!(budget.admit("x".repeat(65_537)).as_deref(), Some("(further output was dropped)"));
        assert_eq!(budget.admit("later".into()), None);
    }
}
