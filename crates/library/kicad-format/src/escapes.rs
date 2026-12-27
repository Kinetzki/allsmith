//! Characters that KiCad writes in another way than people read them, for both directions.

mod named;
mod quotes;
mod variables;

pub(crate) use named::{item_name, plain, protected, trimmed, with_named_ends, written_item_name};
pub(crate) use quotes::{quoted, without_backslashes};
pub(crate) use variables::{GUARD, Stretch, has_guarded, has_variables, stretches, unguarded};

/// What has to stand in a file so that KiCad shows just this text. Of the variables in it, only `known` ones stay some.
pub(crate) fn written(text: &str, known: &[&str]) -> String {
    protected(&variables::guarded(text, known)).into_owned()
}

/// The same for a field that every symbol and every sheet has, of which KiCad cuts off the blanks at the ends.
pub(crate) fn written_field(text: &str) -> String {
    with_named_ends(&written(text, &[])).into_owned()
}

/// The same for a field that tells KiCad something. Variables stay what they are there, such as the name of a folder.
pub(crate) fn written_setting(text: &str) -> String {
    with_named_ends(&protected(text)).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text that KiCad shows for what stands in a file, with the variables in it left as they are.
    fn shown(written: &str) -> String {
        unguarded(&plain(written))
    }

    #[test]
    fn t_kicad_05_every_text_is_read_as_it_was_written() {
        let texts = [
            "",
            "10k",
            "a \"b\" \\ c\nd\re\tf",
            "{slash} {brace} {{lt}} {quote",
            "~{RESET} _{slash} ${slash} ^{dollar}",
            "${VALUE} and ${x{y}z} and \\${a} and ${open",
            "@{1 + 1} $ { } @ \\ ${}",
            "\\",
            "${a}${b}\\",
            "東京 \u{202e} \u{1f600}",
        ];
        for text in texts {
            let file = quoted(&written(text, &[]));
            let inside = file.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).unwrap();
            assert!(!inside.contains(['\n', '\r']), "{file}");
            assert_eq!(shown(&without_backslashes(inside)), text, "{file}");
            assert_eq!(item_name(&written_item_name(text)), text.replace(['\n', '\r'], ""), "{text}");
        }
    }

    #[test]
    fn t_kicad_05_blanks_at_the_ends_of_a_text_stay_where_kicad_cuts_them_off() {
        for text in ["", " ", "  ", "\t10k ", " a  b\n", "10k", "\u{a0}10k\u{a0}"] {
            assert_eq!(shown(trimmed(&with_named_ends(&written(text, &[])))), text, "{text:?}");
        }
    }

    #[test]
    fn variables_that_are_meant_stay_variables() {
        assert_eq!(written("${VALUE} of ${OTHER}", &["${VALUE}"]), "${VALUE} of \\${OTHER}");
        assert_eq!(written("a \\\\${VALUE}", &["${VALUE}"]), "a ${VALUE}");
    }
}
