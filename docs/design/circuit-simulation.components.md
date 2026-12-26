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
  - SimulationModel{name, origin, either text with the entry to use and its pins, or a kind with data sheet values}. A document of the project, like a symbol.
  - Component gets: a model with the pins that belong together, once or for each unit (A334); or "left out on purpose"; or nothing.
- **New edits:** add, change and delete a test setup; set the model of components. Renaming a net also changes it in the test setups. A model in use cannot be deleted (IN_USE).
- `quantity(text)` reads values such as `4k7` (A304). Whatever shows or uses a component's value as a number goes through it.
- Pure: no I/O.

### DocModel (modified) · Pure
- A project also lists simulation models, in the folder `simulation-models/`. Files get schema version 3, and versions 1 and 2 are upgraded when read (A329).

## Library

### ModelReader (new) · Pure
- **Interface:** `read(text)` → the models in it, each with name, kind, pins and its text made of known statements only; what was left out, with its lines. MODEL_REFUSED(line, statement, reason), for one model or for the whole file.
- It works with a list of what is allowed, not of what is forbidden: statements, kinds of elements, kinds of models, functions, and the words that may follow each of them (A319). Lines are taken apart and put together again, so nothing gets through that was not understood.
- A model that names another one takes it along when it is in the same file, otherwise it is refused, naming the missing one.
- Shorthand of PSpice and `exp` are written in a form that ngspice reads as meant (A351). Starting voltages inside a model stay (A350).
- Each model lists the values that it needs from outside and those that it declares with a preset (A352).
- **Security:** called when a model is added and again before each run, because files of a project can be edited by hand.
- Pure: no I/O.

### ModelMaker (new) · Pure
- **Interface:** `lines(kind, values)` → the text of a model with its pins; `check(kind, values)` → INVALID_ARGS naming the values that contradict each other. `kinds()` says which values each kind takes, with units and usual numbers, for the window and the agents' tools.
- Pure: no I/O.

### KicadFormat (modified) · Pure
- Reads the fields `Sim.*` of symbols and components, older forms from before KiCad 7 only as far as "excluded from simulation"; model files that are handed in; and texts with `.tran`, `.ac`, `.op`, `.dc` (A327). Writes models back as `Sim.*` with a model file each. Test setups are listed as what KiCad has no place for.
- Depends on: ModelMaker

### PartLibrary (modified) · Full
- The shipped library keeps the generic models of its symbols, together with KiCad's file of built-in models. `add` also writes the model of an own part into `Own.models` (A328), and `item` gives it back. **Failure behavior:** a model file that is missing → the part is found without a model and listed. Session checks the text when the part is added.

### Seams inside Library

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S110 | KicadFormat → ModelMaker | call | text of a data sheet model, for saving as KiCad | none, checked input | T-SEAM-68 |

## Storage

### ProjectStore (modified) · Full
- The folder `simulation-models/`. When a KiCad project is read, also the model files that it names, inside its folder and in KiCad's own symbol folder; any other is listed as missing. Files of an export as CSV.

## Session

### Session (modified) · Full
- **New operations:** add a simulation model from text or from a file, with the values it needs (A352), or from values of a data sheet; set the model of components. Errors: MODEL_REFUSED, PINS_UNMATCHED(both lists), those of ElectronicsModel. All leave the state unchanged.
- **Invariants:** no model text gets into a project that ModelReader has not let through. Adding a model and giving it to components is one undo step.
- Opening a KiCad project and adding a part from a library bring their models along in the same change. A model that is refused costs only the model and is listed.
- Agents cannot write the own library, with or without a model (D51).
- Depends on: ModelReader

## Simulation

### DeckWriter (new) · Pure
- **Interface:** `write(circuit state, models, setup, changes of this run)` → deck{text, names, what it rests on}, or SETUP_INVALID(field, reason), NOTHING_TO_SIMULATE, TOO_MANY_STEPS(what would fit), MODEL_REFUSED.
- **What it rests on:** components left out, with the nets they touch; generic models; held nets; how many parts there was nothing to simulate for.
- Nets, components and models get neutral names, and the table leads back. Every number is written by us, without letters such as `k` or `M`. So no text of the user reaches the simulator except model text that ModelReader has put together.
- With a model from a file, "at rest" gets a second text that switches everything on from zero, and "over frequency" takes the voltages found that way as its start (A353).
- Each model with text is wrapped into a part of its own, so equal names in two files do not meet (F48). A pin whose current is asked for gets a source of 0 V in its way, because the simulator only knows currents through sources.
- Finds held nets by following what conducts at rest from the 0 V net: resistors, inductors, sources, diodes, transistors, and every pin of a model with text. Capacitors do not count.
- The same circuit and setup always give the same text, whatever the places of the symbols. SimulationJobs compares texts to find out whether a result is outdated (A302).
- Pure: no I/O.
- Depends on: ModelReader, ModelMaker

### RunPlanner (new) · Pure
- **Interface:** `plan(setup, parts)` → the first runs, each a list of changed values; `next(measured so far)` → more runs, or none. SETUP_INVALID when there would be too many runs, or nothing to measure for "extremes".
- "Extremes" takes two stages: one run as drawn and one for each part at its upper end; then two for each measurement, with every part at the end that lowers or raises it. A part that has no influence stays as drawn.
- "Random" values come from a small generator of our own, started with the number in the setup, so results can be repeated on every computer.
- Also says how many parts have no tolerance (D81).
- Pure: no I/O.

### CurveReader (new) · Pure
- **Interface:** `read(result bytes, log, names)` → curves, or NO_SOLUTION(places, time), SIMULATOR_FAILED(reason). A place is a net, a component or a source.
- Takes nothing on trust: numbers of variables and points are checked against the length, names against the table, values against infinity and "not a number".
- Pure: no I/O.

### CurveMeter (new) · Pure
- **Interface:** `measure(curves, measurements)` → value or why there is none, passed or failed; `spread(runs)` → lowest and highest value with the run that gave it; `thin(curve, part, points)` → fewer points that keep every highest and lowest one; `at_rest(simulator, switched on)` → which state counts and why, or still changing (A353); `value_at(curve, place)`.
- The steps of a simulation are uneven, so averages are weighted by time.
- Pure: no I/O.

### SimulatorClient (new) · Full
- **Interface:** `run(deck text, longest, stop)` → result bytes and log, SIMULATOR_UNAVAILABLE(what to do), SIMULATOR_FAILED(reason, log), TOO_LATE, STOPPED.
- **State:** idle → running → idle.
- **Invariants:** nothing remains of a run. The simulator reads no start-up file of the user, only ours.
- **Failure behavior:** files missing, or a folder with letters that it cannot use (F51) → SIMULATOR_UNAVAILABLE saying what to do. Exit code 1 → the last lines of its log, without private folders. Over its memory or the size of its result → ended, SIMULATOR_FAILED. Over its time → ended, TOO_LATE. More steps than the computer has free memory for → the simulator does not begin, SIMULATOR_FAILED saying so. Nothing is tried twice.
- **Security:** fixed path next to the executable; limits of A324; an environment with nothing but Windows' own folder and the temporary one. **Concurrency:** one run at a time. **Observability:** duration, exit code and size of the result; the log only when it failed.
- Depends on: HelperProcess, ngspice

### SimulationJobs (new) · Full
- **Interface:** `start(circuit, saved or sent setup, actor)` → job; NOT_FOUND, SIMULATOR_BUSY, and what DeckWriter and RunPlanner refuse; `wait(job, seconds)`; `stop(job)`; `latest(setup)` → result, the one before, outdated or not; `curves(job, which, part, points)`; `export(job)` → CSV text; `stopForAgents()`; `finish()` when the program ends or the project is closed. A listener hears of progress and of the end. Eight operations, because it is the only entry to the subsystem; it decides nothing about circuits, curves or runs itself.
- **Data:** results in memory, by test setup or by job (A301). A result holds curves, measurements, what it rests on, its deck text, revision, time and actor.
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
- **Failure behavior:** one of several runs fails → it is listed with its values, and the others count.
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
- **Extended:** `edit_circuit` adds, changes and deletes test setups and sets the models of components; `get_circuit` lists test setups and models, and which components have none; `export_file` writes the numbers of a result as CSV; `delete_item` and `rename_item` take simulation models.
- `simulate_circuit` and `get_simulation` cannot be used in scripts, like all long work (D15). A script that tries is told to call them by themselves (NOT_IN_SCRIPTS).
- Depends on: SimulationJobs

### McpServer (modified) · Compact
- Uses the simulator next to it when it hosts the session itself. **Failure behavior:** when its client goes away, a running simulation is ended. Nothing is saved, because a simulation changes nothing.
- Depends on: SimulationJobs

## Desktop

### AppShell (modified) · Compact
- Commands to start, stop and read simulations and to export numbers; the event `simulation` carries progress and the end. **Failure behavior:** as in release 1. Closing the window or the project ends a simulation without asking, because no work is lost. Locking agents out stops theirs.
- Depends on: SimulationJobs

### SimulationUI (new) · Compact
- **Interface:** below the schematic: choose, make and change a test setup; run and stop; curves with zoom, values at the pointer and the run before in grey; a table of measurements; what the result rests on, with a way to each component; export as CSV.
- Its groups of files: `setup/`, `curves/`, `results/`. Other features use its `index.ts`.
- **Failure behavior:** an error stands beside the field or the setup it is about, and the last result stays. It shows only what the jobs report.
- **Security:** names of nets, components and models are shown as text, never as HTML.
- Depends on: AppShell

### CircuitUI (modified) · Compact
- The details of a component show its simulation model and where it comes from, and take one from a file, from values, or from the project; a table joins pins when they do not match. While simulation is open, a click on a net or pin adds its curve.
- Depends on: SimulationUI

### PanelsUI (modified) · Compact
- Simulation models stand under the circuits in the tab Circuits, beside the symbols (D59 of release 2), and can be renamed, and deleted when nothing uses them.

### Seams inside Desktop

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S116 | SimulationUI → AppShell | Tauri IPC | start, stop, result, curves, change of a setup | error shown beside the setup | T-SEAM-66 |
| S117 | CircuitUI → SimulationUI | call | the panel below the page, and the net or pin that was clicked | none | T-SEAM-67 |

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

Accepted by the owner on 2026-12-27.

| ID | Default |
|---|---|
| A300 | The non-goals in section 1 of the [design](circuit-simulation.md#1-requirements) |
| A301 | Results stay in memory until the project is closed. They are neither saved nor undone. For each test setup the latest result and the one before are kept, all together up to 1 GB; beyond that the oldest go first |
| A302 | A result is outdated when the simulator would now get another text than it got then. So moving a symbol changes nothing, and undoing a change makes the result current again |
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
| A320 | The pins of a model are matched with those of the component by number, or by name if that is clear. Otherwise the refusal lists both, and user or agent say which belong together. Nothing is guessed by order |
| A321 | A model belongs to the project, like a footprint. Several components can use it. When a component gets one, others with the same symbol and value get it only when asked. One that is in use cannot be deleted |
| A322 | Parts from KiCad's library bring its generic model along when they are added. Components that are there already do not change |
| A323 | One simulation runs at a time for each project, up to 8 wait in line, more are refused. One takes at most 10 minutes. Stopping keeps the finished runs of a sweep or of tolerances, marked as incomplete |
| A324 | The simulator runs with the priority "below normal", as a single process, with at most 2 GB of memory and 1 GB of results |
| A325 | An agent's call returns after at most 40 seconds with the state, as for the router. A curve in a reply has at most 200 points, and a reply stays below 25,000 tokens |
| A326 | The numbers of a result can be exported as CSV, by the user anywhere, by an agent as a new file inside the project |
| A327 | In a KiCad schematic, the texts `.tran`, `.ac`, `.op` and `.dc` become a test setup called "KiCad"; other such texts are listed. Sources drawn there stay components with a source as their model and act in every test setup. Pins belong together as the file says, otherwise as in A320. A model that is refused costs only the model. When a project is saved for KiCad, data sheet models are written as model text, and all model files go into the folder `<project>.models` |
| A328 | In the own library, the text of a model lies beside the symbol in `Own.models`, and the symbol names it the way KiCad does. So KiCad can use it, too |
| A329 | The release gets the number 0.3.0 and the project files schema version 3. Projects of 0.2.0 are upgraded when opened, and 0.2.0 cannot open them afterwards |
| A330 | The numbers in Q20 to Q24, in P10 and P11, and how exact the tests of the simulator are |
| A331 | allsmith in a folder that ngspice cannot use (F51): the error says so and asks the user to move it, as for the router |
| A332 | Simulation opens below the schematic in the tab Circuits. A click on a net adds its curve. The run before is drawn in grey and can be hidden |
| A333 | `scripts/fetch-simulator.ps1` builds ngspice from a fixed version of its source, without parallel computing, sound, models in the OSDI format, `filesource` and everything that starts programs, and keeps only the program and four of its files with analog models |
| A334 | A model for one op-amp can be used for each half of a double op-amp; the supply pins are shared |
| A335 | A source and a measurement in a test setup name their two ends `plus` and `minus`. Without `minus` it is the 0 V net |
| A336 | A ground symbol (A303) is a supply symbol whose name begins with `GND` or `Earth` |
| A337 | Besides A304, `R47` is 0.47 Ω. Behind the size may stand ratings in V, W, A or %, and the kind of a ceramic capacitor such as `X7R`. A capacitor or inductor of 0 cannot be read |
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
| A351 | The reader writes shorthand of PSpice in full, because ngspice does not know it: `name value` becomes `name=value` in `.param` and after `PARAMS:`, and `0 .5` inside a formula becomes `0.5`. `exp(x)` is written so that it is exact up to x = 80 and goes on as a straight line only above that (F54) |
| A352 | A value that a file uses but does not define, such as the output voltage `V_out`, has to be given with the model, otherwise the refusal names it. A value that the model declares with a preset can be changed. These numbers are kept with the model in the project |
| A353 | When a model with a `.subckt` from a file takes part, the state at rest is found in two ways: by the simulator, and by switching everything on from zero for 20 ms, then for 0.2 s and 2 s if voltages still change by more than 0.1 %. When the two differ by more than 1 %, or the simulator finds none, the state after switching on counts, and the result says so. A circuit that never settles has no state at rest. Over frequency the simulator starts from the state after switching on. If it does not stay there, there is no result, with the reason. "At rest" takes about twice as long for it |
| A354 | `LAPLACE` and a part that is missing in the file stay refusals that name the line. The guide for agents and the documentation say that models of switching converters often do not work, and that data sheet values or a source in place of the converter are the other way |
