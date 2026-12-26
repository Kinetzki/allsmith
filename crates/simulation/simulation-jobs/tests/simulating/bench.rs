use std::{sync::Arc, thread, time::Duration};

use allsmith_electronics_model::{
    Calculation, Measurand, Measurement, NetName, Place, Quantity, Reading, Signal, Source, Start, Supplied, TestSetup,
    testing::Sample,
};
use allsmith_ids::{CircuitId, JobId};
use allsmith_part_library::testing::MemoryLibrary;
use allsmith_session::{
    Actor, ChangeRequest, HostMode, Session, SessionDeps, SessionError,
    testing::{FakeKernel, MemoryRepository, samples::electronics},
};
use allsmith_simulation_jobs::{JobState, SimulationJobs, SimulationReport, SimulationRequest};
use allsmith_simulator_client::{Simulator, SimulatorError, testing::FakeSimulator};

/// Long enough for everything that a test waits for.
pub const SOON: Duration = Duration::from_secs(20);

/// A project with 1 kΩ from `VIN` to `OUT`, 1 µF from there to `GND`, and a controller at `OUT`.
pub struct Bench {
    pub session: Arc<Session>,
    pub circuit: CircuitId,
    pub jobs: SimulationJobs,
}

impl Bench {
    pub fn new(simulator: Arc<dyn Simulator>) -> Self {
        let sample = Sample::new().with("R", &["R1"]).with("C", &["C1"]).with("MCU", &["U1"]);
        let mut sample = sample
            .connect("VIN", &[("R1", "1")])
            .connect("OUT", &[("R1", "2"), ("C1", "1"), ("U1", "3")])
            .connect("GND", &[("C1", "2"), ("U1", "2")]);
        for (component, value) in sample.circuit.components.iter_mut().zip(["1k", "1u", ""]) {
            Arc::make_mut(component).value = value.into();
        }
        let circuit = sample.circuit.id;
        let symbols = sample.symbols.iter().map(|symbol| (**symbol).clone());
        let library = MemoryLibrary::new(symbols, sample.footprints.iter().map(|footprint| (**footprint).clone()));
        let deps = SessionDeps {
            kernel: Arc::new(FakeKernel::new()),
            repository: Arc::new(MemoryRepository::new()),
            library: Arc::new(library),
        };
        let session = Arc::new(Session::open(deps, HostMode::App).unwrap());
        let commands = electronics(&sample, sample.board());
        session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None }).unwrap();
        let jobs = SimulationJobs::new(Arc::clone(&session), simulator);
        Self { session, circuit, jobs }
    }

    pub fn start(&self, setup: TestSetup) -> Result<SimulationReport, SessionError> {
        self.start_by(Actor::Agent, setup)
    }

    pub fn start_by(&self, actor: Actor, setup: TestSetup) -> Result<SimulationReport, SessionError> {
        self.jobs.start(SimulationRequest { actor, circuit: self.circuit, setup })
    }

    pub fn wait(&self, job: JobId) -> SimulationReport {
        let end = self.jobs.wait(job, SOON).unwrap();
        assert!(end.state.is_over(), "{end:?}");
        end
    }

    pub fn state(&self, job: JobId) -> JobState {
        self.jobs.wait(job, Duration::ZERO).unwrap().state
    }

    /// From its start to its end.
    pub fn simulate(&self, setup: TestSetup) -> SimulationReport {
        self.wait(self.start(setup).unwrap().job)
    }
}

/// Simulates until it is stopped.
pub fn waiting() -> Arc<FakeSimulator> {
    Arc::new(FakeSimulator::new(|_, stop| {
        while !stop.is_set() {
            thread::sleep(Duration::from_millis(5));
        }
        Err(SimulatorError::Stopped)
    }))
}

pub fn quantity(value: f64) -> Quantity {
    value.try_into().unwrap()
}

pub fn supply(name: &str, plus: &str, minus: Option<&str>, volts: f64) -> Source {
    let at = |net: &str| Place::Net(NetName::new(net));
    let gives = Supplied::Voltage(Signal::Constant { value: quantity(volts) });
    Source { name: name.into(), plus: at(plus), minus: minus.map(at), gives, inner_resistance: None }
}

/// 5 V at `VIN`, and what is there of them at `OUT` in the end.
pub fn at_rest() -> TestSetup {
    TestSetup {
        zero: None,
        sources: vec![supply("supply", "VIN", None, 5.0)],
        loads: Vec::new(),
        calculation: Calculation::AtRest,
        currents: Vec::new(),
        measurements: vec![Measurement {
            name: "output".into(),
            of: Measurand::Voltage { plus: Place::Net("OUT".into()), minus: None },
            value: Reading::AtRest,
            during: None,
            at_least: None,
            at_most: None,
        }],
    }
}

/// 1 ms after 5 V are switched on.
pub fn switched_on() -> TestSetup {
    let mut setup = at_rest();
    setup.calculation = Calculation::OverTime { duration: quantity(5e-3), start: Start::FromZero, largest_step: None };
    setup.measurements[0].value = Reading::AtTime { time: quantity(1e-3) };
    setup
}
