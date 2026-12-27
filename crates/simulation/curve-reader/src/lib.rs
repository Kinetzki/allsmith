//! Reads what the simulator found out. Nothing in it is taken on trust.

mod header;
mod trouble;

use std::collections::BTreeMap;

use allsmith_electronics_model::NetName;
use allsmith_simulation_state::{Axis, Curves, Named, Names, Values, Voltages};
use thiserror::Error;

use crate::header::{Header, Plot};
pub use crate::trouble::falling_table;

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

/// `result` is a file in the simulator's binary format. `names` lists the nets and pins that have to be in it, and
/// nothing else may be there.
pub fn read(result: &[u8], log: &str, names: &Names) -> Result<Curves, ReadError> {
    let table = Table::open(result, log, names)?;
    if table.variables().any(|(_, variable)| recorded(variable, names).is_none()) {
        return Err(damaged("it has a curve that nobody asked for"));
    }
    table.curves(names)
}

/// For a simulation that has recorded everything. Also returns where it has ended.
pub fn read_with_end(result: &[u8], log: &str, names: &Names) -> Result<(Curves, Voltages), ReadError> {
    let table = Table::open(result, log, names)?;
    Ok((table.curves(names)?, table.end()?))
}

/// Why there is no result, if the log says so.
pub fn no_solution(log: &str, names: &Names) -> Option<ReadError> {
    trouble::find(log, names, false).map(|(places, time)| ReadError::NoSolution { places, time })
}

fn damaged(reason: &'static str) -> ReadError {
    ReadError::Damaged { reason }
}

struct Table<'a> {
    header: Header<'a>,
    columns: Columns<'a>,
}

impl<'a> Table<'a> {
    fn open(result: &'a [u8], log: &str, names: &Names) -> Result<Self, ReadError> {
        // The simulator can give up and still leave numbers.
        if let Some((places, time)) = trouble::find(log, names, true) {
            return Err(ReadError::NoSolution { places, time });
        }
        let (header, numbers) = Header::read(result)?;
        if header.points == 0 {
            return Err(no_solution(log, names).unwrap_or(ReadError::NoSolution { places: Vec::new(), time: None }));
        }
        let columns = Columns::new(&header, numbers)?;
        Ok(Self { header, columns })
    }

    /// Without the axis. Each with its place.
    fn variables(&self) -> impl Iterator<Item = (usize, &'a str)> {
        self.header.variables.iter().copied().enumerate().skip(usize::from(self.header.plot != Plot::AtRest))
    }

    fn curves(&self, names: &Names) -> Result<Curves, ReadError> {
        let axis = match self.header.plot {
            Plot::AtRest => Axis::AtRest,
            Plot::OverTime => Axis::Time(self.columns.axis()?),
            Plot::OverFrequency => Axis::Frequency(self.columns.axis()?),
        };
        let mut nets = BTreeMap::new();
        let mut currents = BTreeMap::new();
        for (index, variable) in self.variables() {
            match recorded(variable, names) {
                Some(Recorded::Voltage(net)) => drop(nets.insert(net.clone(), self.columns.values(index)?)),
                Some(Recorded::Current(pin)) => drop(currents.insert(pin.to_owned(), self.columns.values(index)?)),
                None => {}
            }
        }
        if nets.len() != names.nets.len() || currents.len() != names.pins.len() {
            return Err(damaged("curves are missing"));
        }
        Ok(Curves { axis, nets, currents })
    }

    fn end(&self) -> Result<Voltages, ReadError> {
        let voltages =
            self.variables().filter_map(|(index, name)| Some((index, name.strip_prefix("v(")?.strip_suffix(')')?)));
        voltages
            .map(|(index, name)| Ok((name.to_owned(), self.columns.last(index)?)))
            .collect::<Result<_, _>>()
            .map(Voltages)
    }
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

    fn last(&self, variable: usize) -> Result<f64, ReadError> {
        let column = if self.is_complex { 2 * variable } else { variable };
        number(&self.numbers[self.numbers.len() - self.bytes..], column)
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
