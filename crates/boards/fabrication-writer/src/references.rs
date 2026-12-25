/// Sorts references as people read them, `R2` before `R10`.
pub fn reading_order(reference: &str) -> impl Ord + use<> {
    let mut parts = Vec::new();
    let mut rest = reference;
    while !rest.is_empty() {
        let (letters, after) = rest.split_at(rest.find(|letter: char| letter.is_ascii_digit()).unwrap_or(rest.len()));
        let (digits, next) = after.split_at(after.find(|letter: char| !letter.is_ascii_digit()).unwrap_or(after.len()));
        let digits = digits.trim_start_matches('0');
        // Of two numbers the longer one is larger, whatever its size.
        parts.push((letters.to_lowercase(), digits.len(), digits.to_owned()));
        rest = next;
    }
    (parts, reference.to_owned())
}
