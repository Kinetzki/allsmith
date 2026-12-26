use std::{fs, path::Path, process::Command};

use allsmith_helper_process::Folder;

use crate::{
    SimulatorError, SimulatorProgram, Stop,
    program::HELPER,
    tests::{Bench, LONG, RC, installed},
};

#[test]
fn t_sim_01_the_real_simulator_leaves_a_result_and_nothing_else() {
    let run = Bench::real().run(RC, LONG, &Stop::default()).unwrap();
    let result = run.result.unwrap();
    let header = String::from_utf8_lossy(&result[..300]);
    assert!(header.contains("Plotname: Transient Analysis\nFlags: real\nNo. Variables: 3\n"), "{header}");
    assert!(run.log.contains("No. of Data Rows"), "{}", run.log);
}

/// These come with its files of models, which it only finds when its own folder is in order.
#[test]
fn the_simulator_finds_its_models() {
    let circuit = "\
* allsmith
v1 n1 0 dc 2
e1 n2 0 poly(1) n1 0 1 0 3
r1 n2 0 1e3
a1 n1 n3 double
.model double gain(gain=2)
r2 n3 0 1e3
.save v(n2) v(n3)
.op
.end
";
    let result = Bench::real().run(circuit, LONG, &Stop::default()).unwrap().result.unwrap();
    let numbers = result[result.len() - 16..].as_chunks().0.iter().copied().map(f64::from_le_bytes);
    assert_eq!(numbers.map(|volts| (volts * 1e6).round() / 1e6).collect::<Vec<_>>(), [13.0, 4.0]);
}

#[test]
fn t_sim_02_a_missing_simulator_says_what_to_do() {
    let place = tempfile::tempdir().unwrap();
    let reason = "its files are missing; reinstall allsmith".to_owned();
    for missing in [r"bin\ngspice.exe", r"share\ngspice\scripts\spinit"] {
        let copy = place.path().join(missing.len().to_string());
        copy_all(&installed(), &copy);
        fs::remove_file(copy.join(missing)).unwrap();
        let run = Bench::new(copy).run(RC, LONG, &Stop::default());
        assert_eq!(run, Err(SimulatorError::Unavailable { reason: reason.clone() }), "{missing}");
    }
}

#[test]
fn t_sim_02_a_folder_that_the_simulator_cannot_use_says_what_to_do() {
    let place = tempfile::tempdir().unwrap();
    // No language of Windows has both letters.
    let copy = place.path().join("Łω").join(HELPER);
    copy_all(&installed(), &copy);
    let run = Bench::new(copy).run(RC, LONG, &Stop::default());
    let Err(SimulatorError::Unavailable { reason }) = run else { panic!("{run:?}") };
    assert!(reason.starts_with("it does not find its files; move allsmith to a folder"), "{reason}");
}

fn copy_all(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let copy = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_all(&entry.path(), &copy);
        } else {
            fs::copy(entry.path(), copy).unwrap();
        }
    }
}

/// The start-up file would make it write its result as text. Without `-n` it does so, which shows that it would be read.
#[test]
fn t_sim_06_no_start_up_file_of_the_user_is_read() {
    let place = tempfile::tempdir().unwrap();
    let home = place.path().join("home");
    let simulator = SimulatorProgram::working_in(installed(), place.path().to_owned());
    for (is_beside, is_ours) in [(false, true), (true, true), (false, false), (true, false)] {
        let folder = Folder::new(place.path(), HELPER).unwrap();
        fs::write(folder.file("circuit.cir"), RC).unwrap();
        fs::create_dir_all(&home).unwrap();
        let start_up = if is_beside { folder.path() } else { &home }.join(".spiceinit");
        fs::write(&start_up, "set filetype=ascii\n").unwrap();
        let ours = simulator.command(&folder);
        let mut command = Command::new(ours.get_program());
        command.args(ours.get_args().filter(|argument| is_ours || *argument != "-n"));
        command.current_dir(folder.path()).envs([("HOME", &home), ("USERPROFILE", &home)]);
        assert!(command.output().unwrap().status.success());
        let result = String::from_utf8_lossy(&fs::read(folder.file("result.raw")).unwrap()).into_owned();
        assert_eq!(result.contains("\nBinary:\n"), is_ours, "beside the circuit: {is_beside}, ours: {is_ours}");
        fs::remove_file(start_up).unwrap();
    }
    let environment: Vec<_> = {
        let folder = Folder::new(place.path(), HELPER).unwrap();
        let command = simulator.command(&folder);
        command.get_envs().map(|(name, _)| name.to_string_lossy().into_owned()).collect()
    };
    assert_eq!(environment, ["SystemRoot", "TEMP", "TMP"], "it does not even learn where the home folder is");
}
