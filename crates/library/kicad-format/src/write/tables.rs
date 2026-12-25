//! The tables that tell KiCad where a project has its own libraries.

use super::{grid::Grid, list::Lists};

/// Of the format, not of the project.
const TABLE_VERSION: u32 = 7;

/// `sym-lib-table`, with one library beside it in the folder.
pub(super) fn symbols(project: &str) -> String {
    table("sym_lib_table", project, "kicad_sym")
}

/// `fp-lib-table`
pub(super) fn footprints(project: &str) -> String {
    table("fp_lib_table", project, "pretty")
}

/// The path starts with KiCad's name for the folder of the project, so that it can be moved.
fn table(name: &'static str, project: &str, ending: &str) -> String {
    let write = |lists: &mut Lists| {
        lists.list("version", |lists| lists.count(TABLE_VERSION));
        lists.entry("lib", |lists| {
            lists.named("name", project);
            lists.named("type", "KiCad");
            lists.named("uri", &format!("${{KIPRJMOD}}/{project}.{ending}"));
            lists.named("options", "");
            lists.named("descr", "");
        });
    };
    Lists::write(name, name, Grid::FOOTPRINT, write).0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_kicad_05_a_table_looks_as_kicad_writes_it() {
        let expected = "(fp_lib_table\n\t(version 7)\n\t(lib (name \"Blinker\") (type \"KiCad\") \
                        (uri \"${KIPRJMOD}/Blinker.pretty\") (options \"\") (descr \"\"))\n)\n";
        assert_eq!(footprints("Blinker"), expected);
    }
}
