//! Why something in a file cannot be used.

/// The statement can belong to another part, or to a model or value that the part needs.
#[derive(Debug, Clone)]
pub struct Trouble {
    pub statement: usize,
    pub reason: String,
    pub part: usize,
}

pub enum Problem {
    /// In the statement that is being read.
    Here(String),
    /// In one that it needs.
    There(Trouble),
}

impl Problem {
    pub fn at(self, statement: usize, part: usize) -> Trouble {
        match self {
            Self::Here(reason) => Trouble { statement, reason, part },
            Self::There(trouble) => trouble,
        }
    }
}

impl From<String> for Problem {
    fn from(reason: String) -> Self {
        Self::Here(reason)
    }
}

impl From<&str> for Problem {
    fn from(reason: &str) -> Self {
        Self::Here(reason.to_owned())
    }
}
