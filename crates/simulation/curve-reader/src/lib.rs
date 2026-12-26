//! Reads what the simulator found out. Nothing in it is taken on trust.

mod header;
mod trouble;

use std::collections::BTreeMap;

use allsmith_electronics_model::NetName;
use allsmith_simulation_state::{Axis, Curves, Named, Names, Values};
use thiserror::Error;

use crate::header::{Header, Plot};

const NUMBER: usize = size_of::<f64>();

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ReadError {
    #[error("the simulator found no solution{}", trouble::describe(places, *time))]
    NoSolution {
        /// Nets, components, sources and the like where it gave up.
        places: Vec<String>,
        /// In seconds, when it is a matter of time.
        time: Option<f64>,
    },
    #[error("the simulator's result cannot be used: {reason}")]
    Damaged { reason: &'static str },
}

/// `result` is a file in the simulator's binary format. `names` lists the nets and pins that have to be in it.
pub fn read(result: &[u8], log: &str, names: &Names) -> Result<Curves, ReadError> {
    if let Some(error) = no_solution(log, names) {
        return Err(error);
    }
    let (header, numbers) = Header::read(result)?;
    if header.points == 0 {
        return Err(ReadError::NoSolution { places: Vec::new(), time: None });
    }
    let columns = Columns::new(&header, numbers)?;
    let first_curve = usize::from(header.plot != Plot::AtRest);
    let axis = match header.plot {
        Plot::AtRest => Axis::AtRest,
        Plot::OverTime => Axis::Time(columns.axis()?),
        Plot::OverFrequency => Axis::Frequency(columns.axis()?),
    };
    let mut nets = BTreeMap::new();
    let mut currents = BTreeMap::new();
    for (index, variable) in header.variables.iter().enumerate().skip(first_curve) {
        match recorded(variable, names).ok_or(damaged("it has a curve that nobody asked for"))? {
            Recorded::Voltage(net) => nets.insert(net.clone(), columns.values(index)?),
            Recorded::Current(pin) => currents.insert(pin.to_owned(), columns.values(index)?),
        };
    }
    if nets.len() != names.nets.len() || currents.len() != names.pins.len() {
        return Err(damaged("curves are missing"));
    }
    Ok(Curves { axis, nets, currents })
}

/// Whether the simulator gave up, which it says only in its log. It can do so and still leave numbers.
pub fn no_solution(log: &str, names: &Names) -> Option<ReadError> {
    trouble::find(log, names).map(|(places, time)| ReadError::NoSolution { places, time })
}

fn damaged(reason: &'static str) -> ReadError {
    ReadError::Damaged { reason }
}

enum Recorded<'a> {
    Voltage(&'a NetName),
    Current(&'a str),
}

/// The voltage of a net is called `v(n1)`, the current into a pin `i(vp1)`.
fn recorded<'a>(variable: &str, names: &'a Names) -> Option<Recorded<'a>> {
    let (kind, name) = variable.strip_suffix(')')?.split_once('(')?;
    match (kind, names.find(name)?) {
        ("v", Named::Net(net)) => Some(Recorded::Voltage(net)),
        ("i", Named::Pin(pin)) => Some(Recorded::Current(pin)),
        _ => None,
    }
}

/// The numbers of a result. For each point, they stand one variable after the other.
struct Columns<'a> {
    numbers: &'a [u8],
    /// Of a point.
    bytes: usize,
    is_complex: bool,
}

impl<'a> Columns<'a> {
    /// Makes sure that there are as many numbers as the header promises, before anything is reserved for them.
    fn new(header: &Header, numbers: &'a [u8]) -> Result<Self, ReadError> {
        let is_complex = header.plot == Plot::OverFrequency;
        let bytes = header.variables.len() * NUMBER * if is_complex { 2 } else { 1 };
        if bytes.checked_mul(header.points) != Some(numbers.len()) {
            return Err(damaged("it does not have as many numbers as it says"));
        }
        Ok(Self { numbers, bytes, is_complex })
    }

    fn values(&self, variable: usize) -> Result<Values, ReadError> {
        if self.is_complex {
            let points = self.numbers.chunks_exact(self.bytes);
            let pairs = points.map(|point| Ok([number(point, 2 * variable)?, number(point, 2 * variable + 1)?]));
            pairs.collect::<Result<_, _>>().map(Values::Complex)
        } else {
            self.real(variable).map(Values::Real)
        }
    }

    /// It is the first variable. Over frequency it has an imaginary part without meaning.
    fn axis(&self) -> Result<Vec<f64>, ReadError> {
        let points = self.real(0)?;
        if points.is_sorted() { Ok(points) } else { Err(damaged("its points are out of order")) }
    }

    fn real(&self, column: usize) -> Result<Vec<f64>, ReadError> {
        self.numbers.chunks_exact(self.bytes).map(|point| number(point, column)).collect()
    }
}

fn number(point: &[u8], index: usize) -> Result<f64, ReadError> {
    let bytes = point[index * NUMBER..][..NUMBER].try_into().expect("a number has 8 bytes");
    let number = f64::from_le_bytes(bytes);
    if number.is_finite() { Ok(number) } else { Err(damaged("it has a number without an end")) }
}
