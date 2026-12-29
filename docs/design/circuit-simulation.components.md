# allsmith: circuit simulation, release 3 (components)

Design: [circuit-simulation.md](circuit-simulation.md) · Tests: [circuit-simulation.tests.md](circuit-simulation.tests.md)

For whoever works on a component: its card, the seams inside its subsystem, the key flows, and the defaults that the owner has accepted. For modified components only what release 3 adds to [release 2](pcb-foundation.components.md).

**Words used everywhere**, in the window, the tools, the code and the files, besides those of release 2:

- **Test setup:** what feeds and loads a circuit, what is calculated, measured and varied. Saved with the circuit.
- **Source:** gives a voltage or a current in a test setup. **Load:** draws a current there. A **supply symbol** such as GND is something else: it names a net.
- **0 V net:** the net from which all voltages are counted.
- **Simulation model:** how a component behaves. In tools and window never "model" alone, because `get_model` and "3D model" mean a shape.
- **Origin of a model:** a file, data sheet values, or generic.
- **Run:** one calculation by the simulator. **Simulation:** all runs of one test setup, from start to result.
- **Curve:** one voltage or current over time, frequency or a swept value.
- **Measurement:** a number taken from a curve. **Limit:** the lowest or highest value that is still fine.
- **Left out:** a component without a model, which the simulation does without. **Held:** a net that nothing holds at a voltage and that allsmith ties to 0 V.
- **Outdated:** a result whose circuit or test setup has changed since.
- **Deck:** the text the simulator gets. Only in the code.

## Processes

### HelperProcess (new) · Full
- **Interface:** `Folder::new(parent, helper)`, `remove_abandoned(parent, helper)`; `Process::start(command, limits)` → process, or why it cannot be started; `wait(longest, stop)` → exited with a code, stopped, too late, out of memory; `Turns::next(stop)` → a turn, for helpers that run one at a time; `read_limited(file, bytes)`; `last_lines(file)`, without private folders. `Limits{cores, memory, one process alone}`, each of them optional. `installed_beside(program, helper)` finds a helper, and builds put it there.
- **State:** running → ended. Dropping it ends the process and removes the folder.
- **Invariants:** a helper ends with the program that started it, for whatever reason that ends. With "one process alone" it cannot start another. No window ever appears.
- **Failure behavior:** cannot be started → the reason of Windows; too late, stopped or beyond its memory → it is ended at once, nothing is tried twice; a folder that a crash left behind is removed at the next start.
- **Security:** the environment has only what the caller gives. The process gets into its limits before its first instruction, because it is started paused. **Concurrency:** any number side by side. **Observability:** none of its own, the caller logs.
- Its code comes from RouterClient. New are the limits for memory and for one process alone, and the paused start.

## Documents

### ElectronicsModel (modified) · Pure
- **Data:**
  - TestSetup{name, 0 V net, sources and loads, calculation, variation, measurements, pins whose current is recorded, curves that are shown}, a list in Circuit.
  - Source or load{name, plus, minus, kind and values, inner resistance}. Its ends (A335), and all other places in a test setup, are a net by name or a pin by component and number (A308).
  - Calculation: at rest; over time{duration, start, largest step}; over frequency{from, to, points per decade, input}. Variation: none; sweep{what, values}; temperatures; tolerances{way, runs, starting number, by kind}.
  - Measurement{name, kind, of what, part of the time, lowest, highest}.
  - SimulationModel{name, origin, either text with the entry to use, its pins and the numbers given with it, or a kind with data sheet values}. A document of the project, like a symbol.
  - Component gets: a model with the pins that belong together, once or for each unit (A334); or "left out on purpose"; or nothing. As long as its value is another one than that for which it got the model, it says for which (A456).
- **New edits:** add, change and delete a test setup; say what components are to a simulation: a model with its pins, their value, or left out on purpose. Renaming a net also changes it in the test setups. A model in use cannot be deleted (IN_USE).
- `pin_pairs(model, symbol)` → which pins clearly belong together, for each copy of the model, and whether that is all of them (A320, A334, A355).
- Values of a data sheet that contradict each other are refused here, naming both (A318). `data_sheet_kinds()` says which values each kind takes, with units and usual numbers, for the window.
- `quantity(text)` reads values such as `4k7` (A304). Whatever shows or uses a component's value as a number goes through it.
- Pure: no I/O.

### DocModel (modified) · Pure
- A project also lists simulation models, in the folder `simulation-models/`. Files get schema version 3, and versions 1 and 2 are upgraded when read (A329).

## Circuits

### CircuitChecker (modified) · Pure
- **New rule:** `model_of_old_value`, a warning for each component whose model was chosen for another value than the one it has (A456). It names the component, its model and both values.
- Pure: no I/O.

### CircuitDrafter (modified) · Pure
- A part that is placed gets the model and the pins that Session has found for it (A322, A419). The project gets a copy of the model, but never a second one.
- Pure: no I/O.

## Library

### ModelReader (new) · Pure
- **Interface:** `read(file)` → the models in it, each with name, kind, pins and its text made of known statements only; those that are refused, with line, statement and reason; what was left out, with its lines. An error only when the whole file is refused. `read_again(entry, lines)` → the same for a text of the project. `with_own_names(lines, mark)` → the text with names of its parts that occur nowhere else (A359).
- It works with a list of what is allowed, not of what is forbidden: statements, kinds of elements, kinds of models, functions, and the words that may follow each of them (A319). Lines are taken apart and put together again, so nothing gets through that was not understood.
- A model that names another one takes it along when it is in the same file, otherwise it is refused, naming the missing one.
- Shorthand of PSpice, `exp`, and what else ngspice reads in another way are written in a form that it reads as meant (A351, A356, A357). Starting voltages inside a model stay (A350). A switch that is higher when it is on is written the other way round (A399).
- Each model lists the values that it needs from outside and those that it declares with a preset (A352), and whether another one in the file uses it. The comments next to it come along, only to be shown (A400).
- **Security:** called when a model is added and again before each run, because files of a project can be edited by hand.
- Pure: no I/O.

### ModelMaker (new) · Pure
- **Interface:** `lines(values)` → the text of a model with its pins. The values are checked already, by ElectronicsModel, which also says which ones each kind takes, and what a model lacks without some of them (A458).
- Pure: no I/O.

### KicadFormat (modified) · Pure
- Reads the fields `Sim.*` of symbols and components, older forms from before KiCad 7 only as far as "excluded from simulation"; model files that are handed in, through ModelReader; drawn sources, and commands from texts and from the workbook of KiCad's simulator, as a test setup (A327, A410, A413). Writes models back as `Sim.*` with a model file each, whose comments keep what KiCad has no place for (A444), and sources that belong to a component as KiCad's own. All other test setups are listed as what KiCad has no place for.
- **Failure behavior:** a model file that is missing or refused costs only the model, and is listed with its reason and line.
- Depends on: ModelReader, ModelMaker

### PartLibrary (modified) · Full
- The shipped library keeps the generic models of its symbols, together with KiCad's file of models for its simulation symbols (A414). `add` also writes the model of an own part into `Own.models` (A328, A451), and `item` gives it back. **Failure behavior:** a model file that is missing → the part is found without a model and listed. A model that cannot be written keeps its symbol out (A453). **Security:** symbols of the own library open only files inside its folder, and KiCad's own. Session checks the text when the part is added.

### Seams inside Library

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S110 | KicadFormat → ModelMaker | call | text of a data sheet model, for saving as KiCad | none, checked input | T-SEAM-68 |
| S118 | KicadFormat → ModelReader | call | read(text) of the files that symbols and components name | only the model is missing, with the reason | T-KICAD-21 |

## Storage

### ProjectStore (modified) · Full
- The folder `simulation-models/`. When a KiCad project is read, also the model files that it names, inside its folder and up to 2 MB each; any other is listed as missing. Files of an export as CSV.

## Session

### Session (modified) · Full
- **New operations:** `give_simulation_model(components, also all alike, source, pins)`, where the source is a model of the project, text or a file with the values it needs (A352), or values of a data sheet → the model, who has it now, and what was left out or refused of the file; `models_in_file(path)` → what somebody can choose from, without a change. Errors: MODEL_REFUSED, PINS_UNMATCHED(both lists, the pairs that are clear, and the file's comments), those of ElectronicsModel. All leave the state unchanged.
- **Invariants:** no model text gets into a project that is not exactly what ModelReader writes. Adding a model and giving it to components is one undo step, together with removing a data sheet model that it replaces (A362).
- `write_table(actor, path, table, overwrite)` writes the numbers of a simulation under the same rules as every export.
- Opening a KiCad project and adding a part from a library bring their models along in the same change. The pins of a model are matched with the symbol that the project has. A model that is refused costs only the model and is listed, for a part from a library in the outcome of the change (A415).
- A component, too, can be added to the own library, with its value, its footprint and its model (A418). An agent can add a new part like this, but replace none (D51, D62).
- Depends on: ModelReader

## Simulation

### DeckWriter (new) · Pure
- **Interface:** `write_changed(circuit state, setup, changes of this run)` → deck{text, names, what it rests on}, or SETUP_INVALID(field, reason), NOTHING_TO_SIMULATE, TOO_MANY_STEPS(what would fit), MODEL_REFUSED; `write` is the same without changes. `part_values(circuit state)` → the resistors, capacitors and inductors that are simulated by their value, for RunPlanner. `roles(circuit state)` → what each component is to a simulation, for the window. `less_exact(text)` → the same text with coarser accuracies, only for calculations over time (A438).
- **What it rests on:** components left out, with the nets they touch; generic models; models of an older value (A456); what a model lacks (A458); held nets; how many parts there was nothing to simulate for.
- Nets, components and models get neutral names, and the table leads back. Every number is written by us, without letters such as `k` or `M`. So no text of the user reaches the simulator except model text that ModelReader has put together.
- Over time, the text names the rule for the steps and how strictly errors are controlled (A398). It does not say how exact a current has to be: the simulator's option for that would make the steps coarser, too (F72, A459).
- Where a circuit can have several states at rest, "at rest" gets more texts, which switch everything on from zero for longer and longer times, with a push where two parts could hold each other in the balance. "Over frequency" and "over time" take the voltages found that way as their start (A353, A411, A412).
- Each model is wrapped into a part of its own, and the parts inside it get names of their own, so equal names in two files do not meet (F48, F56, A359). A pin whose current is asked for gets a source of 0 V in its way, because the simulator only knows currents through sources.
- Finds held nets by following what conducts at rest from the 0 V net: resistors, inductors, sources, diodes, transistors, and every pin of a model with text. Capacitors do not count.
- The same circuit, setup and changes always give the same text, whatever the places of the symbols. It names its temperature, too. SimulationJobs compares texts to find out whether a result is outdated (A302).
- Pure: no I/O.
- Depends on: ModelReader, ModelMaker

### RunPlanner (new) · Pure
- **Interface:** `plan(setup, parts)` → the plan, or SETUP_INVALID when there would be too many runs, nothing to measure for "extremes", or nothing with a tolerance. `next(measured so far)` → the changed values of one more run, or none. `varied(measured so far)` → the runs with their values, and what each part does to each measurement.
- "Extremes" takes two stages: one run as drawn and one for each part at its upper end; then two for each measurement that has a value, with every part at the end that lowers or raises it. A part that has no influence stays as drawn (A373, A374).
- "Random" values come from a small generator of our own, started with the number in the setup, so results can be repeated on every computer.
- Also says how many parts have no tolerance (D81).
- Pure: no I/O.

### CurveReader (new) · Pure
- **Interface:** `read(result bytes, log, names)` → curves, or NO_SOLUTION(places, time), SIMULATOR_FAILED(reason). A place is a net, a component or a source.
- Takes nothing on trust: numbers of variables and points are checked against the length, names against the table, values against infinity and "not a number". A warning that names a net without a solution counts as an error, except where a calculation began from zero and has a result (F62).
- Pure: no I/O.

### CurveMeter (new) · Pure
- **Interface:** `measure(curves, measurements)` → value or why there is none, passed or failed; `spread(first run, runs)` → lowest and highest value with the run that gave it, and how many passed; `thin(curve, part, points)` → fewer points that keep every highest and lowest one; `settling(curves)` → at rest, still on its way, or swinging, with the nets that move; `at_rest(simulator, switched on)` → which state counts and why (A353, A412); `value_at(curve, place)`.
- The steps of a simulation are uneven, so averages are weighted by time.
- Pure: no I/O.

### SimulatorClient (new) · Full
- **Interface:** `run(deck text, longest, stop)` → result bytes and log, SIMULATOR_UNAVAILABLE(what to do), SIMULATOR_FAILED(reason, log), TOO_LATE, STOPPED.
- **State:** idle → running → idle.
- **Invariants:** nothing remains of a run. The simulator reads no start-up file of the user, only ours.
- **Failure behavior:** files missing, or a folder with letters that it cannot use (F51) → SIMULATOR_UNAVAILABLE saying what to do. Exit code 1 → the last lines of its log, without private folders. Over its memory or the size of its result → ended, SIMULATOR_FAILED. Over its time → ended, TOO_LATE. More steps than the computer has free memory for → the simulator does not begin, SIMULATOR_FAILED saying so. Nothing is tried twice.
- **Security:** fixed path next to the executable; limits of A324; an environment with nothing but Windows' own folder and the temporary one. **Concurrency:** one run at a time. **Observability:** duration, exit code and size of the result; the log only when it failed.
- Depends on: HelperProcess, ngspice as we build it (A333, A459, A460)

### SimulationJobs (new) · Full
- **Interface:** `start(circuit, saved or sent setup, actor)` → job; NOT_FOUND, SIMULATOR_BUSY, and what DeckWriter and RunPlanner refuse; `wait(job, seconds)`; `stop(job)`; `results(circuit, setup)` → the latest, the one before, outdated or not; `curves(job, which, runs, part, points)` → thinned curves, and those that are missing; `table(job, which, part)` → all of their points as CSV, or INVALID_ARGS when there are too many (A402, A403); `stop_for_agents()`; `finish()` when the program ends or the project is closed. A listener hears of every step of every simulation, of several runs at most five times a second. Eight operations, because it is the only entry to the subsystem; it decides nothing about circuits, curves or runs itself.
- **Data:** results in memory, by test setup or by job (A301). A result holds curves, measurements, what it rests on, its runs, its deck text and plan, revision and actor (A368, A369, A379).
- **State machine:**

| State | Goes to | When |
|---|---|---|
| waiting | running | the one before is over |
| waiting | stopped | stop, finish; at once, without a turn |
| running | running | a run ends and there are more |
| running | done | all runs are over |
| running | stopped | stop, finish, or 10 minutes are over; finished runs are kept and marked as incomplete |
| running | failed | the only run fails, or every run of several |

- **Invariants:** it never changes the project. A simulation belongs to the version of the circuit that it was started with, whatever happens meanwhile. A failed one does not replace an earlier result. An incomplete one never passes a limit.
- **Failure behavior:** one of several runs fails → it is listed with its values, and the others count. The steps of a run get too short → it runs again, up to twice, less exactly each time, and the result counts such runs (A438).
- **Security:** a result of a sent setup is given only to whoever knows the name of its job. **Concurrency:** one simulation per project, others wait; `wait` and `stop` may come from anywhere. **Observability:** number of runs, duration, outcome.
- Depends on: Session, DeckWriter, RunPlanner, SimulatorClient, CurveReader, CurveMeter

### Seams inside Simulation

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S111 | SimulationJobs → DeckWriter | call | write | refused before anything runs | T-SEAM-60 |
| S112 | SimulationJobs → RunPlanner | call | plan, next | refused before anything runs | T-SIMJOB-01 |
| S113 | SimulationJobs → SimulatorClient | call | run | this run fails | T-SEAM-62 |
| S114 | SimulationJobs → CurveReader | call | read | this run fails | T-SEAM-62 |
| S115 | SimulationJobs → CurveMeter | call | measure, spread, thin | a measurement without a value, with the reason | T-SIMJOB-01 |

## Routing

### RouterClient (modified) · Full
- Uses HelperProcess for its folder, its process and its limits. What it promises stays the same.
- Depends on: HelperProcess

## Agent

### AgentTools (modified) · Full
- **New tools:**
  - `simulate_circuit`: starts with a saved test setup, or with one sent along; or waits for a job or stops it, like `route_board`. The reply has measurements, passed or failed, and what the result rests on.
  - `get_simulation`: the latest result of a test setup or that of a job; curves of chosen nets and pins, thinned, for a part of the time (A325). What did not fit is named, and curves of held nets are marked.
  - `add_simulation_model`: from a file inside the project, from text, or from data sheet values, and gives it to components.
- **Extended:** `edit_circuit` adds, changes and deletes test setups and sets the models of components; `get_circuit` lists test setups and models, and which components have none; `export_file` writes the numbers of a result as CSV, all or those of chosen curves and a part; `delete_item` and `rename_item` take simulation models.
- `simulate_circuit` and `get_simulation` cannot be used in scripts, like all long work (D15). A script that tries is told to call them by themselves (NOT_IN_SCRIPTS).
- Depends on: SimulationJobs

### McpServer (modified) · Compact
- Uses the simulator next to it when it hosts the session itself. **Failure behavior:** when its client goes away, a running simulation is ended. Nothing is saved, because a simulation changes nothing.
- Depends on: SimulationJobs

## Desktop

### AppShell (modified) · Compact
- Commands to start, stop and read simulations, to see which models a file has and give one to components, and to export numbers; the event `simulation` carries progress and the end. The window never names a path itself: it can only use a model file that the user has picked in the dialog for this project. **Failure behavior:** as in release 1. Closing the window or the project ends a simulation without asking, because no work is lost. Locking agents out stops theirs.
- Depends on: SimulationJobs

### SimulationUI (new) · Compact
- **Interface:** below the schematic: choose, make, change and delete a test setup; run and stop; curves with zoom, values at the pointer and the run before in grey; a table of measurements; what the result rests on, with a way to each component; export as CSV.
- Its groups of files: `setup/`, `curves/`, `results/`. Other features use its `index.ts`.
- **Failure behavior:** an error stands beside the field or the setup it is about, and the last result stays. It shows only what the jobs report.
- **Security:** names of nets, components and models are shown as text, never as HTML.
- Depends on: AppShell

### CircuitUI (modified) · Compact
- The details of a component show its simulation model and where it comes from, and take one from a file, from values, or from the project; a table joins pins when they do not match. A model of an older value is marked there, and a click keeps it for the new one (A456). While simulation is open, a click on a net or pin adds its curve. The open page has its trash beside its size (A550).
- Depends on: SimulationUI

### PanelsUI (modified) · Compact
- Simulation models stand under the circuits in the tab Circuits, beside the symbols (D59 of release 2), and can be renamed, and deleted when nothing uses them. In all lists of the window, a double click on the trash of a row deletes only that row (A553).

### Seams inside Desktop

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S116 | SimulationUI → AppShell | Tauri IPC | start, stop, result, curves, change of a setup | error shown beside the setup | T-SEAM-66 |
| S117 | CircuitUI → SimulationUI | shared state of the window | whether the panel is open, and the net or pin that was clicked | none | T-SEAM-67 |

## Key flows

A simulation from start to result:

```mermaid
sequenceDiagram
  participant U as User or agent
  participant J as SimulationJobs
  participant D as DeckWriter
  participant C as SimulatorClient
  U->>J: start(circuit, test setup)
  J->>J: take one version of the circuit, plan the runs
  loop each run
    J->>D: write(circuit, setup, changed values)
    alt a net of the setup is missing, or a model is refused
      D-->>U: SETUP_INVALID or MODEL_REFUSED, nothing ran
    else
      D-->>J: text, names, what it rests on
      J->>C: run(text)
      alt no solution, too long, crashed
        C-->>J: this run failed, with nets and time
      else
        C-->>J: result
        J->>J: read and measure the curves
      end
    end
  end
  alt at least one run worked
    J-->>U: measurements, passed or failed, left out, generic, held
  else
    J-->>U: the error, and the earlier result stays
  end
```

A manufacturer's model is added to a component:

```mermaid
sequenceDiagram
  participant A as Agent
  participant S as Session
  participant R as ModelReader
  A->>S: add regulator.lib to U3 (revision 40)
  S->>R: read(text)
  alt it needs a statement that is not allowed
    R-->>A: MODEL_REFUSED, line 212, nothing changed
  else
    R-->>S: models, and what was left out
    alt pins of model and component do not match clearly
      S-->>A: PINS_UNMATCHED with both lists, nothing changed
      A->>S: again, with the pins that belong together
    end
    S-->>A: revision 41, one undo step
  end
```

## Accepted defaults

The owner confirmed A300 to A455 on 2026-12-27, A456 to A460, which came with B60 to B62, on 2026-12-28, and A550 to A553, which came with B83 and B85, on 2026-12-30. A355 to A455 came up while building B52 to B59, and each of them can be changed later without touching saved projects: models of components (A355 to A366, A386 to A389, A399 to A401, A416, A417, A435 to A437, A454, A455), the state at rest (A367, A411, A412), results (A368 to A371, A398, A402, A403, A438 to A440), several runs (A372 to A379), the window (A380 to A385, A390 to A397, A404 to A409, A421 to A433), KiCad (A410, A413 to A415, A434, A441 to A449), the own library (A418 to A420, A450 to A453).

| ID | Default |
|---|---|
| A300 | The non-goals in section 1 of the [design](circuit-simulation.md#1-requirements) |
| A301 | Results stay in memory until the project is closed. They are neither saved nor undone. For each test setup the latest result and the one before are kept, all together up to 1 GB; beyond that the oldest go first |
| A302 | A result is outdated when the simulator would now get another text than it got then. So moving a symbol changes nothing, and undoing a change makes the result current again. A368 says what else makes it outdated |
| A303 | 0 V is a net that the test setup names. A new setup takes `GND`, or the only net with a ground symbol. Without one it cannot run |
| A304 | Parts with the letters R, C or L and two pins need no model, only a value. Read are for example `4k7`, `4.7k`, `100n`, `0R1`, and `10uF/25V` or `100n 50V` with a rating behind them; `1M` means a million and `1m` a thousandth. 0 Ω counts as 1 mΩ. A capacitor or inductor needs a letter for the size, because `10` alone could mean anything. With a comma a value cannot be read, because `1,000` has two meanings. A value that is negative or cannot be read makes it a part without a model |
| A305 | Components that are not fitted do not exist for the simulation. Connectors, test points and mounting holes (J, P, TP, H, MH, FID, or a single pin) have nothing to simulate and are only counted, like parts that somebody left out on purpose |
| A306 | A net that no part holds at a voltage gets 1 GΩ to 0 V and is marked. A measurement at such a net has no value and never passes |
| A307 | Limits at a net that touches a component left out are judged, but the result says beside them that the component is missing |
| A308 | A test setup refers to a net by its name. A net without a given name is meant by one of its pins, such as `U1.3`. When a net is renamed, the setup follows. When net or pin are gone, the setup stays, says what is missing, and cannot run until that is corrected |
| A309 | Sources give a voltage or a current: constant, sine, pulses, or a list of up to 10,000 points. Loads draw a constant current or are a resistance. A source can have an inner resistance. Two voltage sources at the same two nets are refused |
| A310 | Over time starts from the state at rest, or with everything at 0 V as when switched on. The largest step is 1/1000 of the time, or 1/50 of the shortest period of a source if that is less; a smaller one can be chosen. More than 2 million steps, or a result of more than 1 GB, are refused beforehand, saying which time or step would fit |
| A311 | Over frequency, one source of the setup is the input. Curves show how large a net's voltage is compared with it, in dB, and the angle. 20 points per decade at first |
| A312 | All net voltages are recorded, and the currents of those pins that the setup names. With several runs, only what the setup names is recorded. The window and agents get thinned curves that keep every highest and lowest point |
| A313 | Measurements at rest: the value. Over time: lowest, highest, average, effective value, ripple, value at a time, when a value is reached, frequency. Over frequency: gain and angle at a frequency, where the gain has dropped by 3 dB, highest gain. What: the voltage between two nets, the current into a pin, the power of a component. Each can be limited to a part of the time |
| A314 | A value exactly at a limit passes. A stopped simulation, or a value that was never reached, never passes |
| A315 | A sweep has at most 50 values, given as a list or as from, to and count. It can change the value of a resistor, capacitor or inductor, or a constant source. At most 20 temperatures, from -55 to 175 °C; otherwise it is 27 °C, ngspice's usual value |
| A316 | Random means 100 runs at first and 1,000 at most, with every value equally likely within its tolerance. The setup keeps the starting number of the random values, so the same setup gives the same result. Extremes needs a measurement and takes one run, one for each part and two for each measurement, at most 500. Both results say that they are no proof |
| A317 | The field `Tolerance` holds a text such as `5%`. Only values of resistors, capacitors, inductors and constant sources vary, not what is inside models |
| A318 | Data sheet values are taken for: diode, Zener diode, LED, bipolar transistor, MOSFET, op-amp, comparator, linear regulator, battery, capacitor and inductor with their losses, switch, fuse. Each needs only the few values that a data sheet has on its first pages. The model meets these values within 5 %. Values that contradict each other are refused, naming both |
| A319 | Of a model file, `.model`, `.subckt`, `.param`, `.func` and the usual analog elements are passed on. What only matters for a run, such as `.tran`, `.options` and command blocks, is left out and listed. A model that needs anything else is refused with the line: digital and special parts, other files, encrypted text. A file has at most 2 MB, and other models in it stay usable |
| A320 | The pins of a model are matched with those of the component by number, or by name if that is clear. Otherwise the refusal lists both, and user or agent say which belong together. Nothing is guessed by order. A355 narrows this: numbers in a model from a file do not count |
| A321 | A model belongs to the project, like a footprint. Several components can use it. When a component gets one, others with the same symbol and value get it only when asked. One that is in use cannot be deleted |
| A322 | Parts from KiCad's library bring its generic model along when they are added. Components that are there already do not change |
| A323 | One simulation runs at a time for each project, up to 8 wait in line, more are refused. One takes at most 10 minutes. Stopping keeps the finished runs of a sweep or of tolerances, marked as incomplete |
| A324 | The simulator runs with the priority "below normal", as a single process, with at most 2 GB of memory and 1 GB of results |
| A325 | An agent's call returns after at most 40 seconds with the state, as for the router. A curve in a reply has at most 200 points, and a reply stays below 25,000 tokens |
| A326 | The numbers of a result can be exported as CSV, by the user anywhere, by an agent as a new file inside the project |
| A327 | In a KiCad schematic, the texts `.tran`, `.ac`, `.op` and `.dc` become a test setup called "KiCad"; other such texts are listed. Sources drawn there stay components with a source as their model and act in every test setup, unless a test setup can hold them (A410). Pins belong together as the file says, otherwise as in A320. A model that is refused costs only the model. When a project is saved for KiCad, data sheet models are written as model text, and all model files go into the folder `<project>.models`. A444 changes that: every model gets a file of its own there |
| A328 | In the own library, the text of a model lies beside the symbol in `Own.models`, and the symbol names it the way KiCad does. So KiCad can use it, too |
| A329 | The release gets the number 0.3.0 and the project files schema version 3. Projects of 0.2.0 are upgraded when opened, and 0.2.0 cannot open them afterwards |
| A330 | The numbers in Q20 to Q24, in P10 and P11, and how exact the tests of the simulator are |
| A331 | allsmith in a folder that ngspice cannot use (F51): the error says so and asks the user to move it, as for the router |
| A332 | Simulation opens below the schematic in the tab Circuits. A click on a net adds its curve. The run before is drawn in grey and can be hidden |
| A333 | `scripts/fetch-simulator.ps1` builds ngspice from a fixed version of its source, without parallel computing, sound, models in the OSDI format, `filesource` and everything that starts programs, and keeps only the program and four of its files with analog models |
| A334 | A model for one op-amp can be used for each half of a double op-amp; the supply pins are shared |
| A335 | A source and a measurement in a test setup name their two ends `plus` and `minus`. Without `minus` it is the 0 V net |
| A336 | A ground symbol (A303) is a supply symbol whose name begins with `GND` or `Earth` |
| A337 | Besides A304, `R47` is 0.47 Ω, and `1g` is the same as `1G`, as in one of KiCad's demos. Behind the size may stand ratings in V, W, A or %, and the kind of a ceramic capacitor such as `X7R`. A capacitor or inductor of 0 cannot be read |
| A338 | Held nets that are connected with each other share one 1 GΩ to 0 V (A306) |
| A339 | An agent asks for at most 100 measurements at once, so that all of them fit into a reply (A325) |
| A340 | An edge of a pulse without a given length takes 1/1000 of the shortest of these: the pulse, the pause, 1/1000 of the time. A pulse without a period comes once, and without a width it stays up, which makes it a step. At rest and over frequency, a source has the value that it begins with |
| A341 | Only voltage sources can have an inner resistance (A309) |
| A342 | A test setup gives a pin by component and number, such as `U1.3`. A name such as `U1.GND` is refused, and the refusal lists the numbers of the pins with this name |
| A343 | A measured value is rounded to 6 digits, and limits are judged with the number that is shown (A314) |
| A344 | "Dropped by 3 dB" (A313) means half the power, 3.01 dB below the highest gain, at the first place beside it: towards higher frequencies, or towards lower ones when asked. No signal at all counts as -400 dB |
| A345 | The frequency of a curve is counted from the times at which it rises through the middle between its lowest and highest value. Going back and forth by less than 10 % of the ripple does not count. A ripple below a millionth of the value has no frequency |
| A346 | Over frequency no power is measured. The current and the power of a component that was left out have no value, and the current into a pin that leads nowhere is 0 A |
| A347 | A measurement names the components left out at its nets (A307), but not those that only touch the 0 V net, because nearly every one does |
| A348 | The time that a simulation waits in line does not count towards its 10 minutes (A323). One that was stopped says whether somebody stopped it or the time was over |
| A349 | `get_simulation` shows every recorded curve when none is named, and names those that did not fit into the reply. When the curves of an old simulation had to make room (A301), its measurements can still be read |
| A350 | A319 is widened: `.ic` and `.nodeset` inside a model are passed on, too. They only give voltages to start with. Five of the seven converters of F53 are refused without them |
| A351 | The reader writes shorthand of PSpice in full, because ngspice does not know it: `name value` becomes `name=value` in `.param` and after `PARAMS:`, and `0 .5` inside a formula becomes `0.5`. `exp(x)` is written so that it is exact up to x = 80 and goes on as a straight line only above that (F54). A455 adds the logarithm of it |
| A352 | A value that a file uses but does not define, such as the output voltage `V_out`, has to be given with the model, otherwise the refusal names it. A value that the model declares with a preset can be changed. These numbers are kept with the model in the project |
| A353 | When a model with a `.subckt` from a file takes part, the state at rest is found in two ways: by the simulator, and by switching everything on from zero for 20 ms, then for 0.2 s and 2 s if voltages still change by more than 0.1 %. When the two differ by more than 1 %, or the simulator finds none, the state after switching on counts, and the result says so. A circuit that never settles has no state at rest. Over frequency the simulator starts from the state after switching on. If it does not stay there, there is no result, with the reason. "At rest" takes about twice as long for it. A411 and A412 widen this: also for circuits with two or more amplifying stages, and for up to 2000 s |
| A354 | `LAPLACE` and a part that is missing in the file stay refusals that name the line. The guide for agents and the documentation say that models of switching converters often do not work, and that data sheet values or a source in place of the converter are the other way |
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
| A367 | In detail for A353: voltages below 10 µV and held nets do not count when the two ways are compared. When the simulator cannot work out how the circuit is switched on, the state that it has found counts, and the result calls it unconfirmed. Over time, "from the state at rest" begins at the state that counts. With several runs, the least certain state of all is shown |
| A368 | In detail for A302: a result is also outdated when something that it names is called differently: a net, a component whose pin is measured or recorded, one that is swept or has a tolerance, one with a model, or one that is left out. Also when a measurement, one of its limits or a tolerance has changed, or when other parts are missing in it. It stays current when a symbol is moved, when any other component, a test setup or a model gets another name, or when a connector is added. When the test setup cannot run any more, its result is outdated |
| A369 | In detail for A301: only curves make room for newer ones. Measurements, their limits at that time, and what a result rests on can be read until the project is closed. Whoever wants a curve that is gone is told to simulate again |
| A370 | An agent can read the latest result of a saved test setup, whoever has started it, and learns whether it is outdated. A reply shows at most 100 measurements and says how many more there are |
| A371 | Simulations of a test setup that an agent only sends along do not appear in the window. When an agent changes a saved test setup, the curves that the window shows for it stay chosen |
| A372 | The first run of "random" is the circuit as drawn. It comes on top of the runs that were asked for and counts like them, so with 100 of them "101 of 101 passed" is the best |
| A373 | "Extremes" goes on with those measurements that have a value in the first run, and ends after it when none has. When nothing has a tolerance above 0, both ways are refused |
| A374 | A part that changes a measurement by less than the 6 digits of A343 counts as without influence. For each measurement at most 10 parts are listed, the strongest first |
| A375 | The field `Tolerance` (A317) is read as `5%`, `5 %`, `±5%`, `+/-5%` or `0`. Anything else could mean something different, such as `5`, a letter code, `+80/-20%`, or 100 % and more: then the part stays as drawn, and the result names it. An empty field counts as none |
| A376 | A sweep can change parts that are simulated by their value, and constant sources. A resistor can go down to 0, a capacitor or inductor cannot |
| A377 | A run that fails counts as not passed. The first 10 are listed with their values, together with the number of all. When every run fails, the simulation has failed with the first error. A missing simulator ends all runs at once |
| A378 | All runs of a simulation share its 10 minutes (A323). After a stop, the finished runs count as the latest result. Its limits are violated or undecided, never passed |
| A379 | A sweep keeps the curves of all its runs, up to 1 GB together. Tolerances keep those of the first run and of the runs with a lowest or highest value |
| A380 | The simulation panel shows at most 8 curves at once. Until somebody chooses, it shows what is measured. Voltages and currents, or dB and angle, stand in two drawings, one above the other |
| A381 | While the panel is open, a click on a net or pin selects it as usual and also adds its curve or takes it away. For a pin that is the current into it. When that was not recorded, a button adds it to the test setup |
| A382 | Dragging over the curves shows that part, the wheel zooms at the pointer, the right or middle button or Shift moves, and Home, F or a double click shows everything. The height follows what is visible, and the visible part stays the same from run to run |
| A383 | At rest, all values stand in a table, those that somebody has clicked first. A value that does not exist stands there with its reason |
| A384 | The schematic keeps 55 % of the height when the panel opens, and can be given 15 to 85 %. "Simulate" in the toolbar opens and closes the panel. Every view has its own panel, test setup and curves |
| A385 | A simulation that somebody has stopped leaves no message, one that took longer than 10 minutes does. The advice to begin with everything at 0 V appears only when there is no state at rest and the test setup does not begin that way already |
| A386 | What can be read in two ways is refused: a number such as `4K7` or `5d3`, a formula such as `a<b<c`, a name that would mean something else where it is used than where it is written, and two models of the same name in a file. Capitals make no difference |
| A387 | Besides A319 and A354, these are refused: `FREQ`, `SDT`, `SFFM`, charges given with `Q=`, variants with `AKO`, tolerances with `DEV` and `LOT`, ideal diodes, soft switches, MOS models of other levels than 1, 2, 3, 7, 8, 14, 49 and 54, nets that are the same in the whole circuit, and a part that is called with other nets or values than it has |
| A388 | A model with all that it uses has at most 2 MB, 9 parts within one another, 100 brackets within one another, 100 functions that call each other, 100,000 characters in a statement and 100 in a name. All models of a file have at most 32 MB together, counting all that the reader writes for them on the way. Real files need up to 6 times their own size, and a file of 2 MB that is made to keep the reader busy does so for up to 1.4 s (measured). What a model does not use is dropped, and what several of its parts use is copied into each |
| A389 | `mfg=` and `type=` in a `.model`, and starting voltages outside of parts, are left out and listed. A bare `.model` of a resistor, capacitor or inductor needs the number `value`, because it only says how a value changes |
| A390 | A new test setup is empty, calculates at rest and opens in its form. A copy gets the next number behind its name. Deleting one does not ask, because undo brings it back. Each finished entry in the form is one undo step |
| A391 | A new source, load or measurement first asks for its place, which is clicked in the schematic or typed. Until then, a click there goes to that field alone. A net without a name is saved as one of its pins. A place that does not exist can be typed, and the start says that it is missing |
| A392 | A new source gives 5 V, a new load draws 10 mA. A sine has 1 kHz, pulses last 0.5 ms and come every 1 ms. Over time begins with 10 ms, over frequency with 10 Hz to 1 MHz |
| A393 | A measurement names itself until somebody gives it a name. Its limits go when its unit changes. With another calculation, the measurements turn into those that fit it |
| A394 | The source that is the input over frequency cannot be deleted. When a source gets another name, the calculation and a sweep that name it follow |
| A395 | The form stands left of the results, and fills a narrow pane. A refusal stands beside the entry or field it is about, also when another one was edited |
| A396 | Which curves somebody looks at belongs to the view and is not saved with the test setup. An agent can save a choice with it, and the window begins with that |
| A397 | A page or board that nobody has moved or zoomed stays whole when its pane changes its size, so that the panel does not cut it off. That holds for circuits, boards and the pictures of the library, also without a simulation |
| A398 | Over time, and while everything is switched on to find the state at rest, the simulator steps by Gear's rule and with its strictest control of errors (F60). A swing without any losses fades by 1 % in 16 periods, which the usual rule would keep |
| A399 | A switch whose resistance is higher when it is on is written the other way round, which describes the same switch (F61) |
| A400 | The comments directly above a model and below its first line are shown when somebody has to say which pin is which: at most 40 lines of 200 characters. They get neither into the project nor to the simulator |
| A401 | Every value of a data sheet model is from 1e-15 to 1e15, or 0 where that makes sense. Real parts are far inside, and beyond it a calculation could become infinite |
| A402 | In detail for A326: the table has a line for each point that the simulator has calculated and a column for each curve, with every digit. Several runs stand one below the other, with the number of the run and the swept value in front. Voltages are called `V(OUT) [V]` and currents `I(R1.1) [A]`, and over frequency each has its size in dB and its angle. A net that nothing holds is marked as floating. Columns are divided by commas and numbers have a decimal point, whatever Windows is set to |
| A403 | A table has at most 1,048,576 lines, which is what Excel opens, and 10 million numbers. A larger one is refused with the advice to choose fewer curves or a part of them. The window exports the curves and the part that it shows. An agent chooses nets, currents and a part, or gets everything |
| A404 | The models of a project stand in a folded group of their own in the tab Circuits, under the symbols, with who uses each of them below its name. A click opens nothing. Two models of the same name are told apart by who uses them, such as `LED (D1)` and `LED (unused)` |
| A405 | The details of a component have one field "Simulation". It offers what the value gives, or that there is no model, being left out on purpose, each model of the project, values of a data sheet, and a file. Below it stands where the behaviour comes from: the value as it was read, the file, the data sheet, or that it behaves like any part of its kind |
| A406 | A component that gets a model of the project, which another one with the same symbol has already, takes over its pins without a question. A button gives a model to all components with the same symbol and value ("Also for D2 and D3"). Several components that are selected at once have no field for it |
| A407 | "Change values" of a data sheet model keeps its name and pins and concerns this component only. The others keep the old values until somebody clicks "Also for". The fields begin empty, with a usual value in grey, and something that cannot be read blocks the button, also in a field that may stay empty |
| A408 | Of a file, the window suggests the only whole model, or the one that is called like the value of the component. Pieces that belong to other models stand at the end. What was not taken is listed with its reason and line |
| A409 | In the table of pins every pin of the model needs an answer, and "Stays open" is one. Pins of the component that nobody has chosen, or that are chosen twice, are pointed out but allowed. A step back keeps everything that was typed |
| A410 | Changes A327: a source that is drawn in the schematic becomes a source of the test setup "KiCad", with the name of its component and at its pins (`V1.1`, `V1.2`), when a test setup can hold it: constant, sine, pulses or points. The component is then left out on purpose. The setup also comes without a command, and then calculates at rest. Other sources, such as exponential ones, sines that fade and formulas, stay components with a model. Noise, random and modulated sources are listed instead, because ModelReader takes only pulses, sines, exponential curves and points. Saved for KiCad, a source of the setup that belongs to a component becomes KiCad's own again, as it is in the first test setup that does not sweep it. Its inner resistance has no place there and is listed. So a second test setup has no supply until somebody gives it one or copies "KiCad" |
| A411 | Goes on from A353: the second way is also taken when at least two amplifying stages take part, because then a circuit can have several states at rest (F63). An op-amp, a comparator, a switch from a file and a whole part from a file count as two stages, a transistor or a regulator as one. When there are two such parts or more, they get a push of a few nanoamperes, and a MOSFET without a given capacitance the least that real ones have. Which side of two equal halves comes on is chance in reality and decided by the push here |
| A412 | Changes the times of A353: everything stays switched on for 20 ms, then ten times as long, up to 2000 s, until the voltages hold still. A state that the simulator does not find near those voltages gets more time as well (F64). A circuit that still moves after 2000 s, or that takes the computer longer than 60 s for one of these times, has an unconfirmed state at rest. One that swings without end has none, and the error says so. When the steps on the way there get too short, the last try is less exact (1e-12 C, as in A438). Nobody is told, because only the state where it ends counts, and that one is still compared with what the simulator finds there |
| A413 | Commands come from the texts in the schematic first, then from the workbook of KiCad's simulator, with one test setup for each of its tabs. Equal ones come once. A `.dc` sweep with more than 50 values is thinned so that both ends stay, and that is listed. So are texts that couple coils and options for the simulator, because a test setup has no place for them |
| A414 | A symbol of KiCad's library that says for the simulation that it is a diode or a transistor (`Sim.Device`), but names no model, gets the simulator's usual part and is called generic. These are most ordinary diodes (126 of 138) and single bipolar transistors (173 of 184). Apart from KiCad's simulation symbols, no LED, no Zener or Schottky diode and no MOSFET says so, and they begin without a model. Symbols that are sources get none. Of KiCad's own model files only the one for its simulation symbols is known, from the copy in the shipped library, whatever is installed |
| A415 | A model that cannot be used costs only the model, and the answer to the change names it with the reason, the file and the line. The window says it in the message bar, with a button for the list, each time such a part is placed |
| A416 | Where the values of a data sheet (A318) leave something open, a model does what usual parts do. Diodes: at a hundredth of the current the voltage is still 70 %, for LEDs 80 %. It falls by 2 mV per kelvin, breakdown begins at 1 % of the forward current, and the capacitance is the one without voltage. A diode or LED that blocks has 1e8 times its resistance forwards (F65). Zener diodes: 0.75 V forwards at the Zener current, no change with temperature. Bipolar transistors: gain and base voltage count at 5 V, 100 V Early voltage, 150 MHz transit frequency, and above 2 V several junctions in a row as in a Darlington. MOSFETs: the threshold counts at 250 µA, the whole input capacitance lies between gate and source, unless the charge between gate and drain is given (A458), a diode leads from source to drain, and off they have 1e11 times their on-resistance, but at most 1 GΩ |
| A417 | The same for chips and the rest. Op-amps: a gain of 100 dB, no input current, an offset of 1 µV, and an output that keeps its distance to the supply. Comparators: they work from 1 V on, and a push-pull output is equally strong both ways. Regulators: 0.2 % less at the highest current, a limit at 1.02 times it, a dropout that goes with the current, 1 MΩ backwards. A resistance of 0 is left out in batteries and capacitors and counts as 1 mΩ in coils, fuses and closed switches. An open switch has 1e12 Ω |
| A418 | A component goes into the own library under its value, such as `Own:BAT54`, with symbol, footprint and simulation model. Without a value of its own it keeps the name of its symbol. A footprint that no library has, as most of those in KiCad's projects, goes into the own library, too, with a number behind its name when another one has it there. A symbol that is added takes a model along only when all its components that have one have the same one at the same pins. Otherwise the answer says that they differ |
| A419 | A part of the own library brings its model along even when the project has a copy of its symbol already. If that copy lacks a pin that the model needs, the part comes without the model, and the answer names the pin |
| A420 | "Add to own library" stands in the details of every component, also of one without a model, and asks before it replaces a part. An agent names the component by its reference. When several circuits have it, the refusal lists them |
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
| A434 | A pin of a model that KiCad's list of pins does not mention belongs to the pin of the symbol with the number of its place, as KiCad's own simulator has it |
| A435 | A net called `GND` inside a model is 0 V when it is no pin of it, as in KiCad's simulator, LTspice and most others. PSpice takes it for a net of the model's own. None of the 90 files of P11 has one, but KiCad's demo of an audio amplifier does. A function with such a net is refused, and so is a part or model of that name |
| A436 | The points of a `TABLE` are numbers or names of values, also when the table is a source (`E1 a b TABLE {…} = …`), for which ngspice has a form of its own that rounds the corners. Numbers that fall are refused. When values that somebody sets make the points fall, the simulation fails and says which model it is. Before, it calculated nonsense without a word |
| A437 | `AC` at a source inside a model is left out, because over frequency only the input of the test setup has a signal. Otherwise the curves would show the sum of both and not the gain |
| A438 | Over time, the simulator can give up because no step is short enough for its accuracy (F62, F68). Then the same calculation runs again with a coarser one, up to twice: a charge may be wrong by 1e-12 C, and after that by 1e-11 C, instead of 1e-14 C. Each run of a sweep or of tolerances decides for itself. All tries share the 10 minutes (A323), and "Stop" ends each of them. When the last one gives up too, its error is told. Apart from the way to a state at rest (A412), nothing else is tried again. The result counts the runs that needed it, and window and agents say that quick changes at small capacitances or with small signals can be less exact |
| A439 | Over frequency, the simulator calculates exactly at the lowest and the highest frequency. When the points per decade do not fit into the range, there are a few more of them, never fewer. Below a decade the steps are equal in hertz, and the first one is at most as wide as asked for |
| A440 | The simulator does not record the moment of switching on. What is asked for before the first recorded point, such as the voltage at time 0, has the value of that point |
| A441 | Goes on from A410 and A413. Test setups stand in the order of their texts on the page, from top to bottom, and the sources in the order of their references. A circuit has at most 200 test setups, and further commands are listed. A largest step that `.tran` names is taken over. Without one, KiCad's usual step counts only when it is finer than a thousandth of the duration. Of a sweep with more than 50 values, or 20 temperatures, as many are kept as fit with equal distances and both ends, and that is listed. A second swept value and the time from which KiCad records are listed, too. Over frequency, the first source with a small signal is the input. Another size than 1 V and further such sources are listed, and `.ac lin` becomes 20 points per decade. Curves such as `V(/out)` of a tab become the shown curves of its test setup, and others are listed. A source whose two pins are not at two nets with other pins is listed. A workbook that is damaged or missing never keeps the project from opening |
| A442 | Goes on from A414. A model that KiCad builds from numbers in the schematic is called after the value of its component, one without numbers after its kind. The first is a model of its own, the second is generic. A potentiometer becomes two resistors. The fourth pin of a transistor counts only when KiCad's list of pins names it. Kinds that ModelReader does not know, such as MESFETs, VBIC and HICUM transistors, program code and IBIS, are listed. A component that gets no model keeps KiCad's fields for it as they are, and they are written again |
| A443 | Without fields for a simulation, only the value of a resistor, a capacitor or an inductor says something, and it is read as KiCad reads it. Where allsmith reads the same, the component stays without a model. Where KiCad reads more, as `1U` at a capacitor in an old schematic, it gets a model with that size. A value that says nothing is not worth a message, except at a source |
| A444 | Changes A327: saved for KiCad, each model gets a file `<project>.models/<its name>.lib`, always as a part (`.subckt`). Comments above it keep its name, the file it came from, that it is generic, and the values of its data sheet. So all of that comes back when the project is read again. A model from data sheet values stays one as long as nobody has changed its text in the file. Otherwise it is a text from then on |
| A445 | The parts in all model files of a saved project have different names, because KiCad's simulator gets all files at once (F56). The later one gets `_2` and comes back with that name |
| A446 | KiCad knows neither several copies of a model in one component (A334) nor one pin of a component that is two pins of its model. Such a component gets a part around them, called `<name>_x2`, which is dissolved again when it is read |
| A447 | A component that is not fitted is excluded from KiCad's simulation, because KiCad would simulate it. Read again, that does not count as left out on purpose, and its model stays |
| A448 | In a circuit with a test setup, a value that KiCad would misread, such as `4k02` or `1F`, is given to it as a number as well |
| A449 | Each test setup is listed as something that KiCad has no place for, and so are the inner resistances of drawn sources. Edges of pulses that nobody has given are written as numbers. Commands that stand as texts on a page stay there. What stood only in KiCad's workbook, such as its tabs, does not come back |
| A450 | KiCad's model files (`*.sp` beside its symbols) lie in the packed library, whose format is 2 from now on. They are found in whatever case their name is written |
| A451 | Goes on from A328. Each symbol of the own library has a model file of its own, `Own.models/<file of the symbol>.lib`. So a symbol that is replaced gets another model, and all others keep theirs. One that is replaced by a symbol without a model leaves its file there, unused. Two models with the same names of parts but another text do not get along in KiCad, so the later one gets `_2` |
| A452 | A symbol of the own library names its model file with the whole path, because KiCad looks for anything shorter in the folder of the project. The path never gets into a project of allsmith, but KiCad copies it into its schematic when such a symbol is placed there. When the library is moved, allsmith still finds the file, KiCad only after the symbol was added again |
| A453 | A model that cannot be written keeps its symbol out of the library, with the reason. Symbols of the own library open only files inside its folder, and KiCad's own |
| A454 | `//` begins a comment, like `;`, anywhere on a line but within quotes, as in ngspice. KiCad's own model file has one |
| A455 | Goes on from A351. `log(c+exp(x))` with a number or a name as `c` is written as `if(x>0, x+log(1+c*exp(-x)), log(c+exp(x)))`, which is the same and exact for every x (F70). `exp` stands there as a power of e. Everywhere else `exp` keeps the straight line above 80, because beyond it the simulator would need a step for each unit of x |
| A456 | A component that gets another value keeps its simulation model, and remembers for which value it got it. As long as the two differ, the check of the circuit warns (`model_of_old_value`), so the reply to the change names it, and every result that rests on the model says so. This ends when the component gets a model again, also the same one, when it is left out on purpose, or when its old value comes back. It does not begin with a generic model, which holds for any part of its kind, nor when the component had no value before, nor when the model is called like the new value. Capitals only count where they tell a thousandth from a million, as in 1m and 1M. A result from before the change counts as outdated. An accepted warning counts again when the value changes once more. Projects saved earlier do not know for which value a model was chosen, so a difference that is already in them stays silent. While it warns, an accepted missing footprint of the same component counts again as well, until the component gets its model |
| A457 | A component whose model belongs to an older value goes into the own library without that model, and the reply says so. Saved as KiCad project, the model goes along as before, and the component is listed, because KiCad has no place for the difference |
| A458 | Goes on from A318 and A416. A MOSFET also takes the charge between gate and drain (Qgd) and the drain voltage with which that was measured: both or none, and only together with the input capacitance. The quotient of the two lies between gate and drain, the rest of the input capacitance between gate and source. A quotient that is not below the input capacitance is refused, naming the values. Tool and form ask for the supply of the circuit instead of the voltage of the data sheet, if the supply is lower (F71). So a fast edge at the drain lifts the gate, and switching takes the time that the charge asks for. Without these values the model says what it lacks: in the reply when it is made, in the window, and in every result that rests on it. That the diode of such a MOSFET stores no charge, that nothing lies between drain and source, that the resistance inside its gate is missing, and that the lift of its gate is therefore a rough estimate, stands only where the values are entered |
| A459 | Goes on from A333 and A398. Over time, the currents of a step have to settle to 1 pA, as usual. After 10 rounds of calculation 1 nA is enough, because beside high currents rounding alone is more than 1 pA (F72). The limit of a thousandth, the voltages, the choice of the steps, and the calculations at rest and over frequency stay as they are. It is a change in the source of ngspice, made by `scripts/fetch-simulator.ps1` and named in the `README.txt` of the simulator |
| A460 | Goes on from A333 and A459. Over time, the simulator chooses the order of its equations by comparing each number with those in its row as well, not only in its column. Otherwise the current of a source can get lost in rounding (F73). Both comparisons use the threshold of a thousandth that ngspice has for columns. The order stays as it was at rest, where large circuits could take many times as long, and over frequency. Like A459 it is a change in the source of ngspice, made by `scripts/fetch-simulator.ps1` and named in the `README.txt` of the simulator |
| A550 | The open page of a circuit has a trash beside its size, below the schematic. The chosen test setup has one beside the pencil, in the header of the panel. Their menus no longer have an entry for it, because the owner did not find it there. Whether a question comes first stays as in A235 and A390. The trash of the only page is locked and says why (A203) |
| A551 | A double click on the trash of a page or of a test setup deletes one and not two, although the next one takes its place at once. That is what the form does with its items (A430) |
| A552 | Deleting a test setup in the window also stops its simulation, whoever has started it. Otherwise it would go on unseen for up to 10 minutes, and the next one would have to wait for it (A323). Undo brings back the test setup with what its finished runs had found (A378), but does not go on with the others |
| A553 | Goes on from A551. In every list of the window a double click deletes one and not two: steps of a part, the parts, circuits and other documents of a project, parts and joints of an assembly, fields of a component, constraints of a sketch, net classes and the nets in them, and recent projects. A cross that only takes something out of a choice, as in a form or among the curves, still does so with every click, because people empty a choice with quick clicks and can choose it again |
