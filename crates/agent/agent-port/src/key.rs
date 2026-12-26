use std::{fmt, hint::black_box, io};

const BYTES: usize = 32;

/// What a program has to know to come in: random bytes, written as hexadecimal digits.
#[derive(Clone)]
pub struct Key(String);

impl Key {
    pub fn random() -> io::Result<Self> {
        let mut bytes = [0; BYTES];
        getrandom::fill(&mut bytes)?;
        Ok(Self(bytes.iter().map(|byte| format!("{byte:02x}")).collect()))
    }

    /// Reads a key that was written down. Anything else, such as a shorter one, is none.
    pub fn parse(text: &str) -> Option<Self> {
        let is_key = text.len() == 2 * BYTES && text.bytes().all(|digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f'));
        is_key.then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Takes equally long wherever the two differ, so that nobody can find out the key digit by digit.
    pub(crate) fn is(&self, given: &[u8]) -> bool {
        let own = self.0.as_bytes();
        let differing = own.iter().zip(given).fold(0, |found, (own, given)| black_box(found | (own ^ given)));
        own.len() == given.len() && differing == 0
    }
}

/// Does not show the key, because this is what ends up in logs.
impl fmt::Debug for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Key(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_port_09_a_key_is_64_random_digits_and_nothing_else_is_one() {
        let (one, other) = (Key::random().unwrap(), Key::random().unwrap());
        assert_eq!(one.as_str().len(), 64);
        assert_ne!(one.as_str(), other.as_str());
        assert_eq!(Key::parse(one.as_str()).unwrap().as_str(), one.as_str());

        let cut = &one.as_str()[1..];
        let capitals = "A".repeat(64);
        let lines = format!("{cut}\n");
        for text in ["", cut, &capitals, &lines, &"é".repeat(32), &format!("{}0", one.as_str())] {
            assert!(Key::parse(text).is_none(), "{text}");
        }
    }

    #[test]
    fn t_port_09_only_the_same_digits_are_the_key() {
        let key = Key::parse(&"0f".repeat(32)).unwrap();
        assert!(key.is("0f".repeat(32).as_bytes()));
        let last_differs = format!("{}0e", "0f".repeat(31));
        for given in ["", "0f", &last_differs, &"0f".repeat(33), &"0F".repeat(32)] {
            assert!(!key.is(given.as_bytes()), "{given}");
        }
    }

    #[test]
    fn t_port_09_a_log_does_not_show_the_key() {
        let key = Key::random().unwrap();
        assert!(!format!("{key:?}").contains(&key.as_str()[..4]));
    }
}
