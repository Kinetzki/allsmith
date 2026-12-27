//! KiCad's own simulator comes to the same voltages as allsmith (Q23).

use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use allsmith_doc_model::{CircuitId, Command};
use allsmith_electronics_model::{Calculation, Circuit, NetName, Page, PageId, Start, TestSetup};
use allsmith_kicad_format::testing::kicad;
use allsmith_session::{Actor, ExportFormat, ExportRequest, ExportTarget, HostMode, ModelRequest, Session};
use allsmith_simulation_jobs::{CurvesRequest, JobState, Recorded, Setup, Shown, SimulationJobs, SimulationRequest};
use allsmith_simulator_client::SimulatorProgram;
use serde_json::{Value, json};

use crate::support::{
    built, draft,
    kicad_simulator::{self, Voltages},
    open, user,
};

/// Those of KiCad 10 that need nothing but what A319 allows (F52), and for how long they are simulated when it is not as
/// long as they say themselves. In `royer1` a text couples the coils, which is only listed (A413).
const DEMOS: [(&str, Option<f64>); 10] = [
    ("amplifier-ac/amplifier-ac", None),
    ("gain_control/mult_vca810", None),
    ("laser_driver/laser_driver", None),
    ("power_supplies/LM317_power_supply/power_supply", None),
    ("power_supplies/buck_conv/buck_conv", None),
    // It switches every 4 µs, for 120 ms.
    ("power_supplies/hv_converter/hv_converter", Some(0.003)),
    ("rectifier/rectifier", None),
    ("sallen_key/sallen_key", None),
    ("subsheets/mainsheet", None),
    ("v_i_sources/v_i_sources", None),
];

/// KiCad's simulator goes on in a straight line where a model raises e to more than 14 (F54). The transistor of this demo
/// raises it to 112, so there the simulator gets a function that does not.
const EXPONENTS: (&str, &str) =
    ("power_supplies/hv_converter/hv_converter", ".func exp(x) {pow(2.718281828459045,min(x,227))}\n");

/// Nets of the demos whose sources allsmith does not take over: noise, and waves that are modulated.
const LEFT_OUT: [&str; 8] = ["vtrnoise", "vtrrandom", "itrnoise", "itrrandom", "vam", "iam", "vsffm", "isffm"];

/// Of the voltage (Q23), and below the least one of that.
const TOLERANCE: f64 = 0.01;
const LEAST: f64 = 0.001;

/// KiCad writes beside the files that it reads.
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().map(Result::unwrap) {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            // A copy made by the system would keep the mark that KiCad's own files cannot be written.
            fs::write(target, fs::read(entry.path()).unwrap()).unwrap();
        }
    }
}

/// By our names of the nets, or why there are none.
fn simulated(session: &Arc<Session>, circuit: CircuitId, setup: &TestSetup) -> Result<Voltages, String> {
    let state = session.view().circuit(circuit).unwrap();
    let mut setup = setup.clone();
    if !matches!(setup.calculation, Calculation::OverFrequency { .. }) {
        let measured = |net: &NetName, value: &str| {
            let of = json!({ "voltage": { "plus": { "net": net } } });
            json!({ "name": format!("{value} {net}"), "of": of, "value": { "type": value } })
        };
        let readings: &[&str] = match setup.calculation {
            Calculation::AtRest => &["at_rest"; 1],
            _ => &["lowest", "highest", "average", "effective"],
        };
        let zero = setup.zero.clone().unwrap_or_else(|| NetName::new("GND"));
        let nets = state.netlist.nets().iter().map(|net| &net.name).filter(|name| **name != zero);
        let all = nets.flat_map(|net| readings.iter().map(move |value| measured(net, value)));
        setup.measurements = all.map(|measurement| serde_json::from_value(measurement).unwrap()).collect();
    }
    let simulator = Arc::new(SimulatorProgram::beside(&built("cad-mcp")));
    let simulations = SimulationJobs::new(Arc::clone(session), simulator, |_| {});
    let request = SimulationRequest { actor: Actor::User, circuit, setup: Setup::Sent(Box::new(setup)) };
    let job = simulations.start(request).map_err(|error| error.to_string())?.job;
    let report = simulations.wait(job, Duration::from_secs(300)).unwrap();
    let measurements = match report.state {
        JobState::Done { measurements, .. } => measurements,
        JobState::Failed { error } => return Err(error.to_string()),
        state => return Err(format!("{state:?}")),
    };
    let mut found = Voltages { frequencies: Vec::new(), nets: BTreeMap::new() };
    for measured in json!(measurements).as_array().unwrap() {
        let (_, net) = measured["name"].as_str().unwrap().split_once(' ').unwrap();
        let value = measured["value"].as_f64().ok_or_else(|| measured.to_string())?;
        found.nets.entry(net.to_owned()).or_default().push(value);
    }
    if measurements.is_empty() {
        let request = CurvesRequest { points: usize::MAX, ..CurvesRequest::default() };
        for curve in simulations.curves(job, &request).map_err(|error| error.to_string())?.curves {
            let (Recorded::Net(net), Shown::Points(points)) = (curve.of, curve.shown) else { continue };
            // The gain comes first, then the angle.
            let sizes = || points.iter().map(|[_, gain]| 10f64.powf(gain / 20.0)).collect();
            found.nets.entry(net.to_string()).or_insert_with(sizes);
            found.frequencies = points.iter().map(|[frequency, _]| *frequency).collect();
        }
    }
    Ok(found)
}

/// In the words of the simulator, with the method and the steps that allsmith has, and what it does when the simulator
/// gives up (A438). Otherwise the two would only differ in how coarse they are (F66).
fn as_lines(calculation: &Calculation) -> Vec<String> {
    match calculation {
        Calculation::AtRest => vec![".op".to_owned()],
        Calculation::OverTime { duration, start, largest_step } => {
            let step = largest_step.expect("the test needs to know the steps").get();
            let start = if *start == Start::FromZero { " uic" } else { "" };
            let line = format!(".tran {step:e} {:e} 0 {step:e}{start}", duration.get());
            let accuracies = ["", " chgtol=1e-12", " chgtol=1e-11"];
            accuracies.map(|charge| format!(".options method=gear trtol=1{charge}\n{line}")).to_vec()
        }
        Calculation::OverFrequency { from, to, points_per_decade, .. } => {
            vec![format!(".ac dec {points_per_decade} {:e} {:e}", from.get(), to.get())]
        }
    }
}

/// Our nets by every name that KiCad can give them for its simulator.
fn by_kicads_names(session: &Session, circuit: CircuitId) -> BTreeMap<String, String> {
    let state = session.view().circuit(circuit).unwrap();
    let mut names = BTreeMap::new();
    for net in state.netlist.nets() {
        let own = [net.name.to_string(), format!("/{}", net.name)];
        let after_pins = net.pins.iter().map(|pin| {
            let component = state.circuit.component(pin.component).unwrap();
            let mut pins = state.symbol_of(component).unwrap().pins();
            let name = &pins.find(|known| known.number == pin.number).unwrap().name;
            let name = if name.is_empty() { format!("Pad{}", pin.number) } else { name.clone() };
            format!("Net-({}-{name})", component.reference)
        });
        for name in own.into_iter().chain(after_pins) {
            let name = name.replace(['(', ')', '[', ']', '<', '>', ',', '%', '~', ' '], "_");
            names.insert(name.to_lowercase(), net.name.to_string());
        }
    }
    names
}

/// One line for each net that is not the same in both.
fn differences(names: &BTreeMap<String, String>, ours: &Voltages, theirs: &Voltages) -> String {
    let mut report = String::new();
    if ours.frequencies.len() != theirs.frequencies.len() {
        let [ours, theirs] = [ours, theirs].map(|voltages| voltages.frequencies.len());
        writeln!(report, "  there are {ours} frequencies here and {theirs} there").unwrap();
    }
    let compared = theirs.nets.iter().filter(|(net, _)| !LEFT_OUT.contains(&net.trim_start_matches('/')));
    for (net, theirs) in compared {
        // KiCad always puts the sheets in front, allsmith only when another net has the same name (A153).
        let name = names.get(net).or_else(|| names.get(net.rsplit('/').next()?));
        let Some(ours) = name.and_then(|name| ours.nets.get(name)) else {
            writeln!(report, "  {net} is missing here").unwrap();
            continue;
        };
        let largest = theirs.iter().fold(LEAST, |largest, volts| largest.max(volts.abs()));
        let is_same = |(ours, theirs): (&f64, &f64)| (ours - theirs).abs() <= TOLERANCE * largest;
        if ours.len() != theirs.len() || !ours.iter().zip(theirs).all(is_same) {
            writeln!(report, "  {net} is {ours:?} here and {theirs:?} there").unwrap();
        }
    }
    report
}

/// A project of KiCad that is open here as well.
struct Demo {
    schematic: PathBuf,
    session: Arc<Session>,
    circuit: CircuitId,
    setup: TestSetup,
    /// What allsmith has not taken over.
    left_out: String,
}

impl Demo {
    fn open(folder: &Path, demo: &str, longest: Option<f64>) -> Self {
        let from = kicad().join("share/kicad/demos/simulation").join(demo);
        let [theirs, ours] = ["theirs", "ours"].map(|place| folder.join(place).join(from.file_name().unwrap()));
        copy(from.parent().unwrap(), &theirs);
        fs::create_dir_all(&ours).unwrap();
        let schematic = theirs.join(from.file_name().unwrap()).with_extension("kicad_sch");
        let session = Arc::new(open(&ours, HostMode::App));
        let opened = session.open_kicad(Actor::User, None, &schematic).unwrap();
        let left_out = opened.left_out.iter().map(|left_out| format!("  left out: {}\n", json!(left_out))).collect();
        let circuit = opened.circuit.unwrap();
        let mut setup = session.snapshot().project.circuits[0].test_setups[0].setup.clone();
        if let Calculation::OverTime { duration, largest_step, .. } = &mut setup.calculation {
            *duration = duration.get().min(longest.unwrap_or(f64::INFINITY)).try_into().unwrap();
            let usual = (duration.get() / 5000.0).try_into().unwrap();
            largest_step.get_or_insert(usual);
        }
        Self { schematic, session, circuit, setup, left_out }
    }

    /// What is not the same when KiCad simulates this schematic, with these functions of its own.
    fn differences(&self, schematic: &Path, functions: &str) -> String {
        let ours = match simulated(&self.session, self.circuit, &self.setup) {
            Ok(ours) => ours,
            Err(reason) => return format!("  {reason}\n"),
        };
        let lines = as_lines(&self.setup.calculation);
        let lines: Vec<_> = lines.iter().map(|lines| format!("{functions}{lines}")).collect();
        let theirs = kicad_simulator::simulate(schematic, &lines);
        differences(&by_kicads_names(&self.session, self.circuit), &ours, &theirs)
    }
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_e2e_27_kicads_demos_have_the_same_voltages_here() {
    let folder = tempfile::tempdir().unwrap();
    let mut report = String::new();
    for (name, longest) in DEMOS {
        let demo = Demo::open(folder.path(), name, longest);
        let functions = if name == EXPONENTS.0 { EXPONENTS.1 } else { "" };
        let found = demo.differences(&demo.schematic, functions);
        if !found.is_empty() {
            writeln!(report, "{name}:\n{found}{}  sources: {}", demo.left_out, json!(demo.setup.sources)).unwrap();
        }
    }
    assert!(report.is_empty(), "{report}");
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_e2e_23_a_demo_saved_for_kicad_has_the_same_voltages_there() {
    let folder = tempfile::tempdir().unwrap();
    let demo = Demo::open(folder.path(), "laser_driver/laser_driver", None);
    let saved = saved_for_kicad(&demo.session, demo.circuit, &folder.path().join("saved"));
    assert_eq!(demo.differences(&saved, ""), "");
}

/// Its schematic.
fn saved_for_kicad(session: &Session, circuit: CircuitId, folder: &Path) -> PathBuf {
    let request = ExportRequest {
        actor: Actor::User,
        target: ExportTarget::Circuit(circuit),
        format: ExportFormat::Kicad,
        path: folder.to_owned(),
        overwrite: false,
        despite_problems: false,
    };
    session.export(request).unwrap();
    folder.join(folder.file_name().unwrap()).with_extension("kicad_sch")
}

/// Parts with values of data sheets, each kind once.
fn data_sheet_parts() -> [(&'static str, &'static str, Value); 13] {
    [
        ("D1", "Device:D", json!({ "kind": "diode", "forward_voltage": 0.72, "forward_current": 0.01 })),
        (
            "D2",
            "Device:D_Zener",
            json!({ "kind": "zener_diode", "zener_voltage": 5.1, "zener_current": 0.005, "zener_resistance": 60 }),
        ),
        ("D3", "Device:LED", json!({ "kind": "led", "forward_voltage": 2, "forward_current": 0.02 })),
        (
            "Q1",
            "Transistor_BJT:BC847",
            json!({
                "kind": "bipolar_transistor",
                "polarity": "npn",
                "gain": 290,
                "collector_current": 0.002,
                "base_emitter_voltage": 0.66,
            }),
        ),
        (
            "Q2",
            "Transistor_FET:2N7002",
            json!({ "kind": "mosfet", "channel": "n", "threshold_voltage": 2.1, "on_resistance": 2, "gate_voltage": 10 }),
        ),
        (
            "U1",
            "Amplifier_Operational:LM358",
            json!({
                "kind": "op_amp",
                "gain_bandwidth": 1e6,
                "slew_rate": 6e5,
                "supply_voltage": 5,
                "highest_output": 3.5,
                "lowest_output": 0.005,
                "output_current": 0.02,
                "supply_current": 5e-4,
            }),
        ),
        (
            "U2",
            "Comparator:LM393",
            json!({
                "kind": "comparator",
                "output": "open_collector",
                "delay": 1.3e-6,
                "low_voltage": 0.25,
                "low_current": 0.004,
                "supply_current": 4e-4,
            }),
        ),
        (
            "U3",
            "Regulator_Linear:AMS1117-3.3",
            json!({
                "kind": "linear_regulator",
                "output_voltage": 3.3,
                "dropout_voltage": 1.1,
                "output_current": 0.8,
                "supply_current": 0.005,
            }),
        ),
        ("BT1", "Device:Battery_Cell", json!({ "kind": "battery", "voltage": 3, "inner_resistance": 15 })),
        (
            "C1",
            "Device:C_Polarized",
            json!({ "kind": "capacitor", "capacitance": 1e-6, "series_resistance": 0.2, "series_inductance": 5e-9 }),
        ),
        ("L1", "Device:L", json!({ "kind": "inductor", "inductance": 0.01, "series_resistance": 4 })),
        ("SW1", "Switch:SW_SPST", json!({ "kind": "switch", "is_closed": true, "resistance": 0.05 })),
        ("F1", "Device:Fuse", json!({ "kind": "fuse", "resistance": 0.1 })),
    ]
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_seam_68_models_from_data_sheets_do_the_same_in_kicad() {
    let folder = tempfile::tempdir().unwrap();
    let project = folder.path().join("project");
    fs::create_dir_all(&project).unwrap();
    let session = Arc::new(open(&project, HostMode::App));
    let circuit = CircuitId::new();
    let empty = Circuit::new(circuit, "Parts", vec![Arc::new(Page::new(PageId::new(), "Page 1"))]);
    user(&session, vec![Command::AddCircuit { circuit: Arc::new(empty) }]).unwrap();

    let parts = data_sheet_parts();
    let ours = parts.iter().map(|(reference, symbol, _)| json!({ "symbol": symbol, "reference": reference }));
    let resistors = [
        "1k", "1k", "1k", "1k", "47k", "1k", "1k", "10k", "10k", "10k", "10k", "10k", "10k", "100", "1k", "100", "1k",
        "1k",
    ];
    let resistors = resistors
        .iter()
        .enumerate()
        .map(|(index, value)| json!({ "symbol": "Device:R", "reference": format!("R{}", index + 1), "value": value }));
    let connect = |(net, pins): (&str, &str)| json!({ "type": "connect", "net": net, "pins": pins.split(' ').collect::<Vec<_>>() });
    let nets = [
        ("VCC", "R2.1 R3.1 R4.1 R6.1 U1.8 U2.8 R12.1 R13.1 U3.3 SW1.1 F1.1"),
        ("IN", "D1.2 R5.1 R7.1 R8.1 L1.1 U2.2 U2.5"),
        ("DIODE", "D1.1 R1.1"),
        ("ZENER", "R2.2 D2.1 U1.5 U2.3"),
        ("LIGHT", "R3.2 D3.2"),
        ("COLLECTOR", "R4.2 Q1.3"),
        ("BASE", "R5.2 Q1.1"),
        ("DRAIN", "R6.2 Q2.3"),
        ("GATE", "R7.2 Q2.1"),
        ("DIVIDED", "R8.2 R9.1 U1.3 U2.6"),
        ("DOUBLED", "U1.1 R10.1"),
        ("BACK", "R10.2 R11.1 U1.2"),
        ("BUFFERED", "U1.7 U1.6"),
        ("LOW", "R12.2 U2.1"),
        ("HIGH", "R13.2 U2.7"),
        ("REGULATED", "U3.2 C1.1 R14.1"),
        ("BATTERY", "BT1.1 R15.1"),
        ("COIL", "L1.2 R16.1"),
        ("SWITCHED", "SW1.2 R17.1"),
        ("FUSED", "F1.2 R18.1"),
        ("GND", "R1.2 D2.2 D3.1 Q1.2 Q2.2 R9.2 R11.2 U1.4 U2.4 U3.1 C1.2 R14.2 BT1.2 R15.2 R16.2 R17.2 R18.2"),
    ];
    let components: Vec<Value> = ours.chain(resistors).collect();
    let steps = [json!({ "type": "add_components", "components": components })];
    draft(&session, circuit, steps.into_iter().chain(nets.map(connect)).collect());
    for (reference, _, values) in parts {
        let component = session.snapshot().project.circuits[0].by_reference(reference).unwrap().id;
        let source = serde_json::from_value(json!({ "type": "data_sheet", "values": values })).unwrap();
        let (actor, base_revision, and_alike, pins) = (Actor::User, None, false, None);
        let request =
            ModelRequest { actor, base_revision, circuit, components: vec![component], and_alike, source, pins };
        session.give_simulation_model(request).unwrap();
    }

    let supply = json!({ "voltage": { "type": "constant", "value": 12 } });
    // When the transistor switches faster, KiCad's simulator puts single points where no voltage can be (F69).
    let input = json!({
        "voltage": { "type": "pulses", "low": 0, "high": 5, "delay": 1e-4, "rise": 5e-5, "fall": 5e-5, "width": 4e-4, "period": 1e-3 },
    });
    let setup = json!({
        "sources": [
            { "name": "supply", "plus": { "net": "VCC" }, "gives": supply },
            { "name": "input", "plus": { "net": "IN" }, "gives": input },
        ],
        "calculation": { "type": "over_time", "duration": 0.003, "largest_step": 1e-6 },
    });
    let setup: TestSetup = serde_json::from_value(setup).unwrap();
    let ours = simulated(&session, circuit, &setup).unwrap();
    let saved = saved_for_kicad(&session, circuit, &folder.path().join("saved"));
    let sources = "Vsupply VCC GND 12\nVinput IN GND PULSE(0 5 100u 50u 50u 400u 1m)";
    let lines: Vec<_> = as_lines(&setup.calculation).iter().map(|lines| format!("{sources}\n{lines}")).collect();
    let theirs = kicad_simulator::simulate(&saved, &lines);
    assert_eq!(differences(&by_kicads_names(&session, circuit), &ours, &theirs), "");
}
