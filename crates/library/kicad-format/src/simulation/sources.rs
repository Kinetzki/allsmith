//! What the sources give that are drawn in a schematic.

use allsmith_electronics_model::{Quantity, Signal};
use allsmith_model_reader::number as in_words;

use super::{
    notation::{number, written},
    params::Params,
};

/// Longer than any simulation. The simulator repeats a pulse at once when it is not told after which time.
pub const NEVER: f64 = 1e9;

/// Of the first calculation over time. KiCad's simulator takes them for times that a source does not say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Times {
    pub step: f64,
    pub duration: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    /// Otherwise it gives a voltage.
    pub is_current: bool,
    /// As long as nothing changes. When it is missing, the wave says it.
    level: Option<f64>,
    /// How large the small signal for a calculation over frequencies is, and its phase in degrees.
    pub small: Option<[f64; 2]>,
    wave: Option<Wave>,
}

#[derive(Debug, Clone, PartialEq)]
struct Wave {
    shape: Shape,
    /// In the order of the simulator. One that is missing has nothing in its place.
    values: Vec<Option<f64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Sine,
    Pulses,
    Exponential,
    Points,
}

impl Shape {
    /// In the simulator's language.
    fn word(self) -> &'static str {
        match self {
            Self::Sine => "SIN",
            Self::Pulses => "PULSE",
            Self::Exponential => "EXP",
            Self::Points => "PWL",
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        let all = [Self::Sine, Self::Pulses, Self::Exponential, Self::Points];
        let is_it = |shape: &Self| shape.word().eq_ignore_ascii_case(word);
        all.into_iter().find(is_it).or_else(|| word.eq_ignore_ascii_case("SINE").then_some(Self::Sine))
    }

    /// What KiCad calls its values.
    fn names(self) -> &'static [&'static str] {
        match self {
            Self::Sine => &["dc", "ampl", "f", "td", "theta", "phase"],
            Self::Pulses => &["y1", "y2", "td", "tr", "tf", "tw", "per", "np"],
            Self::Exponential => &["y1", "y2", "td1", "tau1", "td2", "tau2"],
            Self::Points => &[],
        }
    }
}

impl Drawn {
    /// `value` is that of the part, which says the level when nothing else does.
    pub fn from_params(is_current: bool, kind: &str, params: &Params, value: &str) -> Result<Self, String> {
        let given = |name: &str| {
            let read = |text: &str| number(text).ok_or_else(|| format!("`{name}={text}` is not a number"));
            params.get(name).map(read).transpose()
        };
        let mut source = Self { is_current, level: given("dc")?, small: None, wave: None };
        if let Some(size) = given("ac")?.filter(|size| *size != 0.0) {
            source.small = Some([size, given("ph")?.unwrap_or_default()]);
        }
        if matches!(kind, "" | "DC") {
            if source.level.is_none() {
                source.level = level(value).or(source.small.map(|_| 0.0));
            }
            return if source.level.is_some() { Ok(source) } else { Err(format!("`{value}` is not a number")) };
        }
        let shape = Shape::from_word(kind).ok_or_else(|| format!("sources of the kind {kind} are not supported"))?;
        let values = if shape == Shape::Points {
            let points = params.get("pwl").unwrap_or_default();
            let points = points.split(|sign: char| sign.is_whitespace() || sign == ',').filter(|text| !text.is_empty());
            let read = |text| number(text).map(Some).ok_or_else(|| format!("`{text}` is not a number"));
            points.map(read).collect::<Result<_, _>>()?
        } else {
            shape.names().iter().map(|name| given(name)).collect::<Result<_, _>>()?
        };
        source.wave = Some(Wave { shape, values });
        Ok(source)
    }

    /// As it stands in a line for the simulator, such as `DC 5 AC 1` or `SINE(0 1.5 1k)`. None when it is no source.
    pub fn from_text(is_current: bool, text: &str) -> Option<Self> {
        let words = text.split(|sign: char| sign.is_whitespace() || "(),=".contains(sign));
        let mut words = words.filter(|word| !word.is_empty()).peekable();
        let mut source = Self { is_current, level: None, small: None, wave: None };
        while let Some(word) = words.next() {
            let mut values = std::iter::from_fn(|| words.next_if(|word| in_words(word).is_some())).filter_map(in_words);
            if let Some(shape) = Shape::from_word(word).filter(|_| source.wave.is_none()) {
                let mut values: Vec<_> = values.map(Some).collect();
                if values.is_empty() {
                    return None;
                }
                if shape != Shape::Points {
                    // The simulator does not look at more. Other programs have a number of periods there.
                    values.truncate(shape.names().len());
                }
                source.wave = Some(Wave { shape, values });
            } else if word.eq_ignore_ascii_case("AC") {
                source.small = Some([values.next().unwrap_or(1.0), values.next().unwrap_or_default()]);
            } else {
                let level = if word.eq_ignore_ascii_case("DC") { values.next() } else { level(word) };
                if level.is_none() || source.level.is_some() || values.next().is_some() {
                    return None;
                }
                source.level = level;
                // `5 V`
                words.next_if(|word| is_unit(word));
            }
        }
        source.small = source.small.filter(|[size, _]| *size != 0.0);
        let says_something = source.level.is_some() || source.wave.is_some() || source.small.is_some();
        says_something.then_some(source)
    }

    /// The same in a test setup. None when nothing there is the same.
    pub fn signal(&self, times: Option<Times>) -> Option<Signal> {
        let quantity = |value: f64| Quantity::try_from(value).ok();
        let Some(Wave { shape, values }) = &self.wave else {
            return Some(Signal::Constant { value: quantity(self.level.unwrap_or_default())? });
        };
        let (begins_with, signal) = match shape {
            Shape::Sine => sine(filled(values), times)?,
            Shape::Pulses => pulses(filled(values), times)?,
            Shape::Exponential => return None,
            Shape::Points => points(values)?,
        };
        self.level.is_none_or(|level| level == begins_with).then_some(signal)
    }

    /// What it gives at rest, for a calculation in which something else stands in its place.
    pub fn at_rest(&self) -> f64 {
        let first = || match &self.wave {
            Some(Wave { shape: Shape::Points, values }) => values.get(1).copied().flatten(),
            Some(Wave { values, .. }) => values.first().copied().flatten(),
            None => None,
        };
        self.level.or_else(first).unwrap_or_default()
    }

    /// For a line of the simulator, behind the nets.
    pub fn text(&self) -> String {
        let level = self.level.map(|level| format!("DC {}", written(level)));
        let wave = self.wave.as_ref().map(|Wave { shape, values }| {
            let mut values: Vec<f64> = values.iter().map(|value| value.unwrap_or_default()).collect();
            if *shape == Shape::Pulses && values.get(6).is_none_or(|period| *period == 0.0) {
                values.resize(7, 0.0);
                values[6] = NEVER;
            }
            let values: Vec<String> = values.into_iter().map(written).collect();
            format!("{}({})", shape.word(), values.join(" "))
        });
        level.into_iter().chain(wave).collect::<Vec<_>>().join(" ")
    }
}

/// A number, and maybe its unit.
fn level(text: &str) -> Option<f64> {
    let mut words = text.split_whitespace();
    let number = in_words(words.next()?)?;
    words.all(is_unit).then_some(number)
}

fn is_unit(word: &str) -> bool {
    ["V", "A", "VDC"].iter().any(|unit| unit.eq_ignore_ascii_case(word))
}

/// KiCad puts zeros in the place of what is missing.
fn filled<const COUNT: usize>(values: &[Option<f64>]) -> [f64; COUNT] {
    std::array::from_fn(|index| values.get(index).copied().flatten().unwrap_or_default())
}

/// Also says what each begins with.
fn sine(
    [offset, amplitude, frequency, delay, damping, phase]: [f64; 6],
    times: Option<Times>,
) -> Option<(f64, Signal)> {
    if [delay, damping, phase].iter().any(|value| *value != 0.0) {
        return None;
    }
    let frequency = if frequency == 0.0 { 1.0 / times?.duration } else { frequency };
    let [middle, amplitude, frequency] = quantities([offset, amplitude, frequency])?;
    (frequency > Quantity::ZERO).then_some((offset, Signal::Sine { offset: middle, amplitude, frequency }))
}

fn pulses(values: [f64; 8], times: Option<Times>) -> Option<(f64, Signal)> {
    let [first, second, delay, rise, fall, width, period, count] = values;
    let lasts = |until: f64| until >= times.map_or(NEVER, |times| times.duration);
    let edge = |time: f64| if time == 0.0 { times.map_or(0.0, |times| times.step) } else { time };
    let (rise, fall) = (edge(rise), edge(fall));
    let is_backwards = [delay, rise, fall, width, period].iter().any(|time| *time < 0.0);
    let stays = width == 0.0 || lasts(delay + rise + width);
    let is_single = stays || period == 0.0 || count == 1.0 || lasts(delay + period);
    let fits = is_single || count == 0.0 && rise + width + fall < period;
    if is_backwards || !fits {
        return None;
    }
    let [low, high, delay, rise, fall, width, period] = quantities([first, second, delay, rise, fall, width, period])?;
    let given = |time: Quantity, is_wanted: bool| Some(time).filter(|time| is_wanted && *time > Quantity::ZERO);
    let (rise, fall) = (given(rise, true), given(fall, !stays));
    let (width, period) = (given(width, !stays), given(period, !is_single));
    Some((first, Signal::Pulses { low, high, delay, rise, fall, width, period }))
}

fn points(values: &[Option<f64>]) -> Option<(f64, Signal)> {
    let (pairs, rest) = values.as_chunks::<2>();
    let points: Vec<[Quantity; 2]> = pairs.iter().map(|pair| quantities(filled(pair))).collect::<Option<_>>()?;
    let rises = points.windows(2).all(|pair| pair[0][0] < pair[1][0]);
    let [begins_at, begins_with] = points.first()?.map(Quantity::get);
    let fits = rest.is_empty() && rises && begins_at >= 0.0;
    fits.then_some((begins_with, Signal::Points { points }))
}

fn quantities<const COUNT: usize>(values: [f64; COUNT]) -> Option<[Quantity; COUNT]> {
    let all: Vec<Quantity> = values.into_iter().map(|value| Quantity::try_from(value).ok()).collect::<Option<_>>()?;
    all.try_into().ok()
}
