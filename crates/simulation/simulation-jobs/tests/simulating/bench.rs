use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use allsmith_doc_model::Command;
use allsmith_electronics_model::{
    Calculation, CircuitEdit, ComponentSimulation, Measurand, Measurement, NetName, Place, Quantity, Reading, Signal,
    SimulationModel, Source, Start, Supplied, TestSetup, matching_pins,
    testing::{
        Sample,
        simulating::{double_op_amp, mosfet, regulator, transistor},
    },
};
use allsmith_ids::{CircuitId, JobId};
use allsmith_part_library::testing::MemoryLibrary;
use allsmith_session::{
    Actor, ChangeRequest, HostMode, Session, SessionDeps, SessionError,
    testing::{FakeKernel, MemoryRepository, samples::electronics},
};
use allsmith_simulation_jobs::{JobState, Setup, SimulationJobs, SimulationReport, SimulationRequest};
use allsmith_simulator_client::{Run, Simulator, SimulatorError, Stop};

/// Long enough for everything that a test waits for.
pub const SOON: Duration = Duration::from_secs(20);

/// A project with one circuit.
pub struct Bench {
    pub session: Arc<Session>,
    pub circuit: CircuitId,
    pub jobs: SimulationJobs,
    /// What the listener was told, in its order.
    pub heard: Arc<Mutex<Vec<SimulationReport>>>,
}

impl Bench {
    pub fn new(simulator: Arc<dyn Simulator>) -> Self {
        Self::with(sample(), simulator)
    }

    pub fn with(sample: Sample, simulator: Arc<dyn Simulator>) -> Self {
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
        let heard = Arc::new(Mutex::default());
        let news: Arc<Mutex<Vec<SimulationReport>>> = Arc::clone(&heard);
        let listener = move |report: &SimulationReport| news.lock().unwrap().push(report.clone());
        let jobs = SimulationJobs::new(Arc::clone(&session), simulator, listener);
        Self { session, circuit, jobs, heard }
    }

    pub fn start(&self, setup: TestSetup) -> Result<SimulationReport, SessionError> {
        self.start_by(Actor::Agent, setup)
    }

    pub fn start_by(&self, actor: Actor, setup: TestSetup) -> Result<SimulationReport, SessionError> {
        self.start_with(actor, Setup::Sent(setup.into()))
    }

    pub fn start_with(&self, actor: Actor, setup: Setup) -> Result<SimulationReport, SessionError> {
        self.jobs.start(SimulationRequest { actor, circuit: self.circuit, setup })
    }

    pub fn change(&self, edits: Vec<CircuitEdit>) {
        let commands = vec![Command::EditCircuit { circuit: self.circuit, edits }];
        self.session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None }).unwrap();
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

/// A simulator that takes its time, and writes down how long it might have taken at most.
pub struct Slow {
    answer: fn(&str) -> Run,
    given: Mutex<Vec<Duration>>,
}

impl Slow {
    /// For each run.
    pub const NEEDS: Duration = Duration::from_millis(30);

    pub fn new(answer: fn(&str) -> Run) -> Self {
        Self { answer, given: Mutex::default() }
    }

    pub fn given(&self) -> Vec<Duration> {
        self.given.lock().unwrap().clone()
    }
}

impl Simulator for Slow {
    fn run(&self, circuit: &str, longest: Duration, _: &Stop) -> Result<Run, SimulatorError> {
        self.given.lock().unwrap().push(longest);
        thread::sleep(Self::NEEDS);
        Ok((self.answer)(circuit))
    }
}

/// 1 kΩ from `VIN` to `OUT`, 1 µF from there to `GND`, and a controller at `OUT`.
pub fn sample() -> Sample {
    let sample = Sample::new().with("R", &["R1"]).with("C", &["C1"]).with("MCU", &["U1"]);
    let mut sample = sample
        .connect("VIN", &[("R1", "1")])
        .connect("OUT", &[("R1", "2"), ("C1", "1"), ("U1", "3")])
        .connect("GND", &[("C1", "2"), ("U1", "2")]);
    for (component, value) in sample.circuit.components.iter_mut().zip(["1k", "1u", ""]) {
        Arc::make_mut(component).value = value.into();
    }
    sample
}

/// With its value or the name of its model, and the nets at its pins from 1 on.
pub type Part<'a> = (&'a str, &'a str, &'a [&'a str]);

pub fn circuit(models: Vec<SimulationModel>, parts: &[Part]) -> Sample {
    let mut sample = Sample::new();
    sample.symbols.extend([transistor(), mosfet(), double_op_amp(), regulator()].map(Arc::new));
    sample.simulation_models = models.into_iter().map(Arc::new).collect();
    for (reference, value, nets) in parts {
        let symbol = match *value {
            "bipolar transistor" => "BC847",
            "mosfet" => "Q_NMOS",
            "op amp" => "LM358",
            // It has three pins of the same names.
            "driver" => "AMS1117-3.3",
            _ => &reference[..1],
        };
        sample = sample.with(symbol, &[reference]);
        for (index, net) in nets.iter().enumerate().filter(|(_, net)| !net.is_empty()) {
            sample = sample.connect(net, &[(reference, &(index + 1).to_string())]);
        }
        let model = sample.simulation_models.iter().find(|model| model.name == *value);
        let simulation = model.map(|model| {
            let mut copies = matching_pins(model, sample.symbol(symbol)).unwrap();
            // The second half of an op-amp is not used.
            copies.truncate(1);
            ComponentSimulation::given(model.id, copies)
        });
        let component = Arc::make_mut(sample.circuit.components.last_mut().unwrap());
        if simulation.is_none() {
            component.value = (*value).into();
        }
        component.simulation = simulation;
    }
    sample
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
        variation: None,
    }
}

/// 1 ms after 5 V are switched on.
pub fn switched_on() -> TestSetup {
    let mut setup = at_rest();
    setup.calculation = Calculation::OverTime { duration: quantity(5e-3), start: Start::FromZero, largest_step: None };
    setup.measurements[0].value = Reading::AtTime { time: quantity(1e-3) };
    setup
}
