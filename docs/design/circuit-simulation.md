# allsmith: circuit simulation, release 3 (design)

**Status:** Agreed, built as version 0.3.0 · **Last updated:** 2026-12-27 · **Builds on:** [release 1](cad-foundation.md) and [release 2](pcb-foundation.md) · **Details:** [circuit-simulation.components.md](circuit-simulation.components.md) · **Test spec:** [circuit-simulation.tests.md](circuit-simulation.tests.md)

Every ID means one thing across all three documents. Release 2 is still getting new entries, so the numbers here leave a gap and begin at R40, Q20, F40, D70, A300, S100, P10 and B50. What releases 1 and 2 say still holds unless this document changes it.

## Decision brief

**What will be built:** a user or an agent says what feeds a circuit and what to measure, and allsmith simulates it: voltages and currents at rest, over time and over frequency, also for swept values, temperatures and tolerances. The simulator is ngspice, which KiCad uses as well. It runs as a separate helper program, like the router.

**Order:** first an agent simulates a small circuit without the window (B50). Then honest results (B51), models (B52), saved test setups (B53), the window (B54, B55), sweeps and tolerances (B56, B57), KiCad (B58), own library and installer (B59).

**Decided:** D70 to D83, in three rounds of questions on 2026-12-27 (section 7).

**Accepted defaults:** A300 to A354, listed in the [details](circuit-simulation.components.md#accepted-defaults). These weigh most:

- A306: a net that nothing holds at a voltage is tied to ground through 1 GΩ and marked, because the simulator would otherwise report a plausible but made-up number.
- A301: results are not saved in the project. They are gone when it is closed.
- A319: digital and special parts inside models are refused. That rules out some manufacturers' models and 6 of KiCad's 18 simulation demos.
- A323: one simulation runs at a time, for 10 minutes at most.
- A327: when a KiCad project is saved, test setups are missing in it.
- A333: allsmith builds ngspice from its source instead of shipping the ready-made program, because that one needs a library that we may not be allowed to pass on.
- A353: with a model from a file, the state at rest is found in two ways, because the simulator can report a wrong one as a success.

**Waiting for the owner:** A355 to A455 (section 8), marked ASSUMED. They came up while building B52 to B59 and were decided as recommended, because the owner was away and had asked for that. Some change what was accepted before: A410 and A444 change A327, A411 with A412 widens A353, A337 takes `1g` as well, and A455 makes an exception from A351. These weigh most:

- A355: when a manufacturer's model only numbers its pins, somebody has to say which pin of the component each one is.
- A358: a model that ngspice would silently calculate wrong is refused.
- A398: over time, the simulator steps by another rule than usual, because its own invents oscillations after a jump.
- A368: a result is also outdated when a limit, a tolerance or the name of a net or of a part in it has changed.
- A438: when the simulator finds no step in time that is short enough, it calculates again less exactly, and the result says so.
- A377: a run that fails counts as not passed.
- A379: of tolerances, only the curves of the first run and of the outermost ones are kept.
- A410: a source that is drawn in a KiCad schematic becomes a source of the test setup "KiCad". Another test setup has no supply until somebody gives it one.
- A411: circuits with two or more amplifying parts are switched on from zero as well to find their state at rest, with a tiny push that no real circuit is without.

**Build vs. buy:** the simulator is adopted, not written (D71). Test setups, the filter for models, measurements and curves are our own, because no program offers them to agents together with the board.

**Top risks** (section 10): a result that looks exact but rests on a wrong or missing model; a model file that runs commands; manufacturers' models that ngspice cannot read.

## 1. Requirements

An engineer wants to know whether a circuit works before a batch of boards is ordered. Today that takes a second program, and the circuit has to be drawn there again. An agent that designs a circuit in allsmith cannot check its own work beyond the electrical rules. Release 3 lets both of them simulate the circuit where it is.

| ID | Requirement |
|---|---|
| R40 | A user can simulate a circuit and gets its voltages and currents: at rest, over time and over frequency |
| R41 | A user can keep test setups with a circuit: what feeds it, what loads it, what is calculated |
| R42 | A user can give a component a simulation model, from a manufacturer's file or from values of the data sheet |
| R43 | A user sees with every result what it rests on: parts left out, generic models, nets that nothing holds |
| R44 | A user can have things measured and gets told whether they stay within limits |
| R45 | A user can sweep one value or the temperature |
| R46 | A user can find out what the tolerances of the parts do to a measurement |
| R47 | A user can look at curves: choose nets, zoom, read values, compare with the run before, export the numbers |
| R48 | A user can open KiCad projects with their simulation data and save the models back |
| R49 | A user can keep the model of a part in the own library |
| R50 | An agent can do all of this through typed tools, attached or headless. It can add new parts to the own library, but replace none (D51, D62) |

Rules of releases 1 and 2 that hold here too, and that the tests cite: a crash never loses work (Q1), a failed save never damages a project (Q5), KiCad's projects open and save (R25), projects are text files that are upgraded when opened (R9, D19, A24), broken items are kept and marked (R3, D14), every change can be undone (R10), stale agent edits are refused (R14, D20), scripts reach only their tools (D15), agents stay in the project folder (A19), nothing is overwritten without asking (A13), text for spreadsheets is made harmless (A157), licences are shipped (A97), what KiCad has and we lack is listed (D48), the structure is checked by tests (D56).

| ID | Quality attribute |
|---|---|
| Q20 | A circuit with 300 components over 20,000 time steps shows its result within 5 s |
| Q21 | A simulation stops within 1 s. When the simulator hangs or crashes, neither project nor app is affected |
| Q22 | Nothing in a model, a project or a test setup can start a program, reach the network, or touch a file outside the simulator's temporary folder |
| Q23 | KiCad's simulation demos that we can run give the same voltages as in KiCad, within 1 % |
| Q24 | A curve of a million points can be zoomed, with a new picture within 0.1 s |

**Non-goals (A300):** voltage drop and current in the board's copper, impedance, interference, heat, firmware of microcontrollers, digital logic and digital parts inside models, noise and distortion, IBIS models, combining two kinds of variation in one run, saving results in the project, editing models as text in the window, macOS and Linux.

**Constraints:** the stack and rules of releases 1 and 2, GPL-3, a solo developer with AI agents.

## 2. Verified facts and findings

"Measured" means on the development computer on 2026-12-27, with the official Windows version of ngspice 47 where nothing else is said.

| ID | Fact | Consequence |
|---|---|---|
| F40 | [ngspice 47](https://ngspice.sourceforge.io/news.html) came out in August 2026. Its [Windows version](https://sourceforge.net/projects/ngspice/files/ng-spice-rework/47/) has a program that runs without a window: circuit file in, result file out, exit code 0 or 1. A capacitor charging through a resistor gave 3.1606 V after 1 ms, which is the calculated value (measured with the copy in KiCad 10.0.8) | It runs like the router: one process per run, files in a temporary folder |
| F41 | 300 components over 20,000 steps: 0.7 s, and a result of 25 MB in binary form. As text it took 1.9 s and 76 MB. Starting takes about 0.05 s. A switching converter over 1,000 periods: 0.6 s and 127,000 steps (measured) | Q20. Binary results. Many short runs one after the other are fast enough for tolerances |
| F42 | A net without a path to ground got 5 V with exit code 0, and only a line in the log hinted at it (measured) | allsmith looks for such nets itself (A306) |
| F43 | A command inside a circuit or model file is run when the file is loaded: a test file made ngspice start a program (measured). The manual names [more ways](https://ngspice.sourceforge.io/docs/ngspice-html-manual/manual.xhtml): the model types `d_process` and `d_cosim` start programs, `filesource`, `d_source` and several commands read or write files | Only known statements are passed on (A319), and the files of ngspice that contain `d_process`, `d_cosim` and `d_source` do not ship. Our own build has no `filesource` either, and none of the functions that start programs (A333) |
| F44 | In a Windows job that allows one process, the same command could not start anything (measured). The program names no network library | A second barrier behind the filter (A324) |
| F45 | Of KiCad's 22,911 symbols, 361 have a model, own or inherited. 41 of them are sources and other symbols made for simulation only, and all others are generic: no part has the numbers of its data sheet (measured) | Models are the main work (D74), and generic ones are named as such (R43) |
| F46 | The 26 model files in KiCad's demos, among them some from Analog Devices, Texas Instruments and STMicroelectronics, consist almost entirely of `.model`, `.subckt`, `.param` and 17 kinds of elements. 32 of their 774 element lines are digital or special parts (measured) | The list of allowed statements (A319) |
| F47 | Words of PSpice and LTspice such as `VSWITCH` and `if()` failed, and worked with the setting `ltpsa` (measured) | The setting is always on |
| F48 | Two models with the same names inside gave the right values when each was wrapped into a part of its own; checked against a calculation by hand (measured) | Each model is wrapped. That alone is not enough, see F56 |
| F49 | The ready-made program does not start without `libomp140.x86_64.dll`, `sndfile.dll` and `samplerate.dll` (measured). The first is signed by Microsoft, and it is not settled whether it may be passed on | We build it ourselves, without parallel computing and sound (A333, P10) |
| F50 | ngspice is under [modified BSD, with parts under LGPL-2, GPL-2 or later, MIT and others](https://tracker.debian.org/media/packages/n/ngspice/copyright-47ds-1) | It ships as a separate program with its licences and its source (A97, D26) |
| F51 | From a folder whose path has letters outside the system's code page, ngspice finds neither its start-up file nor its additional models (measured) | The same limit as the router has (A243, A331) |
| F52 | KiCad's command line writes circuits for ngspice. Of its 18 simulation demos, 11 need nothing that A319 refuses, 6 contain digital or special parts, and one cannot be exported by KiCad itself (measured) | Contract tests compare with ten of those 11. In the last one, `royer1`, a text couples the coils, which is only listed (A413) |
| F53 | Of 30 models from six manufacturers (onsemi, Texas Instruments, Infineon, Vishay, EPC, Bourns), chosen before the first was tried, 19 gave a working point that fits the data sheet under A319 as it stands, and 25 with A350 to A353: all 4 diodes, 11 transistors, 4 amplifiers and 4 regulators, but only 2 of 7 converters. Of the other five, one lacks a diode in the manufacturer's own file, one needs `LAPLACE`, and three gave no output voltage in the test circuit (measured). All 15 chips are from Texas Instruments: the other makers of chips that were tried refuse automated downloads, did not answer, want a licence accepted, or their files were not found | A350 to A352, A354. The models stay out of the repository, because their licences often forbid passing them on |
| F54 | With the setting `ltpsa` (F47), ngspice continues `exp(x)` as a straight line above x = 14, without a word in the log (its source, `ptfuncs.c`). A silicon carbide diode of Infineon came out at 655 million volts instead of 1.49 V, with exit code 0, and the resistance of a transistor of EPC was 5 % too high. The simulator of KiCad does the same with this setting: in its converter demo, a transistor raises e to 112, and the voltages come out up to 1.5 % lower than with an exact function (measured) | The reader writes `exp` in another form (A351). T-E2E-27 gives KiCad's simulator an exact one for this demo |
| F55 | The state at rest can be wrong with exit code 0. An OPA333 with a gain of 10 gave 0.526 V instead of 1.000 V, and an LM358 found no state at all. Switched on from zero, both gave the right value after 20 ms, and with 24 other parts both ways agreed within 1 % (measured). A TPS7A20 that stayed off had another reason, F61 | A353 |
| F56 | Two wrapped models that both contain a part with the same name can still get in each other's way: when its values stand in another order in one of them, ngspice gave 25 V instead of 20 V, with exit code 0. When its pins differ, it ends with an error (measured). Files of Texas Instruments and Infineon have such parts | The names of parts inside a model become unique in the simulator's text (A359) |
| F57 | Besides `exp` (F54), ngspice reads more forms of PSpice in another way, without a word: `PWR(-2,3)` gives -8 instead of 8, `10A` becomes 1e-17, `TABLE` goes on in a straight line beyond its last point, and a value of the file that is called `E` is replaced by its own (measured) | A356, A357, A358 |
| F58 | ngspice puts the text of a function where it is called, and only then the values: with `a=10`, `f(x)=a*x` and `g(a)=f(a)`, `g(5)` is 25 instead of 50. It also adds 1e-32 to every divisor, so dividing by less than about 1e-28 is wrong (measured) | The first is refused (A386). Nothing is done about the second, because such divisors hardly occur |
| F59 | Of the 90 files behind F53, the finished reader lets 4,778 models through and refuses 63. The same 25 of 30 models give a working point as in F53, and the slowest file takes 0.1 s (measured) | A319 is wide enough with A350 to A359 |
| F60 | With its usual rule for steps in time, ngspice can let a voltage go up and down from step to step for good after a jump, without a word. A coil of 10 µH beside 1 kΩ made 759 turns within 20 ms instead of one, and a flasher with two transistors 943 edges instead of 28. With `method=gear` neither did, but then a voltage shoots over its end by 1 % after a jump. With `trtol=1` as well, that is 0.1 %, for up to 30 % more steps. Of the 25 models of F59, 23 work with it at once. The converters UCC28C43 and LM2596 need the second try of A438, and the LM2596 took 87 s in the finished program (measured) | A398 |
| F61 | A PSpice switch whose resistance is higher when it is on comes out wrong: between its two limits and at them, ngspice takes the higher one, and worked by a current such a switch never changes (its source, `pswitch/cfunc.mod`, and measured). The output of a TPS7A20 rests on one that settles at its limit, so it gave 3.3 V or 0 V by luck. Written with both ends exchanged, the switch is right, and the TPS7A20 came on in each of 18 tries. No such switch goes below 1 mΩ, and one worked by a current follows another curve between its limits than in PSpice | A399. Nothing is done about the last two: values below 1 mΩ stand for ideal switches, and a switch passes its limits quickly |
| F62 | ngspice writes "singular matrix" into its log whenever one attempt at a step in time fails, and then tries again with an eighth of the step. It gives up only with "Timestep too small" (its source, `dctran.c`). One of 28 models of manufacturers, Infineon's IDH06G65C5, was solved rightly and refused because of that line (measured) | When a calculation begins from zero and has a result, the line does not count (T-RAW-04). At rest it does |
| F63 | A circuit can have several states at rest, and one of them is a balance in which no real circuit stays, because the smallest difference grows. For every pair of equal transistors that was tried, 9 of them with models of manufacturers, ngspice gave that balance as the state at rest, with exit code 0 and without a word. Switched on from zero, plain transistors stay in it as well: the simulator knows no noise, and when a step is longer than a transistor takes to react, the difference fades instead of growing. With a push of a few nanoamperes at each net and steps that begin with a millionth of a millionth of the time, 46 plain circuits came out right for each time from 20 ms to 2000 s. Of the 9 pairs, 3 can follow such short steps and 5 more those that begin with 10 ns. The last one leaves the balance without a push (measured) | A411 |
| F64 | What looks like a state at rest can be a slow circuit that has hardly begun. 10 µF that lose their charge through 1 MΩ change by 0.2 % in 20 ms. Looked up near those voltages, the simulator finds the state that it will come to. A run takes about 0.1 s, however long its time is, and a circuit that swings keeps its swing while a slow one does not (measured) | A412 |
| F65 | A diode that blocks passes the same current at each voltage in ngspice. When all four of a rectifier block, nothing decides which voltage the side of the mains has, and the simulator gives up in the middle of the calculation. 40 of 260 rectifiers with diodes and LEDs of data sheets did. With a capacitance of 1 pF all ran, but converters with coils needed up to 75 times as many steps, because coil and capacitance then swing at tens of megahertz. With a leakage of 1e8 times the resistance forwards or more, all ran without more steps and with the same voltages (measured) | A416 |
| F66 | Given the same text, options and steps, the ngspice 46 of KiCad 10 and our ngspice 47 agree within 0.03 % at each net in 9 of the 11 demos of F52. In the tenth, that is so for all sources but those of noise and one with frequency modulation. The last one was stopped after 5 minutes. KiCad's own steps can be coarse: a demo with 17 of them per period of the mains is 3 % off (measured) | Contract tests give both the same steps (T-E2E-27) |
| F67 | All 1,224 words in the source of ngspice were tried as names in 27 kinds of statements. Values with 17 names that A357 did not have came out wrong: with `VAR`, `VEC`, `SQR`, `GAUSS`, `UNIF` and three others it calculates with 0 or gives up, with `T_ABS` it takes another value, and with `LAST`, `AC`, `TC`, `OFF`, `PRINT`, `SAVE` and two others it gives up. A net `GND` that is no pin counts as 0 V, and a value `GND` within another value as 0 (measured) | A357 is widened, A435 |
| F68 | With the settings of F60, the simulator can give up with "Timestep too small" where small capacitances make its steps shorter and shorter. The controller UCC28C43 of F59 did so after 66 µs, and the converter of a KiCad demo after 1.5 ms. When it may be wrong by 1e-12 C at a charge instead of 1e-14, both run through with the right values. Of 160 random circuits around that controller, 121 gave up. 1e-12 C got 104 of these through, and 1e-11 C another 16. Three other converters gave up with each of 8 settings. A voltage that jumps by 1 V about 500 times made it give up in 8 of 8 circuits with 10 fF or more. With 1e-12 C none of them gave up as far as 0.1 pF, and 1 pF needed 1e-11 C. Against exact solutions, the voltage stays within 0.3 % as long as the charge that moves is at least as large as what may be wrong. Right after a jump of 0.1 V at 1 pF, where it is smaller, the voltage is wrong by up to 2.8 % and 6.8 % of the jump instead of 0.9 % (measured) | A438 |
| F69 | The ngspice 46 of KiCad 10 puts single points where no voltage can be. In a circuit of resistors, a transistor switches 12 V while its gate rises by 5 V in 10 µs. In 21 of 108 runs, one point of the drain was between −0.1 V and −5.8 V, and those beside it were right. With edges of 50 µs and 100 µs there was none in 60 runs. Our ngspice 47 had none in 171 runs of that circuit and 600 of others like it (measured) | T-SEAM-68 has edges of 50 µs. A spike that only KiCad shows for a saved project is no mistake of the export |
| F70 | Transistors made of gallium nitride conduct like `log(1+exp(x))`, with an x of 100 and more. With the setting of F54, ngspice makes 16.83 of it for x = 30, 18.59 for 111.8 and 19.66 for 300. With `exp` written as in A351 it was 30.0, 83.49 and 85.40, so the transistor of KiCad's converter demo conducted a quarter too little, and the voltage at its exit came out as 248.10 V instead of 248.22 V. In 95 files with `exp`, a logarithm has it in one form only: a number plus `exp`. Written as in A455, nothing is lost in 60 random circuits around five real parts, and twelve of them take 19 s instead of 66 s (measured) | A455 |

**Findings in existing code**

| Finding | Consequence |
|---|---|
| Starting, limiting and stopping a helper program, and its temporary folder, are private to [router-client](../../crates/routing/router-client/src) | They move into a crate of their own, HelperProcess, which the router then uses too. Nothing is rewritten. The geometry worker keeps its own way, because it runs all the time and talks over pipes |
| Symbols from KiCad's libraries lose their `Sim.*` fields ([raw.rs](../../crates/library/kicad-format/src/symbol/raw.rs)) | They become models (B58) |
| An opened KiCad schematic keeps `Sim.*` as plain fields without meaning, and drops the mark "exclude from simulation" without listing it ([placed.rs](../../crates/library/kicad-format/src/schematic/placed.rs)) | Both are understood from B58 on |
| The window has no charts, and no library for them | Curves are drawn by our own small component. What it gets is already thinned out (A312) |
| Agents' tools know one kind of long job, that of the router ([routing.rs](../../crates/agent/agent-tools/src/catalog/routing.rs)) | Simulation follows the same pattern: start, wait, stop |

## 3. Architecture

**Processes:** those of release 2, plus `ngspice`. The process that hosts the session starts it once for each run.

| Subsystem | Component | Status | Tier | Responsibility | Serves | File | Tested alone with |
|---|---|---|---|---|---|---|---|
| Processes | HelperProcess | new | Full | Runs a helper program within limits | Q21, Q22 | `crates/processes/helper-process` | small programs of Windows, a temporary folder |
| Documents | ElectronicsModel | modified | Pure | Defines test setups and simulation models as documents | R41, R42, R44 | `crates/documents/electronics-model` | nothing, plain values |
| Documents | DocModel | modified | Pure | Carries the models in a project | R41, R42 | `crates/documents/doc-model` | nothing, plain values |
| Circuits | CircuitDrafter | modified | Pure | Gives a part that is placed the model it comes with | R42, R49 | `crates/circuits/circuit-drafter` | circuits built in memory |
| Library | ModelReader | new | Pure | Lets only harmless statements of a model file through | R42, Q22 | `crates/library/model-reader` | nothing, plain text; ngspice for the formulas it writes anew |
| Library | ModelMaker | new | Pure | Turns values of a data sheet into a model | R42 | `crates/library/model-maker` | plain values, ModelReader; ngspice for the curves of its models |
| Library | KicadFormat | modified | Pure | Translates KiCad's simulation data | R48, R42 | `crates/library/kicad-format` | text of KiCad files, ModelReader, ModelMaker; KiCad itself for the comparison |
| Library | PartLibrary | modified | Full | Finds and keeps parts with their models | R49, R42 | `crates/library/part-library` | a small library in a temporary folder |
| Storage | ProjectStore | modified | Full | Keeps the models safely | R41, R42, R48 | `crates/storage/project-store` | a temporary folder |
| Session | Session | modified | Full | Applies changes to models and test setups | R41, R42, R49 | `crates/session/session` | a project folder and a library that live in memory |
| Simulation | DeckWriter | new | Pure | Writes a circuit in the simulator's language | R40, R43, R45 | `crates/simulation/deck-writer` | circuits built in memory |
| Simulation | RunPlanner | new | Pure | Decides which runs a test setup needs | R45, R46 | `crates/simulation/run-planner` | nothing, plain values |
| Simulation | CurveReader | new | Pure | Reads the simulator's results | R40 | `crates/simulation/curve-reader` | bytes written by the test |
| Simulation | CurveMeter | new | Pure | Measures curves | R44, R46, R47, Q24 | `crates/simulation/curve-meter` | curves built in memory |
| Simulation | SimulatorClient | new | Full | Supervises the simulator program | R40, Q21, Q22 | `crates/simulation/simulator-client` | a program that plays ngspice; the real one for one circuit |
| Simulation | SimulationJobs | new | Full | Leads a simulation from start to result | R40, R43, R46, Q20, Q21 | `crates/simulation/simulation-jobs` | a simulator that is played, a session in memory |
| Routing | RouterClient | modified | Full | Uses the shared way to run a helper program | Q21 | `crates/routing/router-client` | a program that plays the router |
| Agent | AgentTools | modified | Full | Offers simulation to agents | R50 | `crates/agent/agent-tools` | a session in memory, a simulator that is played |
| Agent | McpServer | modified | Compact | Ends a simulation when its client goes away | R50, Q21 | `crates/agent/mcp-server` | a client over real pipes, a project in a temporary folder |
| Desktop | AppShell | modified | Compact | Carries simulations between window and jobs | R40, R47 | `apps/desktop/src-tauri` | the app without its window |
| Desktop | SimulationUI | new | Compact | Shows test setups and curves | R40, R41, R43, R44, R45, R46, R47 | `apps/desktop/src/features/simulation` | a backend that is played (`src/dev`) |
| Desktop | CircuitUI | modified | Compact | Gives components their models by mouse | R42, R47 | `apps/desktop/src/features/circuit` | a backend that is played (`src/dev`) |
| Desktop | PanelsUI | modified | Compact | Lists the models of a project | R42 | `apps/desktop/src/features/panels` | a backend that is played (`src/dev`) |

Two more crates are no components of their own, because several components share what they hold. `crates/documents/simulation-state` has the types for curves, measurements and what a result rests on, as `electronics-state` does for the checks. `crates/shared/csv-table` writes tables in which a spreadsheet finds nothing to run (A157), for FabricationWriter, which had this to itself before, and for SimulationJobs. Tests lie in the crate's `tests/<name>/`, or beside the code of the window.

```mermaid
flowchart LR
  subgraph Desktop
    SU[SimulationUI] --> SH[AppShell]
    CU[CircuitUI] --> SU
  end
  subgraph Agent
    M[McpServer] --> AT[AgentTools]
  end
  subgraph Simulation
    SJ[SimulationJobs] --> DW[DeckWriter]
    SJ --> RP[RunPlanner]
    SJ --> SC[SimulatorClient]
    SJ --> CR[CurveReader]
    SJ --> CM[CurveMeter]
  end
  subgraph Library
    MR[ModelReader]
    MM[ModelMaker]
    KF[KicadFormat] --> MM
    KF --> MR
  end
  subgraph Processes
    HP[HelperProcess]
  end
  SH --> SJ
  AT --> SJ
  M --> SJ
  SJ --> S[Session]
  S --> MR
  DW --> MR
  DW --> MM
  SC --> HP --> NG[(ngspice)]
  RC[RouterClient] --> HP
```

**Flows**
- R40: SimulationUI → AppShell, or AgentTools → SimulationJobs → Session (one version of the circuit) → RunPlanner → DeckWriter → SimulatorClient → HelperProcess → ngspice; back through CurveReader → CurveMeter → SimulationJobs
- R41: SimulationUI → AppShell, or AgentTools → Session → DocModel → ElectronicsModel → ProjectStore
- R42: CircuitUI → AppShell, or AgentTools → Session → ModelReader (a file) or ElectronicsModel (values) → DocModel; used by DeckWriter → ModelReader, ModelMaker; listed by PanelsUI
- R43: DeckWriter → SimulationJobs → SimulationUI, AgentTools
- R44: CurveMeter → SimulationJobs → SimulationUI, AgentTools
- R45, R46: SimulationJobs → RunPlanner → one DeckWriter and SimulatorClient per run → CurveMeter
- R47: SimulationUI → AppShell → SimulationJobs → CurveMeter (thinned curves), or a file with numbers
- R48: Session → ProjectStore (files) → KicadFormat → ModelReader; when saving, KicadFormat → ModelMaker
- R49: SimulationUI or CircuitUI → AppShell, or AgentTools → Session → PartLibrary → KicadFormat; placed again by CircuitDrafter
- R50: agent program → McpServer → AgentTools → Session, SimulationJobs

**Seams**

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S100 | SimulationJobs → Session | call | a view: circuit, nets, symbols, models | NOT_FOUND | T-SEAM-60 |
| S101 | DeckWriter → ModelReader | call | read_again(text) before each run, names of its own for each model | MODEL_REFUSED, nothing is run | T-DECK-16, T-DECK-18 |
| S102 | DeckWriter → ModelMaker | call | lines for a described model | none, checked input | T-SEAM-61 |
| S103 | SimulatorClient → HelperProcess | call | folder, start with limits, wait, stop | SIMULATOR_UNAVAILABLE, SIMULATOR_FAILED | T-SEAM-62 |
| S104 | SimulatorClient → ngspice | child process, files | circuit file in, binary results and log out | ended after its time, typed error | T-SEAM-62 |
| S105 | RouterClient → HelperProcess | call | folder, start with limits, wait, stop | ROUTER_UNAVAILABLE, ROUTER_FAILED | T-ROUTER-10 |
| S106 | Session → ModelReader | call | read(text) when a model is added | MODEL_REFUSED with the line, no change | T-SEAM-63 |
| S107 | AgentTools → SimulationJobs | call | start, wait, stop, result, curves, export | structured tool error | T-SEAM-64 |
| S108 | McpServer → SimulationJobs | call | finish when the client is gone | the simulator is ended | T-MCP-10 |
| S109 | AppShell → SimulationJobs | call, events | start, stop, result, curves, export | error shown beside the setup | T-SEAM-65 |

The seams inside Library, Simulation and Desktop stand in the [details](circuit-simulation.components.md). Seams of release 2 that carry more than before: S29 (setups and models), S44 and S45 (simulation data of KiCad), S43 (a part with its model), S65 (models of components).

**Repository layout**, with what release 3 adds:

```
crates/
  1  processes/   helper-process
     shared/      csv-table
  2  documents/   simulation-state
  5  library/     model-reader  model-maker
  7  simulation/  deck-writer  run-planner  curve-reader  curve-meter  simulator-client  simulation-jobs
apps/desktop/src/features/   simulation
scripts/           fetch-simulator.ps1   (a fixed version, checked by hash, built and cut down)
```

`simulation/` stands beside `routing/`, so neither can use the other. `processes/` is at the bottom, because both of them need it.

**Wired together in:** `apps/desktop/src-tauri/src/app.rs` for the app and `crates/agent/mcp-server/src/main.rs` without a window, as before.

**Where a change goes:**
- Another kind of data sheet model: `crates/library/model-maker`, and the values it takes in `crates/documents/electronics-model`.
- Another measurement: `crates/simulation/curve-meter`, and its name in `electronics-model`.
- A statement that manufacturers use and we refuse: `crates/library/model-reader` and nothing else.
- Another simulator: `deck-writer`, `curve-reader` and `simulator-client`.

## 4. Components

The card of each component, the seams inside a subsystem and the words we use: [circuit-simulation.components.md](circuit-simulation.components.md).

## 5. Key flows

In [circuit-simulation.components.md](circuit-simulation.components.md#key-flows): a simulation from start to result, and a manufacturer's model that is added to a component.

## 6. Security and errors

- **New untrusted inputs:** model files, model text from agents, simulation data in KiCad projects, model files in a project that was edited by hand, results of the simulator.
- **Three barriers for models:** ModelReader passes on only statements it knows, when a model is added and again before each run (S101). DeckWriter writes everything else itself, with neutral names and its own numbers. HelperProcess allows one process, an almost empty environment and one temporary folder, and our build of ngspice cannot start programs at all (A333). Each barrier is tested without the others.
- **Paths:** a model is stored as text in the project. A path to a file is used once, when it is added: by an agent only inside the project folder, from a KiCad project only inside its folder or KiCad's own library.
- **Text from model files** reaches agents only in data fields, and the window shows it as text.
- **Errors** are typed codes with their causes: SETUP_INVALID (field), MODEL_REFUSED (line), PINS_UNMATCHED (names), NOTHING_TO_SIMULATE, TOO_MANY_STEPS (what would fit), NO_SOLUTION (nets, components or sources, and the time), SIMULATOR_BUSY, SIMULATOR_UNAVAILABLE, SIMULATOR_FAILED. Messages contain no path of the user's computer.
- The log names durations, sizes and error codes, never circuits or models.

## 7. Decisions

| ID | Decision | Consequence |
|---|---|---|
| D70 | Circuit simulation is no longer a non-goal. It becomes release 3. The rest of A163 stays | A163 and the list in `CLAUDE.md` changed. On 2026-12-27 the owner had it begun at once, on the branch of release 2, instead of after 0.2.0 |
| D71 | The simulator is ngspice. It ships with allsmith and runs as a separate program | Works without KiCad, also headless. About 7 MB more on disk |
| D72 | Supplies, loads and what to calculate are a test setup. It is saved with the circuit and refers to nets by name. A circuit can have several | Schematic, board and bill of materials stay free of parts that exist only for a test |
| D73 | A component without a model is left out. Every result names those components and marks their nets | A load in the test setup can stand in for them |
| D74 | Models come from files or from values of a data sheet, added by user or agent. allsmith checks every line, and each result says where a model comes from | ModelReader, ModelMaker |
| D75 | After a change of the circuit, old curves stay and are marked as outdated. Nothing is simulated without being asked | Each result knows which circuit it belongs to |
| D76 | A measurement can have a lowest and a highest value. The result says passed or failed. That blocks nothing | Limits are not problems in the sense of the checks |
| D77 | Models, their files and drawn sources of a KiCad project are taken over, and models are written back. Test setups have no place in KiCad and are listed | KicadFormat |
| D78 | A part that is added to the own library takes its model along | Agents can add a new part with its model, but replace none (D51, D62) |
| D79 | Besides at rest, over time and over frequency: one value can be swept, the temperature too, and tolerances can be tried out | RunPlanner; a simulation is a list of runs |
| D80 | Tolerances can be tried in two ways, chosen in the test setup. "Extremes" finds out which way each part pushes a measurement, then sets all to their worst side. "Random" shows the usual spread | Two stages of runs for the first |
| D81 | The test setup gives tolerances by kind of part, and a component can have its own in the field `Tolerance`. What has neither does not vary, and the result says how many those are | No tolerance is made up |
| D82 | An agent can send a test setup along that is used once and not saved. Saving one is a change like any other | Trying something out leaves no undo steps |
| D83 | The latest result of a saved test setup is shared: user and agents see the same one, with who started it. Results of setups that were sent along belong to that agent | SimulationJobs keeps results by test setup |

## 8. Assumptions

The owner has accepted A300 to A354 on 2026-12-27. They stand in [circuit-simulation.components.md](circuit-simulation.components.md#accepted-defaults), and the brief names those that weigh most. A new default stands here, marked ASSUMED, until the owner has confirmed it.

**ASSUMED:** A355 to A455. They came up while building B52 to B59 on 2026-12-27 and are built this way. The owner was away and had asked to go by the recommendations. Each can be changed later without touching saved projects.

**Models of components**

| ID | Default |
|---|---|
| A355 | When a model only numbers its pins, these numbers do not count as those of the component, because manufacturers often count in an order of their own (narrows A320). Somebody has to say which pin is which. Names match by themselves, also those that mean the same, such as `VCC` and `V+`, or `K` and `Cathode` |
| A356 | The reader writes these forms the way PSpice means them, because ngspice silently calculates something else (F57; goes on from A351): `PWR(x,y)` is the size of x to the power of y, and `PWRS(x,y)` keeps the sign of x. Letters behind a number give its size as in SPICE (`100uF`, `1MEGOHM`), and its unit goes. `TABLE` stays at its first and last point (A436). `^` between two conditions means "one of them, but not both", everywhere else a power |
| A357 | When a file calls a value, a net or an element E, PI, VT, TEMP, TEMPER, TIME, HERTZ, VALUE or TABLE, the name gets a `_` at its end, because ngspice would put its own value there. So does a value that is called like a function of the simulator or like another of its words (F67). So a pin can appear as `TEMP_` |
| A358 | A `.model` of a resistor, capacitor or inductor with a factor other than 1 is refused, because ngspice takes the factor for the value |
| A359 | In the simulator's text, the parts inside each model get names that occur nowhere else (F56). In the project they keep theirs |
| A360 | From a file with several models, the one that is named is taken, or the only one that is not a piece of another. Otherwise the refusal lists them |
| A361 | A model that is added without a number it needs (A352) is MODEL_REFUSED, naming that. A number for something the model does not know is INVALID_ARGS, naming what it knows |
| A362 | The same model is never kept twice in a project. When a component gets another model, a data sheet model that nothing uses any more is deleted in the same step, because its values can be given again. A model from a file stays, and so does the generic one that a part of the library has brought along (A322). Both can be chosen again |
| A363 | A data sheet model is called as somebody says, otherwise like the value of the first component, or like its reference. "Also for all alike" (A321) means the same symbol and the same value |
| A364 | Whoever states the pins names every pin of the model once, also those that stay open. An open pin gets 1 GΩ to 0 V. A component of which nothing is connected is not simulated |
| A365 | A component whose model is missing in the files of the project is marked with a warning. That blocks no export |
| A366 | A circuit has at most 200 test setups. A model in the project has at most 4 million characters and 1,000 numbers that were given with it |
| A386 | What can be read in two ways is refused: a number such as `4K7` or `5d3`, a formula such as `a<b<c`, a name that would mean something else where it is used than where it is written, and two models of the same name in a file. Capitals make no difference |
| A387 | Besides A319 and A354, these are refused: `FREQ`, `SDT`, `SFFM`, charges given with `Q=`, variants with `AKO`, tolerances with `DEV` and `LOT`, ideal diodes, soft switches, MOS models of other levels than 1, 2, 3, 7, 8, 14, 49 and 54, nets that are the same in the whole circuit, and a part that is called with other nets or values than it has |
| A388 | A model with all that it uses has at most 2 MB, 9 parts within one another, 100 brackets within one another, 100 functions that call each other, 100,000 characters in a statement and 100 in a name. All models of a file have at most 32 MB together, counting all that the reader writes for them on the way. Real files need up to 6 times their own size, and a file of 2 MB that is made to keep the reader busy does so for up to 1.4 s (measured). What a model does not use is dropped, and what several of its parts use is copied into each |
| A389 | `mfg=` and `type=` in a `.model`, and starting voltages outside of parts, are left out and listed. A bare `.model` of a resistor, capacitor or inductor needs the number `value`, because it only says how a value changes |
| A399 | A switch whose resistance is higher when it is on is written the other way round, which describes the same switch (F61) |
| A401 | Every value of a data sheet model is from 1e-15 to 1e15, or 0 where that makes sense. Real parts are far inside, and beyond it a calculation could become infinite |
| A400 | The comments directly above a model and below its first line are shown when somebody has to say which pin is which: at most 40 lines of 200 characters. They get neither into the project nor to the simulator |
| A435 | A net called `GND` inside a model is 0 V when it is no pin of it, as in KiCad's simulator, LTspice and most others. PSpice takes it for a net of the model's own. None of the 90 files of P11 has one, but KiCad's demo of an audio amplifier does. A function with such a net is refused, and so is a part or model of that name |
| A436 | The points of a `TABLE` are numbers or names of values, also when the table is a source (`E1 a b TABLE {…} = …`), for which ngspice has a form of its own that rounds the corners. Numbers that fall are refused. When values that somebody sets make the points fall, the simulation fails and says which model it is. Before, it calculated nonsense without a word |
| A437 | `AC` at a source inside a model is left out, because over frequency only the input of the test setup has a signal. Otherwise the curves would show the sum of both and not the gain |
| A454 | `//` begins a comment, like `;`, anywhere on a line but within quotes, as in ngspice. KiCad's own model file has one |
| A455 | Goes on from A351. `log(c+exp(x))` with a number or a name as `c` is written as `if(x>0, x+log(1+c*exp(-x)), log(c+exp(x)))`, which is the same and exact for every x (F70). `exp` stands there as a power of e. Everywhere else `exp` keeps the straight line above 80, because beyond it the simulator would need a step for each unit of x |
| A416 | Where the values of a data sheet (A318) leave something open, a model does what usual parts do. Diodes: at a hundredth of the current the voltage is still 70 %, for LEDs 80 %. It falls by 2 mV per kelvin, breakdown begins at 1 % of the forward current, and the capacitance is the one without voltage. A diode or LED that blocks has 1e8 times its resistance forwards (F65). Zener diodes: 0.75 V forwards at the Zener current, no change with temperature. Bipolar transistors: gain and base voltage count at 5 V, 100 V Early voltage, 150 MHz transit frequency, and above 2 V several junctions in a row as in a Darlington. MOSFETs: the threshold counts at 250 µA, the whole input capacitance lies between gate and source, a diode leads from source to drain, and off they have 1e11 times their on-resistance, but at most 1 GΩ |
| A417 | The same for chips and the rest. Op-amps: a gain of 100 dB, no input current, an offset of 1 µV, and an output that keeps its distance to the supply. Comparators: they work from 1 V on, and a push-pull output is equally strong both ways. Regulators: 0.2 % less at the highest current, a limit at 1.02 times it, a dropout that goes with the current, 1 MΩ backwards. A resistance of 0 is left out in batteries and capacitors and counts as 1 mΩ in coils, fuses and closed switches. An open switch has 1e12 Ω |

**State at rest**

| ID | Default |
|---|---|
| A367 | In detail for A353: voltages below 10 µV and held nets do not count when the two ways are compared. When the simulator cannot work out how the circuit is switched on, the state that it has found counts, and the result calls it unconfirmed. Over time, "from the state at rest" begins at the state that counts. With several runs, the least certain state of all is shown |
| A411 | Goes on from A353: the second way is also taken when at least two amplifying stages take part, because then a circuit can have several states at rest (F63). An op-amp, a comparator, a switch from a file and a whole part from a file count as two stages, a transistor or a regulator as one. When there are two such parts or more, they get a push of a few nanoamperes, and a MOSFET without a given capacitance the least that real ones have. Which side of two equal halves comes on is chance in reality and decided by the push here |
| A412 | Changes the times of A353: everything stays switched on for 20 ms, then ten times as long, up to 2000 s, until the voltages hold still. A state that the simulator does not find near those voltages gets more time as well (F64). A circuit that still moves after 2000 s, or that takes the computer longer than 60 s for one of these times, has an unconfirmed state at rest. One that swings without end has none, and the error says so. When the steps on the way there get too short, the last try is less exact (1e-12 C, as in A438). Nobody is told, because only the state where it ends counts, and that one is still compared with what the simulator finds there |

**KiCad**

| ID | Default |
|---|---|
| A410 | Changes A327: a source that is drawn in the schematic becomes a source of the test setup "KiCad", with the name of its component and at its pins (`V1.1`, `V1.2`), when a test setup can hold it: constant, sine, pulses or points. The component is then left out on purpose. The setup also comes without a command, and then calculates at rest. Other sources, such as exponential ones, sines that fade and formulas, stay components with a model. Noise, random and modulated sources are listed instead, because ModelReader takes only pulses, sines, exponential curves and points. Saved for KiCad, a source of the setup that belongs to a component becomes KiCad's own again, as it is in the first test setup that does not sweep it. Its inner resistance has no place there and is listed. So a second test setup has no supply until somebody gives it one or copies "KiCad" |
| A413 | Commands come from the texts in the schematic first, then from the workbook of KiCad's simulator, with one test setup for each of its tabs. Equal ones come once. A `.dc` sweep with more than 50 values is thinned so that both ends stay, and that is listed. So are texts that couple coils and options for the simulator, because a test setup has no place for them |
| A414 | A symbol of KiCad's library that says for the simulation that it is a diode or a transistor (`Sim.Device`), but names no model, gets the simulator's usual part and is called generic. These are most ordinary diodes (126 of 138) and single bipolar transistors (173 of 184). Apart from KiCad's simulation symbols, no LED, no Zener or Schottky diode and no MOSFET says so, and they begin without a model. Symbols that are sources get none. Of KiCad's own model files only the one for its simulation symbols is known, from the copy in the shipped library, whatever is installed |
| A434 | A pin of a model that KiCad's list of pins does not mention belongs to the pin of the symbol with the number of its place, as KiCad's own simulator has it |
| A415 | A model that cannot be used costs only the model, and the answer to the change names it with the reason, the file and the line. The window says it in the message bar, with a button for the list, each time such a part is placed |
| A441 | Goes on from A410 and A413. Test setups stand in the order of their texts on the page, from top to bottom, and the sources in the order of their references. A circuit has at most 200 test setups, and further commands are listed. A largest step that `.tran` names is taken over. Without one, KiCad's usual step counts only when it is finer than a thousandth of the duration. Of a sweep with more than 50 values, or 20 temperatures, as many are kept as fit with equal distances and both ends, and that is listed. A second swept value and the time from which KiCad records are listed, too. Over frequency, the first source with a small signal is the input. Another size than 1 V and further such sources are listed, and `.ac lin` becomes 20 points per decade. Curves such as `V(/out)` of a tab become the shown curves of its test setup, and others are listed. A source whose two pins are not at two nets with other pins is listed. A workbook that is damaged or missing never keeps the project from opening |
| A442 | Goes on from A414. A model that KiCad builds from numbers in the schematic is called after the value of its component, one without numbers after its kind. The first is a model of its own, the second is generic. A potentiometer becomes two resistors. The fourth pin of a transistor counts only when KiCad's list of pins names it. Kinds that ModelReader does not know, such as MESFETs, VBIC and HICUM transistors, program code and IBIS, are listed. A component that gets no model keeps KiCad's fields for it as they are, and they are written again |
| A443 | Without fields for a simulation, only the value of a resistor, a capacitor or an inductor says something, and it is read as KiCad reads it. Where allsmith reads the same, the component stays without a model. Where KiCad reads more, as `1U` at a capacitor in an old schematic, it gets a model with that size. A value that says nothing is not worth a message, except at a source |
| A444 | Changes A327: saved for KiCad, each model gets a file `<project>.models/<its name>.lib`, always as a part (`.subckt`). Comments above it keep its name, the file it came from, that it is generic, and the values of its data sheet. So all of that comes back when the project is read again. A model from data sheet values stays one as long as nobody has changed its text in the file. Otherwise it is a text from then on |
| A445 | The parts in all model files of a saved project have different names, because KiCad's simulator gets all files at once (F56). The later one gets `_2` and comes back with that name |
| A446 | KiCad knows neither several copies of a model in one component (A334) nor one pin of a component that is two pins of its model. Such a component gets a part around them, called `<name>_x2`, which is dissolved again when it is read |
| A447 | A component that is not fitted is excluded from KiCad's simulation, because KiCad would simulate it. Read again, that does not count as left out on purpose, and its model stays |
| A448 | In a circuit with a test setup, a value that KiCad would misread, such as `4k02` or `1F`, is given to it as a number as well |
| A449 | Each test setup is listed as something that KiCad has no place for, and so are the inner resistances of drawn sources. Edges of pulses that nobody has given are written as numbers. Commands that stand as texts on a page stay there. What stood only in KiCad's workbook, such as its tabs, does not come back |

**Own library**

| ID | Default |
|---|---|
| A418 | A component goes into the own library under its value, such as `Own:BAT54`, with symbol, footprint and simulation model. Without a value of its own it keeps the name of its symbol. A footprint that no library has, as most of those in KiCad's projects, goes into the own library, too, with a number behind its name when another one has it there. A symbol that is added takes a model along only when all its components that have one have the same one at the same pins. Otherwise the answer says that they differ |
| A419 | A part of the own library brings its model along even when the project has a copy of its symbol already. If that copy lacks a pin that the model needs, the part comes without the model, and the answer names the pin |
| A420 | "Add to own library" stands in the details of every component, also of one without a model, and asks before it replaces a part. An agent names the component by its reference. When several circuits have it, the refusal lists them |
| A450 | KiCad's model files (`*.sp` beside its symbols) lie in the packed library, whose format is 2 from now on. They are found in whatever case their name is written |
| A451 | Goes on from A328. Each symbol of the own library has a model file of its own, `Own.models/<file of the symbol>.lib`. So a symbol that is replaced gets another model, and all others keep theirs. One that is replaced by a symbol without a model leaves its file there, unused. Two models with the same names of parts but another text do not get along in KiCad, so the later one gets `_2` |
| A452 | A symbol of the own library names its model file with the whole path, because KiCad looks for anything shorter in the folder of the project. The path never gets into a project of allsmith, but KiCad copies it into its schematic when such a symbol is placed there. When the library is moved, allsmith still finds the file, KiCad only after the symbol was added again |
| A453 | A model that cannot be written keeps its symbol out of the library, with the reason. Symbols of the own library open only files inside its folder, and KiCad's own |

**Results**

| ID | Default |
|---|---|
| A368 | In detail for A302: a result is also outdated when something that it names is called differently: a net, a component whose pin is measured or recorded, one that is swept or has a tolerance, one with a model, or one that is left out. Also when a measurement, one of its limits or a tolerance has changed, or when other parts are missing in it. It stays current when a symbol is moved, when any other component, a test setup or a model gets another name, or when a connector is added. When the test setup cannot run any more, its result is outdated |
| A369 | In detail for A301: only curves make room for newer ones. Measurements, their limits at that time, and what a result rests on can be read until the project is closed. Whoever wants a curve that is gone is told to simulate again |
| A370 | An agent can read the latest result of a saved test setup, whoever has started it, and learns whether it is outdated. A reply shows at most 100 measurements and says how many more there are |
| A398 | Over time, and while everything is switched on to find the state at rest, the simulator steps by Gear's rule and with its strictest control of errors (F60). A swing without any losses fades by 1 % in 16 periods, which the usual rule would keep |
| A438 | Over time, the simulator can give up because no step is short enough for its accuracy (F62, F68). Then the same calculation runs again with a coarser one, up to twice: a charge may be wrong by 1e-12 C, and after that by 1e-11 C, instead of 1e-14 C. Each run of a sweep or of tolerances decides for itself. All tries share the 10 minutes (A323), and "Stop" ends each of them. When the last one gives up too, its error is told. Apart from the way to a state at rest (A412), nothing else is tried again. The result counts the runs that needed it, and window and agents say that quick changes at small capacitances or with small signals can be less exact |
| A439 | Over frequency, the simulator calculates exactly at the lowest and the highest frequency. When the points per decade do not fit into the range, there are a few more of them, never fewer. Below a decade the steps are equal in hertz, and the first one is at most as wide as asked for |
| A440 | The simulator does not record the moment of switching on. What is asked for before the first recorded point, such as the voltage at time 0, has the value of that point |
| A371 | Simulations of a test setup that an agent only sends along do not appear in the window. When an agent changes a saved test setup, the curves that the window shows for it stay chosen |
| A402 | In detail for A326: the table has a line for each point that the simulator has calculated and a column for each curve, with every digit. Several runs stand one below the other, with the number of the run and the swept value in front. Voltages are called `V(OUT) [V]` and currents `I(R1.1) [A]`, and over frequency each has its size in dB and its angle. A net that nothing holds is marked as floating. Columns are divided by commas and numbers have a decimal point, whatever Windows is set to |
| A403 | A table has at most 1,048,576 lines, which is what Excel opens, and 10 million numbers. A larger one is refused with the advice to choose fewer curves or a part of them. The window exports the curves and the part that it shows. An agent chooses nets, currents and a part, or gets everything |

**Several runs**

| ID | Default |
|---|---|
| A372 | The first run of "random" is the circuit as drawn. It comes on top of the runs that were asked for and counts like them, so with 100 of them "101 of 101 passed" is the best |
| A373 | "Extremes" goes on with those measurements that have a value in the first run, and ends after it when none has. When nothing has a tolerance above 0, both ways are refused |
| A374 | A part that changes a measurement by less than the 6 digits of A343 counts as without influence. For each measurement at most 10 parts are listed, the strongest first |
| A375 | The field `Tolerance` (A317) is read as `5%`, `5 %`, `±5%`, `+/-5%` or `0`. Anything else could mean something different, such as `5`, a letter code, `+80/-20%`, or 100 % and more: then the part stays as drawn, and the result names it. An empty field counts as none |
| A376 | A sweep can change parts that are simulated by their value, and constant sources. A resistor can go down to 0, a capacitor or inductor cannot |
| A377 | A run that fails counts as not passed. The first 10 are listed with their values, together with the number of all. When every run fails, the simulation has failed with the first error. A missing simulator ends all runs at once |
| A378 | All runs of a simulation share its 10 minutes (A323). After a stop, the finished runs count as the latest result. Its limits are violated or undecided, never passed |
| A379 | A sweep keeps the curves of all its runs, up to 1 GB together. Tolerances keep those of the first run and of the runs with a lowest or highest value |

**Window**

| ID | Default |
|---|---|
| A380 | The simulation panel shows at most 8 curves at once. Until somebody chooses, it shows what is measured. Voltages and currents, or dB and angle, stand in two drawings, one above the other |
| A381 | While the panel is open, a click on a net or pin selects it as usual and also adds its curve or takes it away. For a pin that is the current into it. When that was not recorded, a button adds it to the test setup |
| A382 | Dragging over the curves shows that part, the wheel zooms at the pointer, the right or middle button or Shift moves, and Home, F or a double click shows everything. The height follows what is visible, and the visible part stays the same from run to run |
| A383 | At rest, all values stand in a table, those that somebody has clicked first. A value that does not exist stands there with its reason |
| A384 | The schematic keeps 55 % of the height when the panel opens, and can be given 15 to 85 %. "Simulate" in the toolbar opens and closes the panel. Every view has its own panel, test setup and curves |
| A385 | A simulation that somebody has stopped leaves no message, one that took longer than 10 minutes does. The advice to begin with everything at 0 V appears only when there is no state at rest and the test setup does not begin that way already |
| A390 | A new test setup is empty, calculates at rest and opens in its form. A copy gets the next number behind its name. Deleting one does not ask, because undo brings it back. Each finished entry in the form is one undo step |
| A391 | A new source, load or measurement first asks for its place, which is clicked in the schematic or typed. Until then, a click there goes to that field alone. A net without a name is saved as one of its pins. A place that does not exist can be typed, and the start says that it is missing |
| A392 | A new source gives 5 V, a new load draws 10 mA. A sine has 1 kHz, pulses last 0.5 ms and come every 1 ms. Over time begins with 10 ms, over frequency with 10 Hz to 1 MHz |
| A393 | A measurement names itself until somebody gives it a name. Its limits go when its unit changes. With another calculation, the measurements turn into those that fit it |
| A394 | The source that is the input over frequency cannot be deleted. When a source gets another name, the calculation and a sweep that name it follow |
| A395 | The form stands left of the results, and fills a narrow pane. A refusal stands beside the entry or field it is about, also when another one was edited |
| A396 | Which curves somebody looks at belongs to the view and is not saved with the test setup. An agent can save a choice with it, and the window begins with that |
| A397 | A page or board that nobody has moved or zoomed stays whole when its pane changes its size, so that the panel does not cut it off. That holds for circuits, boards and the pictures of the library, also without a simulation |
| A404 | The models of a project stand in a folded group of their own in the tab Circuits, under the symbols, with who uses each of them below its name. A click opens nothing. Two models of the same name are told apart by who uses them, such as `LED (D1)` and `LED (unused)` |
| A405 | The details of a component have one field "Simulation". It offers what the value gives, or that there is no model, being left out on purpose, each model of the project, values of a data sheet, and a file. Below it stands where the behaviour comes from: the value as it was read, the file, the data sheet, or that it behaves like any part of its kind |
| A406 | A component that gets a model of the project, which another one with the same symbol has already, takes over its pins without a question. A button gives a model to all components with the same symbol and value ("Also for D2 and D3"). Several components that are selected at once have no field for it |
| A407 | "Change values" of a data sheet model keeps its name and pins and concerns this component only. The others keep the old values until somebody clicks "Also for". The fields begin empty, with a usual value in grey, and something that cannot be read blocks the button, also in a field that may stay empty |
| A408 | Of a file, the window suggests the only whole model, or the one that is called like the value of the component. Pieces that belong to other models stand at the end. What was not taken is listed with its reason and line |
| A409 | In the table of pins every pin of the model needs an answer, and "Stays open" is one. Pins of the component that nobody has chosen, or that are chosen twice, are pointed out but allowed. A step back keeps everything that was typed |
| A421 | A sweep or tolerances draw one line for each run, in shades of the net's colour and with the value beside the line. Pointing at a row, a line or a small picture lets that run stand out everywhere. With several runs, the run before is neither drawn nor offered. All curves of one answer have at most 60,000 points together |
| A422 | At rest, a sweep is drawn over the swept value, with dots, and with a gap where a run failed. Values that spread over decades get a logarithmic axis, temperatures never. For tolerances at rest the table shows the values as drawn |
| A423 | How many runs passed is shown for sweeps and "random", not for "extremes". What moves a measurement most has 3 digits, and limits appear in the small picture only when they are near. Failed runs are grouped by reason, the first 10 with their values. After a stop the window says how many runs are done, and a limit that is still open is "Not decided". Tolerances that cannot be read are listed among the doubts of a result, each leading to its component |
| A424 | A new sweep begins with the first constant source, otherwise with the first part, in 5 values up to 20 % below and above. Temperatures begin with -40, 25 and 85 °C, tolerances with "extremes" and no percentages. In a list, commas, semicolons or lines separate the values, and `4,7` is asked about instead of guessed |
| A425 | A source whose value is swept cannot be deleted |
| A426 | The export is a menu in the header of the panel: the curves that are shown, the visible part of them, or everything that was recorded. At rest there is only the last one |
| A427 | The window shows and takes slew rates in V/µs |
| A428 | For what it replaces as a whole, such as a test setup, the window names the state that it has read. When somebody else was quicker, it makes the change again from the latest project, at most 10 times. So an entry that had to wait for an agent's script keeps what the script has changed |
| A429 | "Run" and "Copy this one" come after all entries that still wait. While the window asks for a place (A391), a click in the schematic answers that alone, what was typed by half is not sent, and a click at nothing changes nothing |
| A430 | The form knows its sources, loads and measurements by name. The open one stays open when others are deleted or when it gets another name, a double click deletes one and not two, and one new item is added at a time |
| A431 | An outdated result keeps the names that the nets had when it ran. The part of the swept values that somebody has chosen is kept only for the same quantity. Over time the axis begins at 0. A drag that only goes up or down chooses no part |
| A432 | A refusal whose field is gone stands in the header of the panel, with item and field, until the next entry. Why a start was refused is told until the circuit changes or a simulation begins |
| A433 | dB and degrees have at most 3 decimals, and less than 0.001 counts as 0. When the simulator gives up after a while, the panel advises a capacitor of 10 pF from that place to 0 V |

## 9. Build plan

**Prototypes** (throwaway, each before the slice that needs it)

| Proto | Proves | Pass | If it fails |
|---|---|---|---|
| P10 | ngspice as a helper program | **Done on 2026-12-27:** F40 to F44, F47, F48, F51. `scripts/fetch-simulator.ps1` builds ngspice 47 into 7 MB that need only Windows and Microsoft's C++ runtime, which geometry library and installer need already. Six of KiCad's demos, over time and over frequency, give the same numbers as the official version to the last bit (measured). All its parts may be passed on (F50) | Ship ngspice as a DLL like KiCad's, which needs only Windows' own libraries (measured), started by a small program of our own |
| P11 | Manufacturers' models can be used | **Done on 2026-12-27:** F53 to F55. Of 30 models of diodes, transistors, op-amps, regulators and converters from 6 manufacturers, 24 had to be read and give a working point. It was 19 with A319 as it stood and 25 with A350 to A353, which B52 therefore builds | Widen A319, or say in the guide which kinds do not work |

| ID | Slice | Components | Depends on | Done when |
|---|---|---|---|---|
| B50 | Walking skeleton: without the app, an agent sends a test setup along for a circuit of resistors, capacitors and inductors, and gets measured voltages | HelperProcess, RouterClient (uses it), DeckWriter (values, sources), SimulatorClient, CurveReader, CurveMeter (over time), SimulationJobs (start, wait), AgentTools (simulate_circuit), McpServer, ElectronicsModel (values, setup as a type), Session (its view of one version, as it is) | P10 | T-HELPER-01, T-ROUTER-10, T-ELEC-26, T-DECK-01, T-DECK-03, T-RAW-01, T-METER-01, T-SIM-01, T-SIMJOB-01, T-TOOLS-20, T-SEAM-60, T-SEAM-62, T-SEAM-64, T-E2E-20 |
| B51 | Results that can be trusted: parts left out, nets that nothing holds, refusals, limits of time and memory, stopping | HelperProcess (limits), DeckWriter (what it rests on), CurveReader (failures), CurveMeter (all measurements, limits), SimulatorClient, SimulationJobs (line, stop), AgentTools (wait, stop, curves), McpServer | B50 | T-HELPER-02, T-HELPER-03, T-HELPER-04, T-HELPER-05, T-DECK-02, T-DECK-04, T-DECK-05, T-DECK-06, T-DECK-10, T-DECK-11, T-DECK-12, T-DECK-15, T-DECK-20, T-RAW-02, T-RAW-03, T-RAW-04, T-METER-02, T-METER-03, T-METER-04, T-METER-05, T-METER-06, T-METER-07, T-SIM-02, T-SIM-03, T-SIM-04, T-SIM-05, T-SIM-06, T-SIMJOB-02, T-SIMJOB-03, T-SIMJOB-10, T-SIMJOB-11, T-SIMJOB-12, T-TOOLS-21, T-TOOLS-22, T-TOOLS-26, T-MCP-10, T-E2E-25, T-E2E-26 |
| B52 | Agents give components models, from files and from data sheets | ModelReader, ModelMaker, ElectronicsModel (models), DocModel, ProjectStore, Session (models), DeckWriter (models, switching on), CurveMeter (state at rest), SimulationJobs (both ways to it, less exact tries), AgentTools (add_simulation_model) | B51, P11 | T-READER-*, T-MAKEMODEL-*, T-ELEC-24, T-ELEC-25, T-DOC-20, T-DOC-21, T-DOC-22, T-STORE-20, T-SESSION-40, T-SESSION-41, T-SESSION-42, T-DECK-07, T-DECK-08, T-DECK-09, T-DECK-16, T-DECK-17, T-DECK-18, T-DECK-19, T-DECK-21, T-METER-09, T-SESSION-45, T-SIMJOB-15, T-SIMJOB-18, T-TOOLS-23, T-SEAM-61, T-SEAM-63, T-SEAM-69, T-E2E-28 |
| B53 | Test setups are saved with the circuit, and their latest result is shared | ElectronicsModel (setups), DocModel, SimulationJobs (results), DeckWriter (compare), AgentTools (setups) | B52 | T-ELEC-20, T-ELEC-21, T-ELEC-22, T-ELEC-23, T-DOC-23, T-DECK-14, T-SIMJOB-04, T-SIMJOB-05, T-SIMJOB-06, T-SIMJOB-07, T-SIMJOB-08, T-SIMJOB-09, T-TOOLS-24 |
| B54 | In the window: choose a saved test setup, run it, look at curves and measurements | AppShell, SimulationUI (run, curves, results), CircuitUI (pick a net) | B53 | T-SHELL-20, T-SHELL-21, T-SIMUI-01, T-SIMUI-02, T-SIMUI-03, T-SIMUI-04, T-SIMUI-05, T-SIMUI-07, T-SIMUI-09, T-CIRCUITUI-11, T-SEAM-65, T-SEAM-66, T-SEAM-67 |
| B55 | By mouse: test setups, models from files and values | SimulationUI (setups), CircuitUI (models), PanelsUI | B54 | T-SIMUI-06, T-SIMUI-08, T-CIRCUITUI-10, T-CIRCUITUI-12, T-PANEL-20, T-E2E-21 |
| B56 | Sweeps and temperatures | RunPlanner, DeckWriter (changed values), CurveMeter (several runs), SimulationJobs (several runs), SimulationUI, AgentTools | B55 | T-PLAN-01, T-PLAN-02, T-PLAN-03, T-DECK-13, T-METER-08, T-SIMJOB-13, T-SIMUI-10 |
| B57 | Tolerances | RunPlanner (random, extremes), CurveMeter, SimulationJobs (two stages), SimulationUI, AgentTools | B56 | T-PLAN-04, T-PLAN-05, T-PLAN-06, T-PLAN-07, T-PLAN-08, T-SIMJOB-14, T-SIMUI-11, T-E2E-22 |
| B58 | KiCad's simulation data, and the generic models of its library | KicadFormat, PartLibrary (shipped), ProjectStore (KiCad folders), CircuitDrafter, Session, CircuitUI (what was left out) | B55 | T-KICAD-20, T-KICAD-21, T-KICAD-22, T-KICAD-23, T-KICAD-24, T-LIB-20, T-STORE-21, T-SESSION-44, T-CIRCUITUI-13, T-SEAM-68, T-E2E-23, T-E2E-27 |
| B59 | Models in the own library, numbers as CSV, installer with licences and source, README and guide | PartLibrary (own), Session, AgentTools (export, own library), AppShell, SimulationUI (export), CircuitUI (own library) | B57, B58 | T-LIB-21, T-SESSION-43, T-TOOLS-25, T-SHELL-22, T-SIMUI-12, T-ARCH-10, T-E2E-24 |

After every slice there is a portable build to try (D33). **Review after B54:** the owner simulates one of their own circuits in the window. If curves or results are hard to read, that is corrected before B55.

## 10. Risks and rollout

| Risk | Mitigation | Test |
|---|---|---|
| A result looks exact but rests on a wrong or missing model | Every result names what it rests on; generic models are called generic; nets that nothing holds have no value | T-DECK-04, T-DECK-06, T-METER-06, T-SIMUI-02 |
| The pins of a model are matched wrongly, which still gives curves | Never by order; the refusal lists both sides | T-SESSION-41 |
| `M` is read as a thousandth, as in SPICE, instead of a million | allsmith reads values itself and writes plain numbers | T-ELEC-26, T-DECK-03 |
| A model file runs commands or reads files | Three barriers, each tested without the others | T-READER-04, T-DECK-16, T-HELPER-03 |
| Manufacturers' models use what ngspice cannot read, above all those of switching converters (F53) | P11 before B52; the refusal names the line; data sheet values as the other way | T-READER-05 |
| The simulator reports a wrong value as a success (F54 to F57, F63) | What ngspice reads in another way is written anew, parts inside models have names of their own, and the state at rest is found in two ways | T-READER-09, T-READER-11, T-DECK-18, T-METER-09, T-SIMJOB-15, T-SEAM-69, T-E2E-28 |
| A circuit finds no solution, usual with switching converters | Over time, up to two more tries that are less exact (A438). The error names net and time; "switched on" instead of "at rest" as the first advice | T-RAW-03, T-SIMJOB-18 |
| Fast signals fall between the time steps | Steps follow the shortest period of the sources (A310) | T-DECK-15 |
| Moving the supervision out of the router's crate breaks the router | Code is moved, not rewritten, and the router's tests stay as they are | T-ROUTER-10 |
| Tolerance results are taken for a guarantee | Both say what they are (A316) | T-SIMUI-11 |
| Licences of ngspice and its libraries | Own build, notices and source with the release; packing stops when one is missing | T-E2E-24 |

**Rollout:** a portable build after each slice, release 0.3.0 after B59. Without test setups nothing changes for existing projects. **Rollback:** 0.2.0, with projects that it has saved itself (A329).

## 11. Test plan and verification

166 test cases, in the [test spec](circuit-simulation.tests.md): 103 unit, 50 integration, 5 contract, 8 e2e. By subsystem: Processes 5, Documents 11, Library 29, Storage 2, Session 6, Simulation 64, Routing 1, Agent 8, Desktop 20, Cross-component 20. Structure is counted with cross-component.

Commands stay those of release 2. Tests with the real ngspice take no time and run with the others: `scripts/fetch-simulator.ps1` belongs to what is set up once, like OCCT. The contract tests need KiCad 10.

Highest-risk cases:
- T-READER-04: nothing in a model file that starts programs or touches files gets through.
- T-HELPER-03: the simulator cannot start another program even if something does.
- T-DECK-06: a net that nothing holds is found and marked.
- T-DECK-04: what was left out is named.
- T-ELEC-26: values are read as they are meant.
- T-SESSION-41: pins of a model are never guessed.
- T-METER-05: limits are judged right, and never pass without a value.
- T-SIMJOB-06: a result knows when it is outdated.
- T-E2E-27: KiCad's demos give the same voltages here.
- T-ROUTER-10: the router works as before.

## 12. Open questions and next steps

All slices are built, and every row of the test specification has a test. Three things are open:

1. The owner has confirmed A300 to A354. A355 to A455 were decided as recommended and wait for that.
2. The review after B54 (section 9): the owner simulates one of their own circuits in the window.
3. Makers of chips other than Texas Instruments are not covered by F53. A few of their models, downloaded by hand in a browser, would show whether the rules are wide enough for them.
