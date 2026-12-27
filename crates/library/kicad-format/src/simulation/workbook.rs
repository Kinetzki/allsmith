//! The tabs of KiCad's simulator, which it keeps in a file of their own (`.wbk`).

use serde::Deserialize;

use super::commands::Commands;
use crate::{
    KicadError, Reading, Source,
    settings::{line_of, or_default},
};

/// KiCad's own stay below 100 kB.
const MAX_BYTES: usize = 10_000_000;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Workbook {
    pub file: String,
    pub tabs: Vec<Tab>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tab {
    /// Where its commands stand in the file.
    pub line: u32,
    pub commands: Commands,
    /// What it shows, such as `V(/out)`.
    pub curves: Vec<String>,
}

/// The parts of the file that mean something here.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Contents {
    #[serde(deserialize_with = "or_default")]
    tabs: Vec<TabContents>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct TabContents {
    #[serde(deserialize_with = "or_default")]
    commands: Vec<String>,
    #[serde(deserialize_with = "or_default")]
    measurements: Vec<Measured>,
    #[serde(deserialize_with = "or_default")]
    traces: Vec<Trace>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Measured {
    #[serde(deserialize_with = "or_default")]
    expr: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Trace {
    #[serde(deserialize_with = "or_default")]
    signal: String,
}

pub(crate) fn read(source: Source<'_>) -> Result<Reading<Workbook>, KicadError> {
    let refused = |line: usize, reason: String| {
        let line = line.max(1) as u32;
        KicadError::Unreadable { file: source.file.to_owned(), line, reason }
    };
    if source.text.len() > MAX_BYTES {
        return Err(refused(1, format!("it is larger than {} MB", MAX_BYTES / 1_000_000)));
    }
    let contents: Contents =
        serde_json::from_str(source.text).map_err(|error| refused(error.line(), error.to_string()))?;
    let tab = |tab: TabContents| {
        // KiCad puts further ones behind the first, which it makes itself from what is ticked in the window.
        let typed = tab.commands.into_iter().next().unwrap_or_default();
        let mut commands = Commands::read(&typed);
        commands.lost.extend(tab.measurements.iter().map(|measured| format!("measurements `{}`", measured.expr)));
        let curves = tab.traces.into_iter().map(|trace| trace.signal).filter(|signal| !signal.is_empty());
        let in_file = serde_json::to_string(&typed).unwrap_or_default();
        let line = if typed.is_empty() { 1 } else { line_of(source.text, &in_file) };
        Tab { line, commands, curves: curves.collect() }
    };
    let tabs = contents.tabs.into_iter().map(tab).collect();
    Ok(Reading { item: Workbook { file: source.file.to_owned(), tabs }, left_out: Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_have_what_somebody_typed_and_what_they_show() {
        let text = r#"{
  "last_sch_text_sim_command": "",
  "tabs": [
    {
      "analysis": "TRAN",
      "commands": [
        ".tran 1u 10m\n.options gmin=1e-10",
        ".kicad adjustpaths",
        ".save all"
      ],
      "measurements": [
        { "expr": "RMS P(R15)", "format": "3~W" }
      ],
      "traces": [{ "color": "rgb(228, 26, 28)", "signal": "V(/out)", "trace_type": 257 }, { "signal": null }]
    },
    { "analysis": "OP", "commands": null, "traces": [] }
  ],
  "version": 6
}"#;
        let Reading { item, left_out } = read(Source { file: "amp.wbk", text }).unwrap();
        let mut first = Commands::read(".tran 1u 10m\n.options gmin=1e-10");
        assert_eq!((first.known.len(), first.lost.len()), (1, 1));
        first.lost.push("measurements `RMS P(R15)`".to_owned());
        let tabs = [
            Tab { line: 7, commands: first, curves: vec!["V(/out)".to_owned()] },
            Tab { line: 1, commands: Commands::default(), curves: Vec::new() },
        ];
        assert_eq!((item, left_out), (Workbook { file: "amp.wbk".to_owned(), tabs: tabs.into() }, Vec::new()));
    }

    #[test]
    fn a_file_that_is_none_of_kicads_is_refused_with_its_line() {
        let error = read(Source { file: "amp.wbk", text: "{\n  \"tabs\": 3\n}" }).unwrap_err().to_string();
        assert!(error.starts_with("amp.wbk cannot be read: line 2: "), "{error}");
    }
}
