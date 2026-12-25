//! Names of nets as they stand in KiCad's files, for both directions.

use crate::escapes;

/// Begins the names that KiCad makes up for pins and pads that lead nowhere.
pub(crate) const UNCONNECTED: &str = "unconnected-(";
/// Tells a `/` that someone wrote into a name from one that KiCad puts between a sheet and a name on it.
const SLASH: &str = "{slash}";

/// The name that KiCad shows for what stands in a file. A `{slash}` is one after mark-up as well.
pub(crate) fn shown(written: &str) -> String {
    escapes::plain(&written.replace(SLASH, "/")).into_owned()
}

/// What stands in a file for a name, unless KiCad would show another one for it.
pub(crate) fn written(name: &str) -> String {
    name.replace('/', SLASH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_kicad_05_a_slash_in_a_name_stays_in_it() {
        for name in ["SDA", "I/O", "/SDA", "~{RD/WR}", "a_/b", "+3V3", "~{RESET}"] {
            assert_eq!(shown(&written(name)), name);
        }
        assert_eq!(shown("/Sheet/A{slash}B"), "/Sheet/A/B");
    }
}
