/// What the field `Tolerance` of a component says in percent, such as `5%` or `±5 %` (A317). None when it could mean
/// something else: `5` alone might be 5 Ω.
pub fn percent(text: &str) -> Option<f64> {
    let text = text.trim();
    if text == "0" {
        return Some(0.0);
    }
    let number = text.strip_suffix('%')?.trim_end();
    let number = ["±", "+/-", "+-"].iter().find_map(|sign| number.strip_prefix(sign)).unwrap_or(number).trim_start();
    let is_plain = number.chars().all(|letter| letter.is_ascii_digit() || letter == '.');
    number.parse::<f64>().ok().filter(|percent| is_plain && *percent < 100.0)
}

#[cfg(test)]
mod tests {
    use super::percent;

    #[test]
    fn t_plan_06_the_field_is_read_only_when_it_can_mean_nothing_else() {
        for (text, expected) in
            [("5%", 5.0), ("5 %", 5.0), (" ±0.1 % ", 0.1), ("+/-20%", 20.0), ("+- 1%", 1.0), ("0", 0.0), ("0%", 0.0)]
        {
            assert_eq!(percent(text), Some(expected), "{text}");
        }
        for text in ["5", "J", "0,5%", "5%%", "-5%", "1e1%", "inf%", "nan%", "100%", "%", "", "+80/-20%", "5 Ω"] {
            assert_eq!(percent(text), None, "{text}");
        }
    }
}
