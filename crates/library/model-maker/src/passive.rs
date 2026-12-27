//! Parts with two pins that are alike.

/// Instead of none, because no coil, fuse or closed switch comes without, and the simulator finds no solution when two
/// parts without any form a ring.
const LEAST_RESISTANCE: f64 = 1e-3;

/// What insulates in an open switch.
const OPEN_RESISTANCE: f64 = 1e12;

/// `losses` are its resistance and its inductance, 0 for what it does not have.
pub fn capacitor(capacitance: f64, losses: [f64; 2]) -> Vec<String> {
    let [resistance, inductance] = losses.map(|loss| (loss > 0.0).then_some(loss));
    in_a_row([('C', Some(capacitance)), ('R', resistance), ('L', inductance)])
}

pub fn inductor([inductance, resistance]: [f64; 2]) -> Vec<String> {
    in_a_row([('L', Some(inductance)), ('R', Some(at_least_some(resistance)))])
}

pub fn contact(resistance: f64) -> Vec<String> {
    in_a_row([('R', Some(at_least_some(resistance)))])
}

pub fn open() -> Vec<String> {
    in_a_row([('R', Some(OPEN_RESISTANCE))])
}

fn at_least_some(resistance: f64) -> f64 {
    if resistance > 0.0 { resistance } else { LEAST_RESISTANCE }
}

/// Those elements that are there, one behind the other from pin 1 to pin 2.
fn in_a_row<const N: usize>(elements: [(char, Option<f64>); N]) -> Vec<String> {
    let there: Vec<(char, f64)> = elements.into_iter().filter_map(|(letter, size)| Some((letter, size?))).collect();
    let net = |place: usize| match place {
        0 => "1".to_owned(),
        place if place == there.len() => "2".to_owned(),
        place => format!("inner{place}"),
    };
    let line = |(place, (letter, size)): (usize, &(char, f64))| {
        format!("{letter}1 {} {} {size:e}", net(place), net(place + 1))
    };
    there.iter().enumerate().map(line).collect()
}
