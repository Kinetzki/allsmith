//! Names for files that Windows allows.

use std::collections::BTreeSet;

use crate::escapes;

/// Longer names would make paths that many programs on Windows cannot open.
const MAX_CHARS: usize = 100;
/// Of devices, which no file can have on Windows, whatever follows after a dot.
const DEVICES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];
const NUMBERED_DEVICES: [&str; 2] = ["COM", "LPT"];

/// For a part that is called nothing that a file can be called.
pub(super) const NAMELESS_PART: &str = "unnamed";

/// Names that are in use. On Windows, two that differ only in case are the same.
#[derive(Debug, Default)]
pub(super) struct Taken(BTreeSet<String>);

impl Taken {
    pub fn of<'n>(names: impl Iterator<Item = &'n str>) -> Self {
        Self(names.map(str::to_lowercase).collect())
    }

    /// The name, or if someone has it, the first free one with a number behind it.
    pub fn free(&mut self, name: String) -> String {
        if self.takes(&name) {
            return name;
        }
        let mut numbered = (2_u32..).map(|number| format!("{name}_{number}"));
        numbered.find(|name| self.takes(name)).unwrap_or(name)
    }

    /// Whether the name was free. From now on it is in use.
    pub fn takes(&mut self, name: &str) -> bool {
        self.0.insert(name.to_lowercase())
    }
}

/// A name for a file without its ending: letters and digits of any script, dots, dashes and underscores.
pub(super) fn file_name(text: &str, nameless: &str) -> String {
    let mut name = String::new();
    for character in text.chars().take(MAX_CHARS) {
        if character.is_alphanumeric() || matches!(character, '.' | '-' | '_') {
            name.push(character);
        } else if !name.ends_with('_') {
            name.push('_');
        }
    }
    let name = name.trim_matches(['.', '_']);
    if name.is_empty() { nameless.to_owned() } else { allowed(name) }
}

/// The name for the file of a part, as close to its own as possible. KiCad does not find footprints that have names in
/// braces, because it replaces those once more on the way from the schematic to the board. What this gives stays the
/// same when it is given again.
pub(crate) fn part_file_name(name: &str) -> String {
    let has_meaning = escapes::item_name(name) != name || ["${", "@{"].iter().any(|start| name.contains(start));
    let named = |letter: char| match letter {
        '{' if has_meaning => '(',
        '}' if has_meaning => ')',
        '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
        letter if letter.is_control() => ' ',
        letter => letter,
    };
    let name: String = name.chars().map(named).collect();
    let mut name: String = allowed(name.trim()).chars().take(MAX_CHARS).collect();
    name.truncate(name.trim_end().len());
    if name.ends_with('.') {
        // Windows would cut it off.
        name.pop();
        name.push('_');
    }
    if name.is_empty() { NAMELESS_PART.to_owned() } else { name }
}

fn allowed(name: &str) -> String {
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_uppercase();
    let is_numbered = NUMBERED_DEVICES.iter().filter_map(|device| stem.strip_prefix(device)).any(|number| {
        matches!(number, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "0" | "\u{b9}" | "\u{b2}" | "\u{b3}")
    });
    if is_numbered || DEVICES.contains(&&*stem) { format!("_{name}") } else { name.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_kicad_05_any_text_becomes_the_name_of_a_file() {
        let cases = [
            ("Blinker", "Blinker"),
            ("Rev. 1.2 (final)", "Rev._1.2_final"),
            ("..\\..\\etc/passwd", "etc_passwd"),
            ("東京 Größe", "東京_Größe"),
            ("con", "_con"),
            ("Com1.old", "_Com1.old"),
            ("LPT²", "_LPT²"),
            ("COM10", "COM10"),
            ("console", "console"),
            ("???", "x"),
            ("", "x"),
        ];
        for (text, name) in cases {
            assert_eq!(file_name(text, "x"), name, "{text}");
        }
        assert_eq!(file_name(&"a".repeat(300), "x").len(), MAX_CHARS);
    }

    #[test]
    fn t_kicad_05_the_file_of_a_part_is_called_like_the_part() {
        for name in ["R_0603", "TO-220-3 (upright)", ".5 mm, 2 % #1", "x{y} ~{a}", "$1", "東京 Größe"] {
            assert_eq!(part_file_name(name), name);
        }
        let changed = [
            ("a/b\\c", "a_b_c"),
            ("a:b|c", "a_b_c"),
            ("<\"x\">?*", "__x____"),
            (" blank\n", "blank"),
            ("{slash} {y}", "(slash) (y)"),
            ("${X}/@{1}", "$(X)_@(1)"),
            ("end.", "end_"),
            ("nul", "_nul"),
            ("Aux. ", "_Aux_"),
            ("", "unnamed"),
        ];
        for (name, written) in changed {
            assert_eq!(part_file_name(name), written);
            assert_eq!(part_file_name(written), written, "it stays the same");
        }
        for long in ["a".repeat(300), "a.".repeat(99), "nul.".to_owned() + &"a ".repeat(99)] {
            let written = part_file_name(&long);
            assert!(written.chars().count() <= MAX_CHARS && !written.ends_with(['.', ' ']), "{written}");
            assert_eq!(part_file_name(&written), written);
        }
    }

    #[test]
    fn names_that_differ_only_in_case_get_a_number() {
        let mut taken = Taken::default();
        let free = ["Power", "power", "Power", "power_2"].map(|name| taken.free(name.to_owned()));
        assert_eq!(free, ["Power", "power_2", "Power_3", "power_2_2"]);
    }
}
