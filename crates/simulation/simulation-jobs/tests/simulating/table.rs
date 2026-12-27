//! The numbers of a finished simulation as a table for a spreadsheet (T-TOOLS-25 and T-SHELL-22 write it).

use std::sync::Arc;

use allsmith_electronics_model::{Calculation, TestSetup};
use allsmith_ids::JobId;
use allsmith_session::ErrorCode;
use allsmith_simulation_jobs::{Recorded, TableRequest};
use allsmith_simulator_client::{
    Run,
    testing::{FakeSimulator, at_rest as found, over_frequency},
};
use serde_json::json;

use crate::bench::{Bench, at_rest, switched_on};

const EVERYTHING: TableRequest = TableRequest { of: Vec::new(), part: None };

fn net(name: &str) -> Recorded {
    Recorded::Net(name.into())
}

/// Two waves of a second, with a point each quarter of it.
fn waves(quarters: usize) -> String {
    let time = quarters as f64 / 4.0;
    format!("{time},{},{}", (time * 7.0).sin(), (time * 14.0).sin())
}

fn sweep(ohms: &[u32]) -> TestSetup {
    let mut setup = at_rest();
    let variation = json!({ "type": "sweep", "of": { "component": "R1" }, "values": { "list": ohms } });
    setup.variation = Some(serde_json::from_value(variation).unwrap());
    setup
}

#[test]
fn every_point_is_a_line_and_every_curve_a_column() {
    let bench = Bench::new(Arc::new(FakeSimulator::over_time(2, 5)));
    let job = bench.simulate(switched_on()).job;
    let table = |request: &TableRequest| bench.jobs.table(job, request);
    let whole = [r#""time [s]","V(OUT) [V]","V(VIN) [V]""#.to_owned()].into_iter().chain((0..5).map(waves));
    assert_eq!(table(&EVERYTHING).unwrap(), whole.map(|line| line + "\r\n").collect::<String>());

    let twice = vec![net("OUT"), net("OUT")];
    let part = table(&TableRequest { of: twice.clone(), part: Some([0.2, 0.5]) }).unwrap();
    let volts = |time: f64| (time * 7.0).sin();
    assert_eq!(part, format!("\"time [s]\",\"V(OUT) [V]\"\r\n0.25,{}\r\n0.5,{}\r\n", volts(0.25), volts(0.5)));

    let refused = [
        (TableRequest { of: Vec::new(), part: Some([2.0, 3.0]) }, ErrorCode::InvalidArgs, "go from 0 to 1"),
        (TableRequest { of: twice, part: Some([0.5, 0.2]) }, ErrorCode::InvalidArgs, "nothing was recorded"),
        (TableRequest { of: vec![net("SDA"), net("GND")], part: None }, ErrorCode::NotFound, "no net SDA; GND is"),
    ];
    for (request, code, words) in refused {
        let error = table(&request).unwrap_err();
        assert!(error.code == code && error.message.contains(words), "{error}");
    }
    assert_eq!(bench.jobs.table(JobId::new(), &EVERYTHING).unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn several_runs_stand_below_each_other_with_what_was_different() {
    let kiloohms = |circuit: &str, _: &_| {
        let line = circuit.lines().find(|line| line.starts_with("r1 ")).unwrap();
        let ohms: f64 = line.rsplit(' ').next().unwrap().parse().unwrap();
        Ok(Run { result: Some(found(&[ohms / 1e3, 5.0])), log: String::new() })
    };
    let bench = Bench::new(Arc::new(FakeSimulator::new(kiloohms)));
    let job = bench.simulate(sweep(&[1000, 4700])).job;
    let expected = "\"run\",\"R1 [Ohm]\",\"V(OUT) [V]\",\"V(VIN) [V]\"\r\n1,1000,1,5\r\n2,4700,4.7,5\r\n";
    assert_eq!(bench.jobs.table(job, &EVERYTHING).unwrap(), expected);
    let at_rest = bench.jobs.table(job, &TableRequest { of: Vec::new(), part: Some([0.0, 1.0]) }).unwrap_err();
    assert!(at_rest.message.contains("at rest"), "{at_rest}");
}

#[test]
fn over_frequency_a_net_has_its_size_and_its_angle() {
    let answer = |_: &str, _: &_| Ok(Run { result: Some(over_frequency(&[0.1, 1.0])), log: String::new() });
    let bench = Bench::new(Arc::new(FakeSimulator::new(answer)));
    let mut setup = at_rest();
    let calculation = json!({ "type": "over_frequency", "from": 1, "to": 10, "input": "supply" });
    setup.calculation = serde_json::from_value::<Calculation>(calculation).unwrap();
    setup.measurements.clear();
    let job = bench.simulate(setup).job;
    let table = bench.jobs.table(job, &TableRequest { of: vec![net("OUT")], part: None }).unwrap();
    assert_eq!(table, "\"frequency [Hz]\",\"V(OUT) [dB]\",\"V(OUT) [deg]\"\r\n1,-20,0\r\n10,-20,0\r\n");
}

#[test]
#[ignore = "slow"]
fn a_table_that_no_spreadsheet_opens_is_refused_before_it_is_written() {
    let bench = Bench::new(Arc::new(FakeSimulator::over_time(2, 1_048_576)));
    let job = bench.simulate(switched_on()).job;
    let error = bench.jobs.table(job, &EVERYTHING).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert!(error.message.contains("1048576 lines with 3 columns"), "{error}");
    let one_less = TableRequest { of: Vec::new(), part: Some([0.0, 0.999_999_5]) };
    let table = bench.jobs.table(job, &one_less).unwrap();
    assert_eq!(table.lines().count(), 1_048_576);
}
