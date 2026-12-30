use std::collections::BTreeMap;

use allsmith_formula::{MAX_CHARS, MAX_NAME_CHARS, NameError, Problem, check_name, names, renamed, value};
use serde_json::Value;

/// The window's tests read the same list.
fn cases() -> Value {
    serde_json::from_str(include_str!("../cases.json")).unwrap()
}

fn numbers() -> BTreeMap<String, f64> {
    serde_json::from_value(cases()["numbers"].clone()).unwrap()
}

fn worked_out(formula: &str) -> Result<f64, allsmith_formula::FormulaError> {
    let numbers = numbers();
    value(formula, &|name| numbers.get(name).copied())
}

#[test]
fn t_formula_01_a_formula_gives_its_result() {
    let results = cases()["results"].as_array().unwrap().clone();
    assert!(results.len() > 30);
    for case in results {
        let (formula, expected) = (case[0].as_str().unwrap(), case[1].as_f64().unwrap());
        let result = worked_out(formula).unwrap_or_else(|error| panic!("{formula}: {error}"));
        assert!((result - expected).abs() <= 1e-9 * expected.abs().max(1.0), "{formula} gave {result}");
        assert!(result != 0.0 || result.is_sign_positive(), "{formula} gave -0");
    }
}

#[test]
fn t_formula_02_what_is_no_formula_is_refused_with_its_place() {
    for formula in cases()["refused"].as_array().unwrap() {
        let formula = formula.as_str().unwrap();
        let error = worked_out(formula).expect_err(formula);
        assert!(error.at <= formula.chars().count(), "{formula}: {error}");
    }
    for (formula, at, problem) in [
        ("2 +", 3, Problem::Unfinished),
        ("(1", 0, Problem::Unclosed),
        ("höhe + x", 7, Problem::UnknownNumber("x".into())),
        ("2 * 3 ft", 6, Problem::NoUnit("ft".into())),
        ("4 / 0", 2, Problem::DivisionByZero),
        ("1 + sqrt(-1)", 4, Problem::NoResult),
    ] {
        let error = worked_out(formula).unwrap_err();
        assert_eq!((error.at, error.problem), (at, problem), "{formula}");
    }

    let long = |count: usize| "1".repeat(count);
    assert_eq!(worked_out(&format!("0*{}", long(300))).unwrap(), 0.0);
    assert_eq!(worked_out(&format!("{}0", " ".repeat(MAX_CHARS - 1))).unwrap(), 0.0);
    assert_eq!(worked_out(&format!("{}0", " ".repeat(MAX_CHARS))).unwrap_err().problem, Problem::TooLong);

    let nested = |open: &str, close: &str, count: usize| format!("{}1{}", open.repeat(count), close.repeat(count));
    for (open, close) in [("(", ")"), ("abs(", ")"), ("-", ""), ("2^", "")] {
        if open != "2^" {
            assert!(worked_out(&nested(open, close, 50)).is_ok(), "{open}");
        }
        assert_eq!(worked_out(&nested(open, close, 51)).unwrap_err().problem, Problem::TooDeep, "{open}");
    }
}

#[test]
fn t_formula_03_a_name_changes_as_a_whole_and_nothing_else() {
    for (formula, expected) in [
        ("wall_2 + wall", "wall_2 + side"),
        (" wall*( wall ) ", " side*( side ) "),
        ("2 + höhe", "2 + höhe"),
        ("sidewall + Wall", "sidewall + Wall"),
        ("höhe - wall mm", "höhe - side mm"),
    ] {
        assert_eq!(renamed(formula, "wall", "side").unwrap(), expected);
    }
    assert_eq!(names("max(wall, höhe) * pi + 2 mm - wall").unwrap(), ["höhe", "wall"].into());

    let longest = "a".repeat(MAX_NAME_CHARS);
    for name in ["wall", "höhe", "M3_hole", "x", longest.as_str()] {
        assert_eq!(check_name(name), Ok(()), "{name}");
    }
    for name in ["", "2wall", "_x", "a b", "a-b", "x²", "wall\n"] {
        assert_eq!(check_name(name), Err(NameError::NotAName), "{name}");
    }
    for name in ["mm", "deg", "sin", "round", "pi"] {
        assert_eq!(check_name(name), Err(NameError::Reserved), "{name}");
    }
    assert_eq!(check_name(&"a".repeat(MAX_NAME_CHARS + 1)), Err(NameError::TooLong));
}
