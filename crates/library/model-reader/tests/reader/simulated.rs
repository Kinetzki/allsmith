//! What the real simulator makes of the text.

use std::{fmt::Write as _, time::Duration};

use allsmith_model_reader::with_own_names;
use allsmith_simulator_client::{Run, Simulator, SimulatorProgram, Stop};

use crate::{read_file, refusal};

/// The lines of a model, and the voltages that its pins get. The first pin gets none, and its voltage is the result.
pub struct Tried {
    lines: Vec<String>,
    volts: Vec<f64>,
}

impl Tried {
    /// The first part, as it stands in the file.
    fn untouched(file: &str, volts: &[f64]) -> Self {
        Self { lines: file.lines().map(str::to_owned).collect(), volts: volts.to_vec() }
    }

    pub fn read(file: &str, volts: &[f64]) -> Self {
        let mut found = read_file(file);
        assert_eq!(found.refused, [], "{file}");
        Self { lines: found.models.remove(0).lines, volts: volts.to_vec() }
    }
}

/// All in one circuit, each in a part of its own (F48).
fn circuit(tried: &[Tried]) -> String {
    let mut circuit = "* allsmith\n".to_owned();
    for (index, Tried { lines, volts }) in tried.iter().enumerate() {
        let mark = format!("_w{index}");
        let lines = with_own_names(lines, &mark);
        let entry = lines[0].split(' ').nth(1).unwrap();
        let pins: String = (1..=volts.len()).map(|pin| format!(" p{pin}")).collect();
        let nets: String = (1..=volts.len()).map(|pin| format!(" n{index}_{pin}")).collect();
        writeln!(circuit, "x{index} o{index}{nets} w{index}\nr{index} o{index} 0 1e9").unwrap();
        for (pin, volts) in volts.iter().enumerate() {
            writeln!(circuit, "v{index}_{pin} n{index}_{} 0 dc {volts:e}", pin + 1).unwrap();
        }
        let text = lines.join("\n");
        writeln!(circuit, ".subckt w{index} p0{pins}\nx1 p0{pins} {entry}\n{text}\n.ends w{index}").unwrap();
        writeln!(circuit, ".save v(o{index})").unwrap();
    }
    circuit + ".op\n.end\n"
}

fn run(circuit: &str) -> Run {
    let simulator = SimulatorProgram::beside_current_exe().unwrap();
    simulator.run(circuit, Duration::from_secs(60), &Stop::default()).unwrap()
}

pub fn simulated(tried: &[Tried]) -> Vec<f64> {
    let circuit = circuit(tried);
    let run = run(&circuit);
    let result = run.result.unwrap_or_else(|| panic!("{}\n{circuit}", run.log));
    let count = tried.len();
    let header = String::from_utf8_lossy(&result);
    let (_, variables) = header.split_once("Variables:\n").unwrap();
    let names: Vec<&str> = variables.lines().map_while(|line| line.split_whitespace().nth(1)).take(count).collect();
    let numbers = result[result.len() - 8 * count..].as_chunks().0.iter().copied().map(f64::from_le_bytes);
    let values: Vec<(&str, f64)> = names.into_iter().zip(numbers).collect();
    let value = |index| values.iter().find(|(name, _)| *name == format!("v(o{index})")).unwrap().1;
    (0..count).map(value).collect()
}

fn part(lines: &str) -> String {
    format!(".subckt m a b x\n{lines}\n.ends m")
}

pub fn is_close(found: f64, expected: f64) -> bool {
    (found - expected).abs() <= 1e-4 * expected.abs() + 1e-12
}

/// It becomes a straight line above 14 when nobody writes it in another way.
#[test]
fn t_reader_09_exp_has_the_calculated_value() {
    let ways = [
        "E1 a b VALUE={exp(V(x))}",
        "E1 a b VALUE={grow(V(x))}\n.func grow(q) {exp(q)}",
        "E1 a b VALUE={EXP(ln(EXP(V(x)/2)*Exp(V(x)/2)))}",
        "E1 a b VALUE={exp(V(x)/2)**2}",
        "B1 a b V=exp(V(x)-1)*exp(1)",
    ];
    let inputs = [1.0, 14.0, 15.0, 40.0, 80.0];
    let cases: Vec<(&str, f64)> = ways.into_iter().flat_map(|way| inputs.map(|input| (way, input))).collect();
    let tried: Vec<Tried> = cases.iter().map(|(way, input)| Tried::read(&part(way), &[0.0, *input])).collect();
    for ((way, input), found) in cases.into_iter().zip(simulated(&tried)) {
        assert!(is_close(found, input.exp()), "{way} at {input}: {found} instead of {}", input.exp());
    }
}

/// Transistors conduct like that, and a straight line for `exp` would let them conduct far too little.
#[test]
fn t_reader_09_the_logarithm_of_exp_has_the_calculated_value() {
    let logarithm = |number: f64, exponent: f64| (number + exponent.exp()).ln();
    let ways: [(&str, &dyn Fn(f64) -> f64); 6] = [
        ("E1 a b VALUE={log(1.0+exp(V(x)))}", &|x| logarithm(1.0, x)),
        ("E1 a b VALUE={LN(EXP(1.7*(V(x)-26))+k)}\n.param k=3", &|x| logarithm(3.0, 1.7 * (x - 26.0))),
        ("B1 a b V=soft(-V(x))\n.func soft(q) {log(1+exp(q))}", &|x| logarithm(1.0, -x)),
        ("E1 a b VALUE={2*log(0.5+exp(-V(x)+3))**2}", &|x| 2.0 * logarithm(0.5, 3.0 - x).powi(2)),
        ("E1 a b VALUE={log(1+exp(V(x)>3))}", &|x| logarithm(1.0, f64::from(x > 3.0))),
        ("E1 a b VALUE={1+k}\n.param k={log(1+exp(300))}", &|_| 301.0),
    ];
    let inputs = [-400.0, -3.0, 0.0, 5.0, 26.5, 400.0];
    let cases: Vec<_> = ways.iter().flat_map(|(way, right)| inputs.map(|input| (*way, input, right(input)))).collect();
    let tried: Vec<Tried> = cases.iter().map(|(way, input, _)| Tried::read(&part(way), &[0.0, *input])).collect();
    for ((way, input, right), found) in cases.into_iter().zip(simulated(&tried)) {
        assert!(is_close(found, right), "{way} at {input}: {found} instead of {right}");
    }
}

/// Spellings that the simulator alone gets wrong without a word: the file, the voltage of `x`, the right value, and what
/// the simulator says.
const MISTAKEN: [(&str, f64, f64, f64); 14] = [
    ("E1 a b VALUE={PWR(V(x),3)}", -2.0, 8.0, -8.0),
    ("E1 a b VALUE={PWRS(V(x),3)}", -2.0, -8.0, 8.0),
    ("V1 a b 10A", 0.0, 10.0, 1e-17),
    ("V1 a b {1mil}", 0.0, 25.4e-6, 1e-3),
    ("E1 a b VALUE={TABLE(V(x),0,0,1,1)}", 2.0, 1.0, 2.0),
    ("E1 a b VALUE={e*V(x)}\n.param e=5", 2.0, 10.0, 2.0 * std::f64::consts::E),
    ("E1 a b VALUE={(V(x)>1)^(V(x)>2)}", 3.0, 0.0, 1.0),
    ("E1 a b VALUE={exp(V(x))/1e6}", 15.0, 3.269017, 2.405209),
    ("I1 b a 1\nS1 a b x 0 S\n.model S VSWITCH(RON=1e4 ROFF=1 VON=1 VOFF=0)", 0.5, 100.0, 1e4),
    ("E1 a b x 0 {k}\n.param gnd=5 k={max(gnd,1)}", 2.0, 10.0, 2.0),
    ("I1 b a 1m\nR1 a b RR 1k\n.model RR R(R=2)", 0.0, 2.0, 1.0),
    ("V1 a b SFFM(2 1 1k 1 100)", 0.0, 2.0, 0.0),
    ("E1 a b TABLE {V(x)} = (2,2) (1,1) (0,0)", 1.0, 1.0, 2.0),
    ("E1 a b VALUE={g(V(x))}\n.param k=10\n.func f(q) {k*q}\n.func g(k) {f(k)}", 5.0, 50.0, 25.0),
];

/// How many of them the reader puts right. It refuses the others.
const PUT_RIGHT: usize = 10;

/// A part that uses a value of the file, called by one that has another value of the same name.
const CALLER: &str = "\
.subckt m a b x
.param k=3
X1 a b x HELP
R1 x b {k}
.ends m
.param k=5
.subckt HELP a b x
E1 a b VALUE={k*V(x)}
.ends HELP";

/// When this fails with a newer simulator, the reader may no longer need its own way for that.
#[test]
fn t_reader_12_the_simulator_alone_still_gets_these_wrong() {
    let mut tried: Vec<Tried> =
        MISTAKEN.iter().map(|(lines, input, ..)| Tried::untouched(&part(lines), &[0.0, *input])).collect();
    tried.push(Tried::untouched(CALLER, &[0.0, 2.0]));
    let expected = MISTAKEN.iter().map(|(lines, _, _, wrong)| (*lines, *wrong)).chain([(CALLER, 6.0)]);
    for ((lines, wrong), found) in expected.zip(simulated(&tried)) {
        assert!(is_close(found, wrong), "{lines}\n{found} instead of {wrong}");
    }
}

#[test]
fn t_reader_12_what_the_reader_writes_is_calculated_right() {
    let (put_right, refused) = MISTAKEN.split_at(PUT_RIGHT);
    let mut tried: Vec<Tried> =
        put_right.iter().map(|(lines, input, ..)| Tried::read(&part(lines), &[0.0, *input])).collect();
    tried.push(Tried::read(CALLER, &[0.0, 2.0]));
    let expected = put_right.iter().map(|(lines, _, right, _)| (*lines, *right)).chain([(CALLER, 10.0)]);
    for ((lines, right), found) in expected.zip(simulated(&tried)) {
        assert!(is_close(found, right), "{lines}\n{found} instead of {right}");
    }
    let reasons = refused.iter().map(|(lines, ..)| refusal(&part(lines)).reason);
    let expected = [
        "`R=` other than 1 is not supported",
        "`SFFM` is not supported for a source",
        "the points of the table do not rise",
        "k has another meaning in the function f",
    ];
    assert_eq!(reasons.collect::<Vec<_>>(), expected);
}

/// The simulator has no way of its own to say that a table falls.
#[test]
fn t_reader_16_a_table_with_names_rises_or_has_no_result() {
    let with = |line: &str, [first, last]: [i32; 2], input: f64| {
        Tried::read(&part(&format!("{line}\n.param first={first} last={last}")), &[0.0, input])
    };
    let ways = [
        "E1 a b VALUE={TABLE(V(x),first,0,last,8)}",
        "E1 a b TABLE {V(x)} = (first,0) (last,8)",
        "E1 a b TABLE {V(x)} = ({first},0) ({last},8)",
    ];
    let inputs = [(-9.0, 0.0), (-2.0, 0.0), (0.0, 4.0), (1.0, 6.0), (2.0, 8.0), (9.0, 8.0)];
    let cases: Vec<_> = ways.iter().flat_map(|way| inputs.map(|(input, right)| (*way, input, right))).collect();
    let tried: Vec<Tried> = cases.iter().map(|(way, input, _)| with(way, [-2, 2], *input)).collect();
    for ((way, input, right), found) in cases.iter().zip(simulated(&tried)) {
        assert!(is_close(found, *right), "{way} at {input}: {found} instead of {right}");
    }
    for way in ways {
        let run = run(&circuit(&[with(way, [3, 1], 2.0)]));
        assert_eq!(run.result, None, "{way}");
        assert!(run.log.contains("the abscissa of points must be ascending"), "{}", run.log);
    }
}

#[test]
fn t_reader_16_points_of_a_table_can_be_equal() {
    let step = |points: &str, input| Tried::read(&part(&format!("E1 a b TABLE {{V(x)}} = {points}")), &[0.0, input]);
    let (first, middle, last) = ("(0,1) (0,2) (1,3)", "(0,1) (1,2) (1,5) (2,6)", "(0,1) (1,2) (1,5)");
    let cases = [(first, -1.0, 1.0), (first, 0.5, 2.5), (middle, 0.5, 1.5), (middle, 1.5, 5.5), (last, 2.0, 5.0)];
    let tried: Vec<Tried> = cases.iter().map(|(points, input, _)| step(points, *input)).collect();
    for ((points, input, right), found) in cases.iter().zip(simulated(&tried)) {
        assert!(is_close(found, *right), "{points} at {input}: {found} instead of {right}");
    }
}

/// Files for PSpice may mean a net of its own, but every other simulator takes it for 0 V.
#[test]
fn t_reader_15_gnd_is_the_pin_or_0_volts() {
    let tried = [
        Tried::read(&part("R1 b gnd 1k\nR2 gnd x 1k\nE1 a 0 gnd 0 1"), &[5.0, 2.0]),
        Tried::read(".subckt m a gnd\nE1 a 0 gnd 0 1\nR1 gnd 0 1k\n.ends", &[3.0]),
        // The simulator forgets at the end of an inner part that the outer one has such a pin.
        Tried::read(
            "\
.subckt m a gnd
X1 b gnd ONE
X2 c b TWO
E1 a 0 VALUE={V(b)*10+V(c)}
.subckt ONE a gnd
E1 a gnd gnd 0 2
.ends
.subckt TWO a in
E1 a gnd in GND 1
.ends
.ends",
            &[1.0],
        ),
    ];
    let found = simulated(&tried);
    for (found, right) in found.iter().zip([0.0, 3.0, 33.0]) {
        assert!(is_close(*found, right), "{found} instead of {right}");
    }
}

/// What PSpice gives a switch at a voltage or a current between or beyond its limits.
fn resistance([ron, roff, on, off]: [f64; 4], control: f64) -> f64 {
    let from_middle = ((control - off) / (on - off)).clamp(0.0, 1.0) - 0.5;
    let share = 1.5 * from_middle - 2.0 * from_middle.powi(3);
    ((ron * roff).ln() / 2.0 + share * (ron / roff).ln()).exp()
}

#[test]
fn t_reader_14_a_switch_has_its_resistances_whichever_is_higher() {
    let by_voltage = |values| format!(".subckt m a c\nI1 0 a 1\nS1 a 0 c 0 S\n.model S VSWITCH({values})\n.ends");
    let by_current =
        |values| format!(".subckt m a c\nI1 0 a 1\nR1 c d 1\nV1 d 0 0\nW1 a 0 V1 S\n.model S ISWITCH({values})\n.ends");
    let last = |file: &str| Tried::read(file, &[0.0]).lines.into_iter().rev().find(|line| line.starts_with(".model"));
    let anywhere = [-1.0, 0.0, 0.25, 0.5, 0.75, 1.0, 2.0];
    // Between its limits, the simulator has a simpler curve for one worked by a current. It meets this one in the middle.
    let at_places = [-1.0, 0.0, 0.5, 1.0, 2.0];
    let (mut cases, mut tried) = (Vec::new(), Vec::new());
    for switch in [[1.0, 1e4, 1.0, 0.0], [1e4, 1.0, 1.0, 0.0], [1.0, 1e4, 0.0, 1.0], [1e4, 1.0, 0.0, 1.0]] {
        let [ron, roff, on, off] = switch;
        let formulas = format!("RON={{A*{ron}}} ROFF={{A*{roff}}}");
        for resistances in [format!("RON={ron} ROFF={roff}"), formulas] {
            let of_voltage = by_voltage(format!("{resistances} VON={on} VOFF={off}")) + "\n.param A=1";
            let of_current = by_current(format!("{resistances} ION={on} IOFF={off}")) + "\n.param A=1";
            for (file, controls) in [(of_voltage, &anywhere[..]), (of_current, &at_places)] {
                for control in controls {
                    tried.push(Tried::read(&file, &[*control]));
                    cases.push((file.clone(), *control, resistance(switch, *control)));
                }
            }
        }
    }
    for ((file, control, right), found) in cases.iter().zip(simulated(&tried)) {
        assert!(is_close(found, *right), "{file}\nat {control}: {found} instead of {right}");
    }
    let usual = by_voltage("RON=1 ROFF=1e4 VON=2 VOFF=1".to_owned());
    assert_eq!(last(&usual).unwrap(), ".model S VSWITCH(ron=1 roff=1e4 von=2 voff=1)");
    let turned = by_voltage("RON=1e4 ROFF=1 VON=2 VOFF=1".to_owned());
    assert_eq!(last(&turned).unwrap(), ".model S VSWITCH(ron=1 roff=1e4 von=1 voff=2)");
}

/// A formula, and the same in our own language.
type Case = (&'static str, fn(f64) -> f64);

/// Conditions, signs and powers.
#[test]
fn formulas_mean_the_same_in_the_simulator() {
    let cases: [Case; 10] = [
        ("IF(V(x)>-1 & V(x)<1, 5, 3)", |x| if x > -1.0 && x < 1.0 { 5.0 } else { 3.0 }),
        ("IF(V(x)<-1 | !(V(x)<1), 5, 3)", |x| if !(-1.0..1.0).contains(&x) { 5.0 } else { 3.0 }),
        ("V(x)<-1 ? 1 : V(x)<1 ? 2 : V(x)<-V(x)+4 ? 3 : 4", |x| {
            if x < -1.0 {
                1.0
            } else if x < 1.0 {
                2.0
            } else if x < -x + 4.0 {
                3.0
            } else {
                4.0
            }
        }),
        ("-V(x)**2+2*(-V(x))**2", |x| x * x),
        ("2**-V(x)", |x| 2_f64.powf(-x)),
        ("1-(2-V(x))-(3-(4-V(x)))", |x| 1.0 - (2.0 - x) - (3.0 - (4.0 - x))),
        ("8/(4/(V(x)+5))/2", |x| 8.0 / (4.0 / (x + 5.0)) / 2.0),
        ("TABLE(V(x),-1,-10,0,0,2,40)", |x| if x < 0.0 { 10.0 * x.max(-1.0) } else { 20.0 * x.min(2.0) }),
        ("PWRS(V(x),3)+PWR(V(x),2)", |x| x * x * x + x * x),
        ("LIMIT(V(x),-1,1)+MAX(V(x),0)-MIN(V(x),0)", |x| x.clamp(-1.0, 1.0) + x.abs()),
    ];
    let inputs = [-3.0, -1.0, -0.5, 0.5, 1.0, 1.5, 3.0];
    let all: Vec<_> =
        cases.iter().flat_map(|(formula, right)| inputs.map(|input| (*formula, input, right(input)))).collect();
    let tried = all
        .iter()
        .map(|(formula, input, _)| Tried::read(&part(&format!("E1 a b VALUE={{{formula}}}")), &[0.0, *input]));
    for ((formula, input, right), found) in all.iter().zip(simulated(&tried.collect::<Vec<_>>())) {
        assert!(is_close(found, *right), "{formula} at {input}: {found} instead of {right}");
    }
}

/// Everybody else places a bare `.model` like any other part.
#[test]
fn bare_models_can_be_placed_by_their_pins() {
    let given = |file: &str, values: &str, volts: &[f64]| {
        let mut tried = Tried::read(file, volts);
        // As whoever places it does, around its lines.
        tried.lines.extend(values.lines().map(str::to_owned));
        tried
    };
    let tried = [
        given(".model WIRE R(TC1=0)", ".param value=1e9", &[1.0]),
        given(".model S SW(VT=2 VH=0)", "", &[1.0, 5.0, 0.0]),
        given(".model S VSWITCH(VON=2 VOFF=1)", "", &[1.0, 0.0, 0.0]),
        given(".model Q NPN(IS=1e-15 BF=100)", "", &[0.0, 0.0]),
    ];
    let found = simulated(&tried);
    assert!(is_close(found[0], 0.5), "{found:?}");
    assert!(is_close(found[1], 1.0), "{found:?}");
    assert!(found[2] < 1.0 && found[2] > 0.99, "{found:?}");
    assert!(found[3].abs() < 1e-3, "{found:?}");
}
