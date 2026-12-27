//! KiCad's own simulator, for the tests that compare with it.

use std::{collections::BTreeMap, fs, path::Path, process::Command};

use allsmith_kicad_format::testing::kicad;
use serde_json::Value;

/// What a simulation has given.
pub struct Voltages {
    /// None over time and at rest.
    pub frequencies: Vec<f64>,
    /// Of each net the lowest, highest, average and effective voltage, or how large it is at each frequency.
    pub nets: BTreeMap<String, Vec<f64>>,
}

/// Lets KiCad write the circuit of a schematic, and its simulator work out what the first of the calculations says in
/// place of the schematic's own commands, or the next one when it gives up. KiCad writes beside the files that it reads,
/// so these have to be copies. The names of the nets are those that it gives them for its simulator.
pub fn simulate(schematic: &Path, calculations: &[String]) -> Voltages {
    let circuit = schematic.with_extension("cir");
    let mut kicad_cli = Command::new(kicad().join("bin/kicad-cli.exe"));
    kicad_cli.args(["sch", "export", "netlist", "--format", "spice", "--output"]).args([&circuit, schematic]);
    run(&mut kicad_cli).unwrap();
    let exported = fs::read_to_string(&circuit).unwrap();
    let behavior = behavior(&schematic.with_extension("kicad_pro"));
    let mut reasons = String::new();
    for calculation in calculations {
        let text = with_calculation(&exported, calculation);
        fs::write(&circuit, &text).unwrap();
        match voltages(&circuit, behavior) {
            Ok(voltages) => return voltages,
            Err(reason) => reasons += &format!("{text}\n{reason}\n"),
        }
    }
    panic!("{reasons}");
}

fn voltages(circuit: &Path, behavior: &str) -> Result<Voltages, String> {
    let folder = tempfile::tempdir().unwrap();
    let [script, output] = ["script.py", "output.json"].map(|name| folder.path().join(name));
    fs::write(&script, include_str!("kicad_simulator.py")).unwrap();
    let mut python = Command::new(kicad().join("bin/python.exe"));
    python.arg("-I").args([&script, &output]).arg(circuit).arg(behavior);
    run(&mut python)?;
    let found: Value = serde_json::from_slice(&fs::read(output).unwrap()).unwrap();
    let numbers = |value: &Value| value.as_array().unwrap().iter().map(|number| number.as_f64().unwrap()).collect();
    let nets = found["nets"].as_object().unwrap().iter().map(|(net, values)| (net.clone(), numbers(values)));
    Ok(Voltages { frequencies: numbers(&found["frequencies"]), nets: nets.collect() })
}

fn run(program: &mut Command) -> Result<(), String> {
    let done = program.output().unwrap();
    let said = String::from_utf8_lossy(&done.stderr);
    if done.status.success() { Ok(()) } else { Err(format!("{program:?} ends with {}:\n{said}", done.status)) }
}

fn with_calculation(circuit: &str, calculation: &str) -> String {
    let mut is_script = false;
    let is_kept = |line: &&str| {
        let word = line.split_whitespace().next().unwrap_or_default().to_lowercase();
        let was_script = is_script;
        is_script = word == ".control" || is_script && word != ".endc";
        let is_command = [".tran", ".ac", ".op", ".dc", ".option", ".options", ".end"].contains(&word.as_str());
        !(is_command || is_script || was_script)
    };
    let kept: Vec<&str> = circuit.lines().filter(is_kept).collect();
    format!("{}\n{calculation}\n.end\n", kept.join("\n"))
}

/// What KiCad tells its simulator about the program for which the models of a project were made.
fn behavior(project: &Path) -> &'static str {
    let project: Value = serde_json::from_slice(&fs::read(project).unwrap()).unwrap();
    match project["schematic"]["ngspice"]["model_mode"].as_u64() {
        Some(2) => "psa",
        Some(3) => "lta",
        Some(4) | None => "ltpsa",
        other => panic!("{other:?}"),
    }
}
