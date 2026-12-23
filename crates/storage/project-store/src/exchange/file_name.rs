//! Names that Windows would take for something other than a plain file of that name.

pub fn check(name: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("a name is empty");
    }
    if name.ends_with(['.', ' ']) {
        return Err("a name ends in a dot or a space");
    }
    // The colon also starts an alternate data stream.
    if name.chars().any(|character| character < ' ' || r#"<>:"/\|?*"#.contains(character)) {
        return Err("a name contains a character that is not allowed");
    }
    if is_device(name) {
        return Err("a name is reserved for a device");
    }
    Ok(())
}

/// Devices keep their meaning in every folder and with any extension.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim().to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") {
        return true;
    }
    let port = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"));
    let mut digits = port.unwrap_or_default().chars();
    matches!((digits.next(), digits.next()), (Some('0'..='9' | '¹' | '²' | '³'), None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_names_pass() {
        for name in ["a.step", ".hidden", "Gehäuse v2.stl", "console.step", "com10.dxf", "com.pdf", "nul_.step", "a b"]
        {
            assert_eq!(check(name), Ok(()), "{name}");
        }
    }

    #[test]
    fn t_store_06_names_with_a_special_meaning_are_refused() {
        let names = [
            "",
            ".",
            "..",
            "a.",
            "a ",
            "a.step.",
            "a.step ",
            "a:b",
            "a.step:x",
            "a.step::$DATA",
            "a\u{0}b",
            "a\nb",
            "a?",
            "a*",
            "a|b",
            "<a",
            "a>",
            "\"a\"",
            "a/b",
            "a\\b",
            "CON",
            "con",
            "NUL",
            "nul.step",
            "Aux.tar.gz",
            "PRN.pdf",
            "COM1",
            "com1.step",
            "LPT9.x",
            "COM0",
            "COM¹",
            "lpt³.dxf",
            "CONIN$",
            "conout$.txt",
            "nul .step",
        ];
        for name in names {
            assert!(check(name).is_err(), "{name:?}");
        }
    }
}
