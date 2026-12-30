/// A length in millimetres, with the formula that it follows if it does.
#[derive(Debug, Clone, PartialEq)]
pub struct Size {
    pub value: f64,
    pub formula: Option<String>,
}

impl From<f64> for Size {
    fn from(value: f64) -> Self {
        Self { value, formula: None }
    }
}
