//! The pairs in KiCad's field `Sim.Params`, such as `dc=0 ampl=1` or `type="B" model="v = 1"`.

/// The only words without a value.
const FLAGS: [&str; 3] = ["off", "thermal", "xpart"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Params {
    pub values: Vec<(String, String)>,
    pub flags: Vec<String>,
}

impl Params {
    /// None when the text is something else.
    pub fn read(text: &str) -> Option<Self> {
        let mut params = Self::default();
        let mut rest = text.trim_start();
        while !rest.is_empty() {
            let end = rest.find(|sign: char| !sign.is_ascii_alphanumeric() && sign != '_').unwrap_or(rest.len());
            let (name, behind) = rest.split_at(end);
            let is_whole = behind.starts_with(|sign: char| sign == '=' || sign.is_whitespace()) || behind.is_empty();
            if name.is_empty() || !is_whole {
                return None;
            }
            rest = behind.trim_start();
            if let Some(behind) = rest.strip_prefix('=') {
                let (value, left) = value_at(behind.trim_start())?;
                params.values.push((name.to_owned(), value));
                rest = left.trim_start();
            } else if FLAGS.iter().any(|flag| flag.eq_ignore_ascii_case(name)) {
                params.flags.push(name.to_lowercase());
            } else {
                return None;
            }
        }
        Some(params)
    }

    /// Large and small letters are the same. The last one counts.
    pub fn get(&self, name: &str) -> Option<&str> {
        let mut found = self.values.iter().rev().filter(|(known, _)| known.eq_ignore_ascii_case(name));
        found.next().map(|(_, value)| value.as_str())
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty() && self.flags.is_empty()
    }
}

/// The value that a text begins with, and what stands behind it.
fn value_at(text: &str) -> Option<(String, &str)> {
    let Some(quoted) = text.strip_prefix('"') else {
        let (value, behind) = text.split_at(text.find(char::is_whitespace).unwrap_or(text.len()));
        return (!value.is_empty()).then(|| (value.to_owned(), behind));
    };
    let mut value = String::new();
    let mut signs = quoted.char_indices();
    while let Some((at, sign)) = signs.next() {
        match sign {
            '"' => return Some((value, &quoted[at + 1..])),
            '\\' => match signs.next()?.1 {
                sign @ ('"' | '\\') => value.push(sign),
                sign => value.extend(['\\', sign]),
            },
            _ => value.push(sign),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_quotes_and_flags_are_read() {
        let params =
            Params::read(r#" dc=0 ampl = 1 Pwl="0 -1 10m 2" text="a \"b\" \\ \c" lib="" OFF "#).expect("pairs");
        let values = ["DC", "ampl", "pwl", "text", "lib", "off"].map(|name| params.get(name));
        let expected = [Some("0"), Some("1"), Some("0 -1 10m 2"), Some(r#"a "b" \ \c"#), Some(""), None];
        assert_eq!(values, expected);
        assert_eq!(params.flags, ["off"]);
        assert_eq!(Params::read("r=1 r=2").expect("pairs").get("R"), Some("2"));
        assert!(Params::read("  ").expect("nothing").is_empty());
    }

    #[test]
    fn other_texts_are_no_pairs() {
        for text in ["r='TIME > 350m ? 8 : 89'", "sin(0 1 1k)", "1k", "r=", "=1", "a=\"open", "on", "a.b=1"] {
            assert_eq!(Params::read(text), None, "{text}");
        }
    }
}
