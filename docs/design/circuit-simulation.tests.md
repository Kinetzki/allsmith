# allsmith: test specification, release 3

Companion to [circuit-simulation.md](circuit-simulation.md). One row per rule. Probes are inputs that share the expected result; one parametrized test covers them. All tests of releases 1 and 2 keep passing.

The numbers leave a gap after those of release 2, which is still growing. "The RC circuit" is a source that jumps from 0 to 5 V, 1 kΩ and 1 µF: the capacitor has 3.1606 V after 1 ms. "The divider" is 5 V across two resistors of 10 kΩ, with 2.5 V between them. Tests that start the real simulator need `scripts/fetch-simulator.ps1`, as others need OCCT; the contract tests need KiCad 10.

## HelperProcess
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-HELPER-01 | a folder for a run and a small program | it is started and waited for | its exit code; its file can be read up to the given size; afterwards the folder is gone | exit code 0; 1; a file that is too large | integration | R40 |
| T-HELPER-02 | a running helper | the program that started it ends | the helper is gone within 1 s | ends normally; is killed; drops it | integration | Q21 |
| T-HELPER-03 | the limit "one process alone" | the helper tries to start another program | the other program never runs; without the limit it does | directly; through `cmd` | integration | Q22, A324 |
| T-HELPER-04 | a helper that does not end, or takes more and more memory | its time is over; it is stopped; it reaches its memory limit | it is ended within 1 s, and the caller learns which of these it was | | integration | Q21, A324 |
| T-HELPER-05 | a folder that a crash left behind, and one in use | the next helper is started | the first is removed, the other stays; the helper sees only the environment it was given, and no window appears | | integration | Q21, Q22 |

## ElectronicsModel
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-ELEC-20 | a circuit | a test setup is added, changed, deleted, and each step undone | each is one change; schematic, board and bill of materials stay the same | two setups; the last one deleted | unit | R41, D72, R10 |
| T-ELEC-21 | a test setup that uses the net `VOUT` | the net is renamed | source, measurement and shown curve use the new name | a net without a given name, meant by `U1.3`; the component is renamed | unit | R41, A308 |
| T-ELEC-22 | a test setup that uses a net or pin | net or pin disappear | the setup stays and says what is missing; undo makes it whole again | wire deleted; component deleted; symbol with other pins | unit | R41, A308, D14 |
| T-ELEC-23 | a test setup with a wrong field | it is validated | SETUP_INVALID naming the field, nothing changed | time 0; NaN; from above to; lowest above highest; two sources with one name; 10,001 points; points that go back in time | unit | R41, R44, A309 |
| T-ELEC-24 | a simulation model that a component uses | it is deleted | IN_USE naming the components; once nothing uses it, it can be deleted | | unit | R42, A321 |
| T-ELEC-25 | three components with the same symbol and value | one gets a model; then all of them on request; one is left out on purpose | only the one; all three; the last has no model and is not reported as missing | | unit | R42, A305, A321 |
| T-ELEC-26 | the value of a component | it is read as a number | `4k7` 4700; `4.7k` 4700; `0R1` 0.1; `100n` 1e-7; `10uF/25V` 1e-5; `1M` 1e6; `1G` and `1g` 1e9; `1m` 1e-3 | `100n 50V`; `4.7 kΩ`; not readable: `DNP`; empty; `2,2k`; `-5`; `1e999`; `10` for a capacitor | unit | R40, A304 |
| T-ELEC-28 | the data sheet values of a MOSFET | asked what they lack | a sentence without the charge between gate and drain, another one without any capacitance, none with all values | values of other kinds; the charge without its voltage or without the input capacitance is refused, naming both | unit | R42, A318, A458 |
| T-ELEC-29 | a component with a model | its value changes | it keeps the model and remembers the value for which it got it | the old value comes back; the same model given again; left out; two changes in a row; the value taken away and another one given; no value before: no mark; a generic model: no mark; a model called like the new value: no mark; `BAT54` to `bat54`: no mark; `1m` to `1M` with a model called `1m`: marked; a file from before: no mark | unit | R42, A456 |

## DocModel
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DOC-20 | a project of version 0.2.0 or 0.1.0 | opened | the same documents, without models and test setups; its files change only with the next save | | unit | R9, A329, A24 |
| T-DOC-21 | simulation models | written and read again | equal documents, one file each, the same text again | from a file; from values; generic; hostile name | unit | R42, D19 |
| T-DOC-22 | a malformed file of a model, or a component whose model is gone | read | CORRUPT_FILE naming the file; the component is kept and marked | wrong kind; pin without a number; values missing | unit | R42, D14, Q5, A365 |
| T-DOC-23 | a circuit with test setups | written and read again | the same setups, and the same text again | every kind of source, calculation, variation and measurement | unit | R41, D72, D19 |

## CircuitChecker
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-ERC-07 | a component whose model belongs to an older value | checked | a warning that names the component, its model and both values; it can be accepted, until the value changes again | a model that fits; a change of nothing but the simulation brings the check up to date | unit | R43, A456 |

## ModelReader
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-READER-01 | a file with `.model` and `.subckt` | read | each model with name, kind and pins | several in one file; one inside another; small and capital letters; Windows line ends; not UTF-8 | unit | R42, D74 |
| T-READER-02 | long lines, comments and formulas | read | the same meaning, written new; reading the result again gives the same text | `+` lines; `*`, `;`, `$` and `//` comments, also behind and within quotes; `{}` and quotes | unit | R42, A454 |
| T-READER-03 | statements that only matter for a run | read | the models without them, and a list of these lines | `.tran`; `.options`; `.probe`; a `.control` block; `AC` at a source: only that is left out, without a word in the list | unit | R42, A319, A437 |
| T-READER-04 | a statement that starts programs or touches files | read | it is in no text that comes out, however it is written | `shell` in a `.control` block, `.include`, `.lib` with a path, `d_process`, `filesource`, `file=` in a source, over two lines, in capitals, after a `;`, in quotes, inside a formula | unit | Q22, A319 |
| T-READER-05 | a model with something that is not on the list | read | MODEL_REFUSED with line and statement; the other models of the file stay usable | digital `U`; special `A`; encrypted text; unknown function | unit | R42, A319 |
| T-READER-06 | a model that uses another | read | the other comes along; when it is not in the file, a refusal that names it | through two steps; in a circle | unit | R42, A319 |
| T-READER-07 | a file at the edge of what is reasonable | read | refused with the reason, within 1 s, without a crash; one that is made to keep the reader busy ends soon as well | 2 MB and one byte; 100,000 levels of brackets; no line end; zeros; empty; a large part that thousands of others use; `exp` within `exp` in thousands of formulas; functions that call thousands of others; thousands of parts that fail in the end | unit | Q22, A319, A388 |
| T-READER-08 | shorthand of PSpice, and starting voltages inside a model | read | written in full, with the same meaning; the starting voltages stay | `.param a 1`; `PARAMS: a 1 b 2` over several lines; `V(a)<0 .5` in a formula; not joined: node `0` before a gain of `.45`; `.ic`; `.nodeset` | unit | R42, A350, A351 |
| T-READER-09 | a formula with `exp` | read, and simulated with the real simulator | the calculated value at x = 1, 14, 15, 40 and 80, within 0.01 % | in a `.func`; one inside another; in capitals; not touched: `EXP(…)` as the shape of a source; `log(c+exp(x))` for x from -400 to 636: `exp` in front, in a function, squared, with a condition as x, with another number than 1; left as they are: `log10`, a minus, a factor before `exp`, an own function called `exp` | integration | R42, A351, A455 |
| T-READER-10 | a file that uses a value it does not define, and one that declares a value with a preset | read | the first is listed as needed, the second with its preset | used in a `.param`; in a part inside; not listed: `TEMP`, `TIME`, names of nodes | unit | R42, A352 |
| T-READER-11 | the text of a model and a mark | its parts get names of their own | each part has the mark wherever it is named, everything else stays, and no two names become one | a call with changed values; a name that ends like the mark; a `.model` or an element called like a part | unit | R42, A359 |
| T-READER-12 | forms of PSpice that ngspice reads in another way | read, and simulated with the real simulator | the value that PSpice means, or a refusal | `PWR` and `PWRS`; `1e-14A`; `TABLE` beyond its ends; `^` between conditions; a value called `E`; one called `GND` within another; a `.model` with the factor `R=2`: refused | integration | R42, A356, A357, A358 |
| T-READER-13 | a part with comments around its first line | read | they come with the model as notes, never in its lines | above and below; a drawing of the pins; a frame of stars; a bare `.model`; more than 40; a very long one; control characters | unit | R42, A400 |
| T-READER-14 | a switch whose resistance is higher when it is on | read, then simulated with the real simulator at its limits, between and beyond them | the resistances that PSpice's formula gives | worked by a voltage, and by a current at the limits, beyond them and in the middle; numbers and formulas; a switch the usual way round stays as it is | integration | R42, A399 |
| T-READER-15 | a model with a net or a value called `GND` | read, and simulated with the real simulator | 0 V at the net where it is no pin; a pin keeps its voltage, and a value its size | in a formula; in a part inside; behind a part that has such a pin; in a function: refused; a part or model of that name: refused | integration | R42, A435 |
| T-READER-16 | a table, inside a formula and as a source | read, and simulated with the real simulator | the values that PSpice gives at, between and beyond its points; none when the points fall | names of values as points, also negative ones; equal points at the beginning, in the middle and at the end; only one point; numbers that fall: refused; formulas as points: refused; what is simulated is read again and stays the same; `pwl` with names: refused unless it is such a table | integration | R42, A356, A436 |
| T-READER-17 | names that the simulator takes for words of its own | read, and simulated with the real simulator | each has the value that the file gives it | 76 words as the name of a value in 9 kinds of statements, of a function, its parameter, a net, an element, a part and a model; five that no part or model can have: refused | integration | R42, A357 |

## ModelMaker
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-MAKEMODEL-01 | the values of each kind | its lines are made | text that ModelReader accepts, with the pins of that kind | all kinds of A318 | unit | R42, A318 |
| T-MAKEMODEL-02 | the values of each kind | simulated in the circuit of its data sheet | each given value is met within 5 % | all kinds of A318 | contract | R42, A318 |
| T-MAKEMODEL-03 | values that contradict each other | checked | INVALID_ARGS naming both | highest output below the lowest; output above the supply; current 0; 1e300 V; NaN; the charge between gate and drain, divided by its drain voltage, exactly at the input capacitance and above it | unit | R42, A318, A401, A458 |
| T-MAKEMODEL-04 | the list of kinds | read | each value has a unit and a usual number, and those alone give a valid model | | unit | R42, A318 |
| T-MAKEMODEL-05 | usual circuits of nothing but data sheet parts | simulated over time | they run to their end, with plausible voltages and few steps | a rectifier in which all diodes block; an oscillator that is perfectly balanced; a flasher with two transistors | contract | R42, A416, A417 |
| T-MAKEMODEL-06 | a MOSFET with its charge between gate and drain | its drain rises fast while a resistor holds the gate; a constant current switches it on | the gate rises as calculated by hand, and the charge is met within 5 % | N and P channel; without the charge, where the gate stays at rest; a half bridge that runs to its end | contract | R42, A318, A458 |

## KicadFormat
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-KICAD-20 | symbols with `Sim.*` fields | read | a model with its origin "generic", and its pins | own; inherited; built-in kinds; model from a file | unit | R48, R42, A322 |
| T-KICAD-21 | a schematic with `Sim.*` fields and excluded symbols | read | components with their models; excluded ones are left out on purpose; what we lack is listed | model file missing; a model that is refused, with its line; IBIS; the old form of the exclusion | unit | R48, D77, D48, A415 |
| T-KICAD-22 | texts on the page, the workbook of KiCad's simulator, and drawn sources | read | `.tran`, `.ac`, `.op` and `.dc` become the test setup "KiCad" with the drawn sources, others are listed | with units; two of them; `.control`; a tab each; no command: at rest; a source that a test setup cannot hold stays a component with a model; 51 values | unit | R48, A327, A410, A413 |
| T-KICAD-23 | components with models | saved for KiCad and read again | the same models and pins; model files lie in `<project>.models` | from a file; from values, and with its text changed there; generic; left out on purpose; not fitted; two units; several copies; two models with parts of the same name; a source of the setup "KiCad"; a value that KiCad would misread | unit | R48, D77, A410, A444, A445, A446, A447, A448 |
| T-KICAD-24 | a circuit with test setups | saved for KiCad | each is listed as something KiCad has no place for | | unit | R48, D77, D48 |
| T-KICAD-25 | a component whose model belongs to an older value | saved for KiCad | the model goes along, and the component is listed as something KiCad has no place for | | unit | R48, D48, A457 |

## PartLibrary
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-LIB-20 | the shipped library | a transistor with a generic model is looked up | symbol and model, marked as generic | inherited model; model file missing: the part without a model, listed | integration | R42, R43, A322 |
| T-LIB-21 | a component with a model | added to the own library, then used in another project | the model comes along; KiCad finds it in `Own.models`; no file of a project says where the library lies | from a file; from values; the same name with another model; one that cannot be written | integration | R49, D78, A328, A451, A452, A453 |

## ProjectStore
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-STORE-20 | a project with simulation models | saved; the disk fails while saving | the models are there; after the failure the old state is | | integration | R42, Q5 |
| T-STORE-21 | a KiCad project that names model files | read | files inside its folder come along; any other is listed and not opened | `../`; absolute path; network path; link that leads out; 2 MB and one byte | integration | R48, Q22, A19 |

## Session
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SESSION-40 | a component | a model is added from text, a file or values and given to it | one undo step; undo takes both back | for one; for all with the same value | integration | R42, R10, A321 |
| T-SESSION-41 | a model whose pins do not clearly match | it is given to a component | PINS_UNMATCHED with both lists and the comments of the file, nothing changed; with the pins stated it works | other names; one pin more; same number of pins but other names; a name twice; only numbers | integration | R42, A320, A355, A400 |
| T-SESSION-42 | a model that is refused, a file outside the project, or a revision that is out of date | an agent adds it | typed error, and document, revision and undo steps stay as they were | | integration | R42, R14, A19, D20 |
| T-SESSION-43 | an agent and a user | each adds a part with its model to the own library | it is there with its model; an agent replaces none, a user only when asked | a part of this name is there already; a component with a value of its own, without one, with another footprint; a symbol whose components have different models; placed where an older copy of the symbol is | integration | R49, D78, D62, A418, A419 |
| T-SESSION-44 | a KiCad project, or a part of the library, of which one model is refused | opened; added | everything else is there, the component has no model, and the refusal is listed with its line | pins that do not match | integration | R48, D77, A327, A415 |
| T-SESSION-48 | a component whose model belongs to an older value | added to the own library | symbol and footprint go in without the model, and the reply says so | the model given again before: it goes along; a part of the library placed with another value than its own is marked from the start | unit | R49, A456, A457 |
| T-SESSION-45 | a model that needs a value from outside | it is added | without the value MODEL_REFUSED naming it, nothing changed; with it, the number is kept with the model after saving and opening | a value that is not a number; a preset that is changed; a name that the model does not know | integration | R42, A352 |

## DeckWriter
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DECK-01 | the RC circuit with a test setup over time | written | resistor, capacitor, source and calculation, and a table from neutral names to nets and components | at rest; over frequency | unit | R40, R41, A311 |
| T-DECK-02 | each kind of source and load | written | the matching source; an inner resistance stands in series | constant; sine; pulses; points; constant current; resistance | unit | R41, A309 |
| T-DECK-03 | values of components and setup | written | plain numbers without letters for the size, whatever the language of the computer; 0 Ω becomes 1 mΩ | 1 MΩ; 1 mΩ; 1e-12; 5 V | unit | R40, A304 |
| T-DECK-04 | components without a model or readable value | written | they are missing in the text and named, together with the nets they touch | IC; `DNP` as the value of a resistor; no value | unit | R43, D73 |
| T-DECK-05 | parts there is nothing to simulate for | written | they are only counted; when nothing else is left, NOTHING_TO_SIMULATE | not fitted; connector; test point; hole; left out on purpose | unit | R43, A305 |
| T-DECK-06 | a net without a path to 0 V at rest | written | 1 GΩ to 0 V, and the net is marked as held | between two capacitors; input of a part left out; a whole group of nets; not marked: behind a resistor, inductor or source | unit | R43, A306 |
| T-DECK-07 | two models with the same names inside | written | each stands in a part of its own | same name of the model; same `.param`; same inner part | unit | R42, D74 |
| T-DECK-08 | a component with a model | written | its nets stand in the order of the model's pins; pins without a partner stay open | transistor with pins 1 B, 2 C, 3 E; model with C B E | unit | R42, A320 |
| T-DECK-09 | a double op-amp with a model for one | written | two copies that share the supply pins | one half unused; the unit for the supply is missing | unit | R42, A334 |
| T-DECK-10 | a test setup that does not fit the circuit | written | SETUP_INVALID naming field and net, nothing is run | no 0 V net; net gone; pin gone; no input for "over frequency" | unit | R41, A303, A308 |
| T-DECK-11 | two voltage sources at the same two nets | written | SETUP_INVALID naming both | turned round; not refused: one with an inner resistance | unit | R41, A309 |
| T-DECK-12 | names that look like statements | written | none of them stands in the text | net `x\n.control`; component `R1 0 0 1`; value with `;`; setup name `.end` | unit | Q22 |
| T-DECK-13 | the changed values of a run | written | only these numbers differ from the text of the first run | value of a resistor; source; temperature | unit | R45, A315 |
| T-DECK-14 | a circuit that has been simulated | symbols are moved; the change of a value is undone; a value is changed | the same text; the same text; another text | page added; title changed; track laid | unit | R43, D75, A302 |
| T-DECK-15 | a calculation over time | written | the largest step is the smaller one of 1/1000 of the time and 1/50 of the shortest period; more than 2 million steps, or more than 1 GB for all curves, are TOO_MANY_STEPS, saying which time would fit | sine; pulse with a short edge; own step; no source that changes | unit | R40, A310 |
| T-DECK-16 | a model in the project that was changed by hand | written | MODEL_REFUSED with the line, nothing is run | `.control` block; `.include`; a line that the simulator refuses leads to its model | unit | Q22, D74, A436 |
| T-DECK-17 | a circuit that can have several states at rest | written for "at rest" and "over frequency" | for each time up to 2000 s, texts that switch everything on from zero, those with a push before the one without, which comes once more at the end, less exact; the voltages found that way as the start of the calculation over frequency | a model from a file; an op-amp; two transistors; a gate without a capacitance; a single transistor: one text, as before; over time from zero: one text | unit | R41, A353, A411, A412 |
| T-DECK-18 | two models that contain parts of the same name | written and simulated with the real simulator | each has the values it has alone | presets in another order; other pins; a helper beside the part | integration | R42, A359 |
| T-DECK-19 | a coil and a capacitor behind a current that jumps | simulated over time with the real simulator | the coil is quiet soon after the jump, and the capacitor's voltage does not shoot over its end | | integration | Q23, A398 |
| T-DECK-20 | a calculation over frequency | written, and simulated with the real simulator | it ends exactly at the highest frequency, nothing comes from beyond it, and no step is wider than the points per decade ask for | whole decades: the text as before; a decade and more; less than a decade; less than one step | integration | R41, A311, A439 |
| T-DECK-21 | a calculation over time | written less exactly | the same text twice, with a coarser accuracy each time, and nothing else differs | | unit | Q21, A438 |
| T-DECK-22 | a circuit with a MOSFET whose values lack something | written | what the result rests on names the model, its components and what it lacks | with all values: nothing | unit | R43, A458 |
| T-DECK-23 | a component whose model belongs to an older value | written | what the result rests on names the component, its model and both values | a generic model; a model that fits its value | unit | R43, A456 |
| T-DECK-25 | a circuit in which 1 nA begins to flow | simulated over time with the real simulator | its voltage is within 1 % of the one calculated by hand | a small capacitor; the amplifier of a photodiode; a mirror of two transistors | integration | R40, A459 |

## RunPlanner
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-PLAN-01 | a test setup without a variation | planned | one run without changed values, then none | | unit | R40 |
| T-PLAN-02 | a sweep | planned | one run for each value, in their order | list; from, to and count; one value | unit | R45, D79, A315 |
| T-PLAN-03 | temperatures | planned | one run for each; without them 27 °C | -55; 175 | unit | R45, D79, A315 |
| T-PLAN-04 | the divider with 1 % each and a measurement in the middle | planned as "extremes" with the measured values handed back | 5 runs: as drawn, each resistor at its upper end, then 9.9 kΩ and 10.1 kΩ both ways round | two measurements: 7 runs | unit | R46, D80, A316 |
| T-PLAN-05 | "random" with a starting number | planned twice | the same 100 runs, all values within their tolerance; another number gives others | 1 run; 1,000 runs | unit | R46, D80, A316 |
| T-PLAN-06 | tolerances by kind, and components with a field of their own | planned | the field counts before the kind; what has neither stays as drawn and is counted | `5%`; `5 %`; `0`; a text that cannot be read is named | unit | R46, D81, A317, A375 |
| T-PLAN-07 | a variation that is too large | planned | SETUP_INVALID naming the limit, nothing is run | 51 values; 21 temperatures; 1,001 runs; "extremes" with 501 runs | unit | R45, R46, A315, A316 |
| T-PLAN-08 | "extremes" where something cannot be decided | planned | without a measurement SETUP_INVALID; a part without influence stays as drawn; it goes on with those measurements that have a value in the first run, and ends after it when none has | nothing has a tolerance: SETUP_INVALID | unit | R46, A316, A373 |

## CurveReader
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-RAW-01 | the simulator's result of the RC circuit | read | curves with the names of our nets and all points | at rest: one point; over frequency: size and angle | unit | R40 |
| T-RAW-02 | a damaged result | read | SIMULATOR_FAILED, without a crash and without reserving memory for what is not there | cut off; more points promised than there are; number of variables 0; unknown name; NaN; empty | unit | Q21, Q22 |
| T-RAW-03 | a log of a run without a solution | read | NO_SOLUTION with our names of nets, components and sources, and the time | "Timestep too small"; "singular matrix"; result with 0 points; a table whose points fall: found by the line that the log names | unit | R40, Q21, A436 |
| T-RAW-04 | a warning in the log although the exit code was 0 | read | "singular matrix" at a net that was not marked as held is NO_SOLUTION, not a result | not when the calculation began from zero and has a result (F62) | unit | R43, A306 |

## CurveMeter
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-METER-01 | the curve of the RC circuit | the value at 1 ms is measured | 3.1606 V, also between two points | at a point; before the first, such as time 0 when it starts from zero: the value of the first; after the last: no value | unit | R44, A313, A440 |
| T-METER-02 | a sine of 1 V and 1 kHz with uneven steps | measured over time | lowest -1 V, highest 1 V, average 0, effective value 0.7071 V, ripple 2 V, frequency 1 kHz | only a part of the time; a part that ends before the first point; a constant voltage: no frequency | unit | R44, A313, A440 |
| T-METER-03 | the RC circuit over frequency | measured | 3 dB less at 159.15 Hz, with an angle of -45°; highest gain 0 dB | gain at a frequency; never drops by 3 dB: no value | unit | R44, A313, A311 |
| T-METER-04 | curves of voltages and currents | measured | the voltage between two nets, the current into a pin, the power of a component from all its pins | the divider: 0.625 mW in each resistor | unit | R44, A313 |
| T-METER-05 | a measurement with limits | judged | passed when at a limit or between them, otherwise failed; without a value never passed | only a lowest; only a highest; none: neither passed nor failed; incomplete simulation | unit | R44, D76, A314 |
| T-METER-06 | a measurement at a held net, or at one that touches a component left out | judged | the first has no value; the second is judged and names the component | | unit | R43, A306, A307 |
| T-METER-07 | a curve of a million points with one narrow peak | thinned to 200 and to 2,000 points, whole and in part | peak and lowest point are kept with their times, within 0.05 s | fewer points than asked for; a part between two points | unit | R47, Q24, A312 |
| T-METER-08 | the measurements of several runs | put together | lowest and highest value, each with the run it comes from, and how many passed | a run without a value counts as not passed | unit | R45, R46, A314 |
| T-METER-09 | a state at rest found by the simulator, and the end of switching on | compared | up to 1 % apart the first counts, otherwise the second, with a note; still changing by more than 0.1 %: neither, and whether it is on its way or swings | the simulator found none; a net at 0 V; exactly 1 %; a flasher that is slow, or whose halves are equal | unit | R43, A353, A412 |

## SimulatorClient
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SIM-01 | the text of the RC circuit | the real simulator runs it | result and log; nothing remains in the temporary folder | | integration | R40, D71 |
| T-SIM-02 | a simulator that is missing, or a folder it cannot use | run | SIMULATOR_UNAVAILABLE saying what to do | a file missing; a folder with `Ł` | integration | R40, A331 |
| T-SIM-03 | a simulator that ends with an error | run | SIMULATOR_FAILED with the last lines of its log, without folders of the user | exit code 1; crash; ends without a result | integration | Q21 |
| T-SIM-04 | a running simulator | stopped | STOPPED within 1 s, the process is gone | right after the start; while it writes | integration | Q21 |
| T-SIM-05 | a simulator without an end | its time is over; its result grows beyond 1 GB; it needs more than 2 GB of memory | ended, and the caller learns which it was | more steps than the computer has memory for: not begun | integration | Q21, A324 |
| T-SIM-06 | a start-up file of the user and one beside the project | run | neither is read | `.spiceinit` in the home folder; in the working folder | integration | Q22 |

## SimulationJobs
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SIMJOB-01 | a circuit and a test setup that is sent along | started and waited for | done, with measurements, what it rests on, revision and who started it | | unit | R40, R43, D82 |
| T-SIMJOB-02 | a running simulation | the circuit is changed meanwhile | the result belongs to the version it was started with; the project has only the user's change | | unit | R40, Q21 |
| T-SIMJOB-03 | a simulator that fails | started | failed with the typed error; project and undo steps stay as they were | no solution; crash; missing | unit | Q21 |
| T-SIMJOB-04 | a saved test setup | an agent runs it | the user gets the same result, with the agent's name | the other way round | unit | R50, D83 |
| T-SIMJOB-05 | a test setup that was sent along | the result is asked for without the job, or by the job of another agent | it is not listed; only its own job name leads to it | | unit | D82, D83 |
| T-SIMJOB-06 | a result | the circuit is changed, the change undone, a symbol moved | outdated; current; current | other test setup changed; model changed; the setup itself changed; only a limit; only a tolerance; another reference: of a part that the result does not name (current), of one whose current is measured, that is swept, varied, left out or has a model (outdated); a component with a model gets another value (outdated), and its model once more (outdated until the next run) | unit | R43, D75, A302, A368, A456 |
| T-SIMJOB-07 | results up to 1 GB | one more is added | the oldest go first, never the one that is shown last | one that is larger alone | unit | A301 |
| T-SIMJOB-08 | a saved test setup with a result | it runs again; it runs and fails | the earlier one is kept as "the one before"; the failure replaces nothing | a third run | unit | R47, A301 |
| T-SIMJOB-09 | results and a running simulation | the project is closed | the simulator is ended, and the results are gone | another project opened | unit | Q21, A301 |
| T-SIMJOB-10 | a running simulation | more are started | they wait and run in their order; the tenth in all is SIMULATOR_BUSY | one that waits is stopped | unit | A323 |
| T-SIMJOB-11 | a running simulation | stopped | stopped within 1 s; stopping again changes nothing | by the user; by an agent; agents are locked out: only theirs | unit | Q21, A323 |
| T-SIMJOB-12 | a simulation that takes longer than 10 minutes | time passes | stopped, with the reason | with a clock that is played | unit | A323 |
| T-SIMJOB-13 | a sweep of which one run fails | simulated | the failed run is listed with its value, the others count; when all fail, it has failed | the simulator is missing: only one run is tried | unit | R45, Q21, A377 |
| T-SIMJOB-14 | a sweep of which three runs are done | stopped | these three are kept, marked as incomplete, and no limit counts as passed | random; extremes | unit | R45, R46, A323, A314 |
| T-SIMJOB-15 | a circuit that can have several states at rest | simulated at rest, over frequency and over time | both ways are run, for longer and longer until it holds still, and the result says which one counted; over frequency, a simulator that does not stay at the state after switching on gives no result, with the reason | settled after 20 ms; later; never; swinging; a model that cannot follow the push; one that takes too long; stopped in between; steps that get too short until the less exact text: confirmed; with each text: unconfirmed; the less exact one swings: no state at rest, and the error offers to begin from zero; once with the real simulator | unit | R43, Q21, A353, A411, A412, A438 |
| T-SIMJOB-18 | a calculation over time, and the simulator says that its steps get too short | simulated | it is calculated again, up to twice, less exactly each time, and the result counts such runs; of a sweep, each run for itself; what begins at the state at rest still begins there | gives up every time: the error of the last try; a limit, a stop, an unknown error, a damaged result, at rest, over frequency: only one run; all tries share the 10 minutes; the coarser texts with the real simulator, also for a voltage that jumps about 500 times | unit | Q21, Q22, A323, A438 |
| T-SIMJOB-19 | a half bridge that switches 50 A at 28 V | simulated over time with the real simulator | it comes to its end at the first try, in fewer than three times the steps that were asked for, and the voltage across each switch that is on is its resistance times the current, within 1 % | the current flows into the half bridge; out of it | integration | R40, A458, A459 |
| T-SIMJOB-20 | a half bridge on a battery with a large capacitor, and a load of 1 A | simulated over time with the real simulator, with the current into both switches measured | it comes to its end at the first try, and no switch carries more than the load and the drivers let flow, 2 A in all | it begins at rest, with 47 mF; it begins from zero, with 10 mF | integration | R40, R44, A460 |

## RouterClient
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-ROUTER-10 | the router through HelperProcess | routed, stopped, crashed, killed with the app | the same as before; T-ROUTER-01 to T-ROUTER-04 pass unchanged | | integration | Q21 |

## AgentTools
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-TOOLS-20 | a circuit | `simulate_circuit` with a test setup sent along | measurements, what was left out, held nets, and the job; the revision stays the same | | integration | R50, R43, D82 |
| T-TOOLS-21 | a long simulation | an agent starts it, waits, stops it | an answer after at most 40 s with state and job each time | unknown job; job that is over | integration | R50, A325 |
| T-TOOLS-22 | a result with many nets | `get_simulation` | chosen curves with at most 200 points each, below 25,000 tokens; what did not fit is named | a part of the time; unknown net | integration | R50, R47, A325 |
| T-TOOLS-23 | a component without a model | `add_simulation_model` from a file, text and values | the component has it, and `simulate_circuit` says where it comes from; a refusal carries line or pin names, so the agent can correct it | | integration | R50, R42, D74 |
| T-TOOLS-24 | a circuit | `edit_circuit` adds, changes and deletes test setups, then `get_circuit` | they are listed, with models and components without one; a stale revision is refused | | integration | R50, R41, R14 |
| T-TOOLS-25 | a result | an agent exports it as CSV | a new file in the project folder with a column for each curve; texts that a spreadsheet would run are made harmless | outside the folder; file exists; net `=cmd()`; result gone | integration | R47, A326, A157, A13, A19 |
| T-TOOLS-36 | a MOSFET | an agent gives it a model from data sheet values and simulates | both replies say what the model lacks | with all values: nothing | unit | R43, R50, A458 |
| T-TOOLS-37 | a component with a model | an agent changes its value | the reply names the new problem, get_problems lists it, and so does a result, until the component gets its model again | model first and value afterwards; both in one call | unit | R43, R50, A456 |
| T-TOOLS-26 | a script of an agent | it calls `simulate_circuit` | refused, naming the way without a script | `get_simulation`; `route_board` | integration | R50, D15 |

## McpServer
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-MCP-10 | a headless agent with a running simulation | its connection ends | the simulator is ended within 1 s, and the project is as it was saved | pipe closed; process killed | integration | R50, Q21 |

## AppShell
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SHELL-20 | the app without its window | a simulation is started, stopped and read | commands answer at once; progress and end arrive as events | errors arrive typed | integration | R40, R47 |
| T-SHELL-21 | a running simulation | the window is closed; agents are locked out | it ends without a question; only the agents' simulations end | with unsaved work: the usual question about that | integration | Q21 |
| T-SHELL-22 | a result | the user exports it as CSV | the file is where the user chose; an error of the disk is shown | | integration | R47, A326 |

## SimulationUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SIMUI-01 | a circuit with a saved test setup | run and stop are pressed | matching calls; progress is shown; nothing appears before the jobs report it | an agent runs it: the same picture, with its name; an entry that still waits comes first | unit | R40, D83, A429 |
| T-SIMUI-02 | a result with parts left out, generic models and held nets | shown | all three stand above the curves with their number; a click leads to the component | none of them; calculated less exactly, in one run and in some of several | unit | R43, D73, D74, A438 |
| T-SIMUI-03 | curves | the pointer moves over them | time and values of all curves are shown; voltages and currents have an axis each | at rest: a table; over frequency: dB and angle, also when they are 0 but for noise; a run whose first point is not at 0 | unit | R47, A332, A431, A433 |
| T-SIMUI-04 | a curve of a million points | zoomed and moved | finer points are asked for, and the new picture is there within 0.1 s | wheel; dragged part; dragged only up or down; back to the whole | unit | R47, Q24, A431 |
| T-SIMUI-05 | a second run of the same test setup | shown | the one before is grey behind it and can be hidden | the one before lacks a curve | unit | R47, A332 |
| T-SIMUI-06 | a circuit without a test setup | one is made by mouse: 0 V, a source, a calculation, a measurement | matching calls, one for each finished entry | a net picked in the schematic, also while a value is typed; copied from another setup; an item deleted by a double click; an entry that waits for an agent's script | unit | R41, R44, A303, A428, A429, A430 |
| T-SIMUI-07 | measurements | shown | value, limits, passed or failed; "no value" with the reason; the missing component beside it | none has limits | unit | R44, D76, A307 |
| T-SIMUI-08 | a refused entry or a failed simulation | shown | the message stands beside its field or setup, and the last result stays | SETUP_INVALID; a field that is gone; NO_SOLUTION with the advice to begin switched on, and with that of 10 pF | unit | R41, Q21, A432, A433 |
| T-SIMUI-09 | a result | the circuit is changed | the curves stay and are marked as outdated; nothing runs by itself | change undone; a net gets another name | unit | R43, D75, A431 |
| T-SIMUI-10 | a sweep | shown | one curve for each value with its value, and a curve of each measurement over the values | temperatures; a failed run; a second sweep of something else | unit | R45, A431 |
| T-SIMUI-11 | tolerances | shown | lowest, highest and as drawn, which parts do most, how many parts have no tolerance, and that this is no proof | random: how many passed | unit | R46, D81, A316 |
| T-SIMUI-12 | a result | "export as CSV" is chosen | the matching call; without a result it cannot be chosen | | unit | R47, A326 |
| T-SIMUI-13 | a result that rests on a model that lacks something | shown | the component stands among the doubts with what its model lacks, and a click leads to it | | unit | R43, A458 |
| T-SIMUI-14 | a result that rests on a model of an older value | shown | the component stands among the doubts with its model and both values, and a click leads to it | | unit | R43, A456 |
| T-SIMUI-15 | a circuit with two test setups | the trash of the chosen one is clicked | it is gone without a question, and the other one is shown; its simulation is stopped; undo brings it back | a double click: only one; the last one: a new one is offered; an agent has started the simulation; the other one is simulated: that goes on; refused: the reason is shown, and test setup and simulation stay | unit | R41, A390, A550, A551, A552 |

## CircuitUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-CIRCUITUI-10 | a component | its details are opened; a model is chosen from a file, from values, from the project; it is left out on purpose | matching calls; origin and, for a generic one, that word are shown | R, C, L: "from its value"; a MOSFET, whose form says what the model always leaves out | unit | R42, R43, A458 |
| T-CIRCUITUI-11 | simulation is open | a net or a pin is clicked | its voltage or current is added to the curves; clicked again it is taken away | simulation closed: selected as usual | unit | R47, A332 |
| T-CIRCUITUI-12 | a model whose pins do not match | the table of pins is filled in | it can be confirmed only when complete; clear pairs are filled in already | | unit | R42, A320 |
| T-CIRCUITUI-13 | a part of the library whose model cannot be used | placed in the schematic | it is there without the model; the message bar says so, and "Show why" lists the reason, the file and the line | placed twice: said twice | unit | R42, R43, A415 |
| T-CIRCUITUI-14 | a component whose model belongs to an older value | its details are opened | they say for which value the model was chosen, and a click keeps it for the new one | as long as that is open, the model is not offered to others of the same value | unit | R42, R43, A456 |
| T-CIRCUITUI-15 | a circuit with several pages | the trash beside the size of the page is clicked | the open page is gone, after a question when components stand on it | a double click: only one; the only page: locked, with the reason | unit | R15, A203, A235, A550, A551 |

## PanelsUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-PANEL-20 | a project with simulation models | the tab Circuits is open | they stand under the circuits and can be renamed; one in use cannot be deleted, naming its components | no models: no empty group | unit | R42, A321 |
| T-PANEL-23 | a list whose rows can be deleted | one is deleted by a double click | the next one stays, although it has taken the place of the first by the second click | steps of a part; parts, symbols, footprints; parts and joints of an assembly; fields of a component; constraints; net classes and their nets; recent projects; the choice of nets to route: both go | unit | A430, A551, A553 |

## Structure
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-ARCH-10 | the code map of this design | its paths are looked up | each of them exists, no crate is missing, and `simulation` and `routing` do not use each other | | unit | D56 |

## Cross-component
| ID | Seam / flow | Given | When | Then | Level | Covers |
|---|---|---|---|---|---|---|
| T-SEAM-60 | S100, S111 | a real session | a circuit is simulated while it is being changed | the text is that of one version; an unknown circuit is NOT_FOUND | integration | R40 |
| T-SEAM-61 | S102 | a component with data sheet values | its circuit is written and simulated | the voltage that the data sheet names | integration | R42 |
| T-SEAM-62 | S103, S104, S113, S114 | the real simulator | the RC circuit is simulated; then a circuit without a solution | 3.1606 V at 1 ms within 0.1 %; NO_SOLUTION naming the place; with a value that makes the points of a table fall, MODEL_REFUSED with the name of the model | contract | R40, Q21, A436 |
| T-SEAM-63 | S106 | a real session | a file with a good and a bad model is added | the good one is in the project, the bad one is refused with its line | integration | R42, D74 |
| T-SEAM-64 | S107 | agent and simulator | started, waited for, read | the same numbers as in the job | integration | R50 |
| T-SEAM-65 | S109 | the app without its window | started and stopped; the simulator is missing | events in their order; the error arrives | integration | R40 |
| T-SEAM-66 | S116 | the running app | a saved test setup is run in the window | curves and measurements appear | integration | R40, R47 |
| T-SEAM-67 | S117 | the running app | a net is clicked in the schematic | its curve appears below | integration | R47 |
| T-SEAM-68 | S110 | a component of each kind with data sheet values, at pulses with edges of 50 µs (F69) | saved for KiCad, then simulated by KiCad's own simulator | the same voltages within 1 % | contract | R48, D77 |
| T-SEAM-69 | S113, S115 | circuits that could rest in several states, a slow one, and one that swings | simulated at rest with the real simulator | two equal halves are never in the balance, also in a slow circuit; a threshold has the state after switching on; the slow one is followed to its end; the last one has no state at rest, and the error says so | integration | R43, A411, A412 |
| T-E2E-20 | headless agent | an empty folder | it draws the RC circuit and simulates it | 3.16 V at 1 ms; nothing but the circuit is saved | e2e | R40, R50, D82 |
| T-E2E-21 | user alone | a small circuit with a transistor | gives it a model by its values, makes a test setup, runs it, changes a resistor, runs again | two results, one of them grey; after saving and opening, model and setup are there and results are not. The generic model that the transistor brought along is still there, unused | e2e | R40, R41, R42, R47, A301, A362 |
| T-E2E-22 | user and agent | a divider in the app | the agent simulates the saved setup with "extremes" and 1 % | both see 2.475 V and 2.525 V | e2e | R46, D83 |
| T-E2E-23 | KiCad project | a demo with a model file | opened, simulated, saved for KiCad, opened there | KiCad simulates it with the same voltages | e2e | R48, Q23 |
| T-E2E-24 | installed and portable version | a computer folder without the sources | T-E2E-20 is run from there | simulator, its licences and its source are there and it works; packing without one of them stops | e2e | R40, A97, A333 |
| T-E2E-25 | crash while simulating | unsaved work and a running simulation | the app is killed and opened again | the work is offered again, and no simulator is left running | e2e | Q1, Q21 |
| T-E2E-26 | a large circuit | 300 resistors and capacitors | simulated over 20,000 steps | the result is there within 5 s | e2e | Q20 |
| T-E2E-27 | ten of the 11 demos of F52, without the one whose coils a text couples (A413) | opened from KiCad's folder | simulated by us and by KiCad's own simulator, with the same method and steps (F66), and in the converter with an exact `exp` for KiCad (F54) | the same net voltages within 1 %, at rest, over time and over frequency; those at sources that are only listed (A410) are not compared | contract | Q23, R48 |
| T-E2E-28 | models of our own that behave like those of F54 and F55 | a diode written as a formula at 6 A; a regulator that can also stay off; an op-amp with a gain of 10 | simulated by an agent | the diode has the calculated voltage, the regulator is on, the op-amp gives 10 times its input, each within 1 %, and the reply says how each state was found | e2e | R42, R43, A351, A353 |

## Coverage

Which tests cover which requirement, without the `T-` in front.

| | Processes | Documents | Library | Storage | Session | Simulation | Routing | Agent | Desktop | Cross-component |
|---|---|---|---|---|---|---|---|---|---|---|
| R40 | HELPER-01 | ELEC-26 |  |  |  | DECK-01, 03, 15, PLAN-01, RAW-01, 03, SIM-01, 02, SIMJOB-01, 02 |  |  | SHELL-20, SIMUI-01 | SEAM-60, 62, 65, 66, E2E-20, 21, 24 |
| R41 |  | ELEC-20, 21, 22, 23, DOC-23 |  |  |  | DECK-01, 02, 10, 11, 17, 20 |  | TOOLS-24 | SIMUI-06, 08, 15 | E2E-21 |
| R42 |  | ELEC-24, 25, DOC-21, 22 | READER-01, 02, 03, 05, 06, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, MAKEMODEL-01, 02, 03, 04, 05, KICAD-20, LIB-20 | STORE-20 | SESSION-40, 41, 42, 45 | DECK-07, 08, 09, 18 |  | TOOLS-23 | CIRCUITUI-10, 12, 13, PANEL-20 | SEAM-61, 63, E2E-21, 28 |
| R43 |  |  | LIB-20 |  |  | DECK-04, 05, 06, 14, RAW-04, METER-06, 09, SIMJOB-01, 06, 15 |  | TOOLS-20 | SIMUI-02, 09, CIRCUITUI-10, 13 | SEAM-69, E2E-28 |
| R44 |  | ELEC-23 |  |  |  | METER-01, 02, 03, 04, 05 |  |  | SIMUI-06, 07 |  |
| R45 |  |  |  |  |  | DECK-13, PLAN-02, 03, 07, METER-08, SIMJOB-13, 14 |  |  | SIMUI-10 |  |
| R46 |  |  |  |  |  | PLAN-04, 05, 06, 07, 08, METER-08, SIMJOB-14 |  |  | SIMUI-11 | E2E-22 |
| R47 |  |  |  |  |  | METER-07, SIMJOB-08 |  | TOOLS-22, 25 | SHELL-20, 22, SIMUI-03, 04, 05, 12, CIRCUITUI-11 | SEAM-66, 67, E2E-21 |
| R48 |  |  | KICAD-20, 21, 22, 23, 24 | STORE-21 | SESSION-44 |  |  |  |  | SEAM-68, E2E-23, 27 |
| R49 |  |  | LIB-21 |  | SESSION-43 |  |  |  |  |  |
| R50 |  |  |  |  |  | SIMJOB-04 |  | TOOLS-20, 21, 22, 23, 24, 26, MCP-10 |  | SEAM-64, E2E-20 |
| Q20 |  |  |  |  |  |  |  |  |  | E2E-26 |
| Q21 | HELPER-02, 04, 05 |  |  |  |  | DECK-21, RAW-02, 03, SIM-03, 04, 05, SIMJOB-02, 03, 09, 11, 13, 15, 18 | ROUTER-10 | MCP-10 | SHELL-21, SIMUI-08 | SEAM-62, E2E-25 |
| Q22 | HELPER-03, 05 |  | READER-04, 07 | STORE-21 |  | DECK-12, 16, RAW-02, SIM-06, SIMJOB-18 |  |  |  |  |
| Q23 |  |  |  |  |  | DECK-19 |  |  |  | E2E-23, 27 |
| Q24 |  |  |  |  |  | METER-07 |  |  | SIMUI-04 |  |
