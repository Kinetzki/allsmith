//! Numbers as KiCad writes them in the fields about a simulation, and as its simulator takes them.

const SIZES: [(char, i32); 13] = [
    ('a', -18),
    ('f', -15),
    ('p', -12),
    ('n', -9),
    ('u', -6),
    ('m', -3),
    ('k', 3),
    ('K', 3),
    ('M', 6),
    ('G', 9),
    ('T', 12),
    ('P', 15),
    ('E', 18),
];

/// With a letter of the SI for its size, so that `M` is a million. None when there is anything else in the text.
fn si(text: &str) -> Option<f64> {
    let sized = SIZES.iter().find_map(|(letter, power)| Some((text.strip_suffix(*letter)?, *power)));
    let (number, size) = sized.unwrap_or((text, 0));
    let (digits, power) = number.split_once(['e', 'E']).unwrap_or((number, "0"));
    let is_plain = digits.chars().all(|sign| sign.is_ascii_digit() || "+-.".contains(sign));
    let power = power.parse::<i32>().ok()?.checked_add(size)?;
    let number: f64 = format!("{digits}e{power}").parse().ok()?;
    (is_plain && number.is_finite()).then_some(number)
}

/// Of a field. What is no number of the SI goes to the simulator as it stands, which reads `100ns` as well.
pub fn number(text: &str) -> Option<f64> {
    si(text).or_else(|| allsmith_model_reader::number(text))
}

/// What KiCad gives to the simulator for the text of a field.
pub fn in_spice(text: &str) -> String {
    si(text).map_or_else(|| text.to_owned(), written)
}

/// So that KiCad and the simulator read the same.
pub fn written(number: f64) -> String {
    let is_short = number == 0.0 || (1e-3..1e6).contains(&number.abs());
    if is_short { number.to_string() } else { format!("{number:e}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_say_the_size_as_in_the_si() {
        let cases = [
            ("5", Some(5.0)),
            ("-0.6", Some(-0.6)),
            (".5", Some(0.5)),
            ("1M", Some(1e6)),
            ("1m", Some(1e-3)),
            ("100n", Some(1e-7)),
            ("317k", Some(317e3)),
            ("1.5e-3", Some(1.5e-3)),
            ("2e3k", Some(2e6)),
            ("1E", Some(1e18)),
            ("100ns", Some(1e-7)),
            ("1Meg", Some(1e6)),
            ("", None),
            ("k", None),
            ("inf", None),
            ("1e999", None),
            ("{2*5}", None),
            ("1 2", None),
        ];
        for (text, value) in cases {
            assert_eq!(number(text), value, "{text}");
        }
    }

    #[test]
    fn only_a_whole_number_is_rewritten_for_the_simulator() {
        let cases = [("1M", "1e6"), ("1m", "0.001"), ("50n", "5e-8"), ("0", "0"), ("{1M+1}", "{1M+1}"), ("on", "on")];
        for (text, made) in cases {
            assert_eq!(in_spice(text), made, "{text}");
        }
    }

    #[test]
    fn a_written_number_reads_the_same_everywhere() {
        for value in [0.0, -1.2, 1e-3, 999_999.5, 1e6, 1.5e-12, 0.1 + 0.2, -3.3e17, f64::MAX] {
            let text = written(value);
            assert_eq!((si(&text), allsmith_model_reader::number(&text)), (Some(value), Some(value)), "{text}");
        }
    }
}
