# allsmith: more tools for parts, drawings and boards (design)

**Status:** Agreed on 2026-12-31 and built, B101 to B123 · **Last updated:** 2026-12-31 · **Builds on:** [release 1](cad-foundation.md), [release 2](pcb-foundation.md), [release 3](circuit-simulation.md) · **Details of each component:** [more-tools.components.md](more-tools.components.md) · **Test spec:** [more-tools.tests.md](more-tools.tests.md) · **Evidence:** [more-tools.sources.md](more-tools.sources.md)

Numbers begin where the work of other sessions leaves room (R91, Q45, F137, D139, A701, S155, P21, B101), so every ID means one thing in all documents. What the earlier designs say still holds unless this document changes it.

## Decision brief

**What it is:** the everyday tools that a user of another CAD or board program looks for first and does not find in allsmith yet, for the window and for agents alike. They come in three groups that can be built side by side:

| Group | What becomes possible | Slices |
|---|---|---|
| Parts and sketches | Numbers with names and formulas. Planes and ends that follow the body. Moving, copying and splitting bodies. Switching steps off. Slots, rounded corners, offset and trimmed lines. Edges of the body as sketch lines. Text, real threads, holes by screw size, standard parts, a case around a board | B101 to B109, B117 |
| View, assemblies, drawings, files | Colour, material and weight. Measuring between two things. Hiding parts and looking inside. Exchanging and repeating parts. Hole callouts, tolerances, notes, surface marks and a parts list on drawings. Files for laser cutting and 3D printing, drawings from DXF | B110 to B116 |
| Boards and circuits | Aligning and spreading, measuring, a whole net lit up. Stitching vias, cleaning up and widening tracks. A check of currents and of cuts in the ground. Places for names on the print. Repeating a finished channel. Renumbering, jumping between circuit and board, comparing two plugs | B118 to B123 |

**Why these:** eight searches looked at what users of 14 programs ask for, what 8,625 designs and 15 million sketches use, where AI agents fail, and what the two sample projects of the owner were missing ([evidence](more-tools.sources.md)). What nearly everybody uses and allsmith lacks comes first.

**Open now:** nothing. On 2026-12-30 the owner asked for this plan "with all defaults" and for building it while away from the keyboard. So every question below was answered with the recommended default. On 2026-12-31 the owner accepted all of them: D139 to D160, A701 to A803, and A821 to A936 from [the time of building](#what-was-built).

**Decisions that shaped the design most:**
- D140: a formula stands beside the number that it gives. Everything that reads a part today goes on reading plain numbers.
- D146: a tool that changes many things at once is one request, one undo step and the same for the window and for agents.
- D149, D156: standard parts and cases are ordinary parts made of ordinary steps, so that a user can change them.
- D157: the check of currents warns where a table says that copper is too narrow. It never says that a board is safe.

**Build or buy:** build. The geometry comes from OCCT, which is there already. Tables of screws and of currents are typed in from public sources and checked against a second one. DXF files are read and written by our own code. In the end no new dependency was needed.

**Top risks:**
- A named number changes something that nobody was looking at. The answer names every part that has changed, and one undo takes all of it back.
- The check of currents is taken for a proof. Each finding says what it was compared with, and the answer says what was not judged.
- Several sessions work in the same files. Work is divided by area, and shared lists are changed in one short go.

## 1. Requirements

allsmith can make parts, assemblies, drawings, circuits and boards. The racing drone and the keyboard showed that it takes long: a wall that gets thicker has to be changed in every step by hand, a hole for an M3 screw needs a table beside the screen, a part exchanged in an assembly loses its joints, and nothing tells whether a track can carry 20 A.

| ID | Requirement | Source |
|---|---|---|
| R91 | A number can have a name. Steps and sketches of all parts can follow it by formulas, and a change of it changes them all | F138, F139 |
| R92 | A sketch, a mirror or a cut can lie at a distance from a face, midway between two faces, or turned around an edge | F139, F141 |
| R93 | An extrusion can go through everything or up to a face. A chamfer can have two sizes, walls can grow outward, and a circle can have a diameter | F141 |
| R94 | Several steps can be repeated together, also in two directions. Bodies can be moved, turned, mirrored, scaled, copied and split | F141 |
| R95 | A step can be switched off or moved, and a part can be duplicated | F137 |
| R96 | Sketches have the usual tools: slot, polygon, rounded and bevelled corner, trim, offset, mirror | F137, F141 |
| R97 | A sketch can take over edges of the body, and follows them | F141 |
| R98 | Text can be raised or engraved, and threads can be real | F138, F143 |
| R99 | Holes are chosen by screw size, and screws, nuts, washers, inserts and standoffs are there to be used | F141, F149 |
| R100 | A part has a colour and a material. allsmith tells its weight and centre of gravity, also for an assembly | F159 |
| R101 | The distance between any two things can be measured, and parts of an assembly that are too close are found | F140, F159 |
| R102 | Parts can be hidden, and the 3D view can be cut open | F137, F159 |
| R103 | A part in an assembly can be exchanged without losing its joints, and be repeated at equal places | F159 |
| R104 | Drawings can say what a workshop needs: which lines are shown, holes in one line, tolerances and fits, notes, surface marks, numbers in circles and a parts list. Large assemblies are drawn in seconds | F145, F147, F159 |
| R105 | A flat part can go to a laser cutter, a sketch can come from a DXF file, and parts can go to a 3D printer in one file | F146, F150 |
| R106 | A board gets a case that fits it | F151 |
| R107 | On a board, components can be aligned, spread and set in rows, grids and circles. Distances can be measured, a whole net lights up, and the board's figures are told | F137, F154 |
| R108 | Vias can fill an area or line a track, a routed board can be cleaned up, and tracks can be widened | F154 |
| R109 | A board is checked for tracks and vias that are too narrow for their current, and for tracks that cross a cut in the ground | F155, F156 |
| R110 | The names on a board get places where they can be read | F158 |
| R111 | The layout of one channel can be repeated for the others | F154 |
| R112 | Components can be renumbered and blocks of a circuit duplicated. Circuit and board lead to each other, and two plugs can be compared pin by pin | F137, F159 |
| R113 | An agent can do all of this as well. It is told what was done, what was left out and what was not judged | F155, D61 |

| ID | Quality attribute | Source |
|---|---|---|
| Q45 | Projects from before open unchanged, and stay the same byte for byte until something new is used | D9 |
| Q46 | A change of a named number builds each part that uses it once, from the first step that changes | follows from Q3 |
| Q47 | Two shapes are measured within 1 s. The search for parts that are too close keeps to the limits of the interference check | A180 |
| Q48 | A drawing view of 250 bodies is there within 5 s | F145 |
| Q49 | Every tool for boards answers within 10 s on a board with 4 layers and 150 components | A136 |
| Q50 | No formula, file or number that is typed in or read makes the program crash or hang | Q1 |

**Non-goals**
- Still not planned: sheet metal, surfacing, FEA, CAM, motion simulation, panels of boards, differential pairs, impedance, macOS and Linux (A2, A163, non-goals of release 1).
- Later, because they are asked for less or cost much: splines and ellipses in sketches, SVG files, draft of single faces, moving single faces, walls of different thickness, constraints that keep an offset outline together with one number, detail and broken views, geometric tolerances, other fonts, snaps, variants of a circuit, swapping pins, rounded and pushed tracks, teardrops, comparing two states of a board, a parts list as a web page.
- A simulation of current, voltage drop or heat in copper. The check of B120 is a comparison with tables.
- Spacing by voltage. The tables disagree, and a wrong answer is dangerous.
- Help with slicing. A 3D printing program shows overhangs and thin walls better.

**Constraints**
- No new version of the project's files. What is new is left out of a file as long as it is not used (as with A555 and copper thickness).
- One new dependency: `dxf` 0.6 (MIT). A slice that finds a better way without it does not add it.
- Earlier rules that matter most here: one undo step for each change (D7); a new or edited step that cannot be built is refused, a later one is flagged (D14, D23); a lost face or edge is never replaced by guess; everything can be clicked and everything can be done by agents (D12); boards are kept in whole nanometres.
- **Changes to what holds today:** D91 left numbers in circles and parts lists to a later plan, which is this one. A12 knows threads as a note only, and D148 adds real ones. A300 leaves out currents in copper, and D157 adds a comparison with tables. A62 lists the endings an agent may export, and `.3mf` joins them. A58 stays: slanted section views in drawings are made by agents.

## 2. Verified facts and findings

The searches and trials are of 2026-12-30. Sources and numbers are in [more-tools.sources.md](more-tools.sources.md).

| ID | Fact | Consequence |
|---|---|---|
| F137 | Looked for in the code and not found: hiding, a section in 3D, measuring between two things, colours, duplicating anything, switching a step off, moving a step, dragging or widening laid tracks, a lit net, figures of a board, renumbering, a way from a component in the circuit to the board | The list of this plan starts here |
| F138 | Named numbers are the most wished feature of SolveSpace. Of 100 tasks in which an agent had to make a part and then change it, 42 scored nothing, against 23 where it only had to make it | R91 comes first |
| F139 | Among kinds of parts that agents got wholly wrong, 83 to 96 % had the right shape in the wrong place | Planes that can be said in words (R92) |
| F140 | Agents that had to measure before they reported success were wrong without noticing in 3.2 % of cases instead of 14.1 % | Measuring is a tool of its own (R101) |
| F141 | In real designs: the rule for taken-over edges is the second most used of all (9.7 % of 15 million sketches). A third of all dimensions are diameters, 8 % are radii. Of 242,606 parts, planes are the fourth most used kind of step and holes by table the fifth | R92, R93, R97, R99 |
| F142 | What each tool needs is in the OCCT that allsmith ships. That is also true for spirals, which are straight lines on a cylinder (B108) | No new kernel, no larger download |
| F143 | Trial with the installed OCCT: cutting a real thread took 0.8 s for M6 × 20, 1.9 s for M30 × 100 and 7.4 s for 125 turns, about 60 ms for each turn, and every body was valid | Real threads work, with a limit of turns (D148) |
| F144 | Trials with bodies of the usual kind: text of 14 letters 0.8 s, splitting 4 ms, uneven chamfers 3 to 5 ms, walls outward 11 to 18 ms, all valid | R93, R94 and R98 need no way around |
| F145 | A view of the whole racing drone (252 bodies) took 19.9 s with exact lines and 0.8 s with lines from triangles. A bolt with 20 real turns seen along its axis took 12.1 s | Large assemblies and threads are drawn from triangles (D154) |
| F146 | Laser cutting services want one part per file at 1:1 with true lines and arcs, closed outlines and nothing else. allsmith's DXF is a sheet with a border at the scale of the paper, and its circles are made of short lines | A file of its own (D155) |
| F147 | What drawings for workshops say is fixed by ISO 129, 286, 1302, 2768, 6410 and 6433. Threads, tolerances and finishes are the reasons why a workshop asks for a drawing at all | R104 |
| F148 | The font that allsmith carries has the signs for diameter and depth. It lacks those for counterbore and countersink, ⌴ and ⌵, but has two others that look the same, ⊔ and ∨ | No drawn symbols needed. The exports show the twins, and the text keeps the right signs |
| F149 | Free tables of standard parts disagree. The largest one had wrong heads for countersunk screws until 2026-12-01 | Each number is checked against a second source |
| F150 | Every 3D printing program reads 3MF. The smallest valid file is three short texts in a ZIP file. DXF files come in many units and with gaps, and some hold more than 18,000 curves | Own writer for 3MF, a reader with limits for DXF |
| F151 | Six programs make cases for boards. All want the heights and openings typed in, because they do not know the parts. Users complain about lids that are too tight and screws that can only be reached from below | allsmith knows the bodies, and asks only for what it cannot know (R106) |
| F152 | A case of the owner's own: on the drone two parts were 0.44 mm apart, and nothing reported it | R101 |
| F153 | A tool of allsmith for agents may have 2,000 characters of text. `edit_drawing`, `edit_board` and `edit_circuit` have fewer than 100 left | New things are described at their fields, and few new tools are added (D147) |
| F154 | Most used among KiCad's add-ons: placing in patterns 124,000 downloads, repeating a layout 109,000, stitching vias 63,000 and 54,000. Stitching has 106 votes in KiCad's tracker, current and voltage drop 96, wide tracks 62, repeating 55 | R107, R108, R111 |
| F155 | Of 127 boards made by agents that had passed the rule check, 44 % failed physically, most often because a track cuts the ground. In three of four such cases the agent reported success | A check for it (R109) |
| F156 | The usual formula for currents (IPC-2221) makes outer tracks too narrow above about 1.2 A, compared with the newer charts (IPC-2152) and with a measurement | Both are asked, and the wider track counts (D157) |
| F157 | JLCPCB plates vias with 18 µm on average. Print below 1.0 mm high or with lines below 0.15 mm may be lost, and KiCad's usual line is 0.1 mm. Print has to be 0.15 mm away from pads. The edge of a board may lie 0.2 mm beside where it was drawn | Values of B120 and B121 |
| F158 | On a board made by an agent, a script that placed the names brought the warnings from 47 to 2 | R110 |
| F159 | Still open from the owner's drone and keyboard: hidden lines, true circles in DXF, notes and tolerances, weight, exchanging a part, copper too narrow for its current, plugs of two boards that were never compared, parts too close, drawings of the whole drone that took over 30 s | They are covered by R100 to R105, R109 and R112 |

**Other findings**
- A new field in a part's step touches 10 to 40 places in the code, most of them in tests. The compiler names them all.
- Nothing notices a new edit that is missing in the window's played backend. Each slice adds it by hand.
- The keyboard's shell failed on a loft whose corners widen. That needs a second loft inside the first, and is not part of this plan.

## 3. Architecture

Nothing new stands between the parts of allsmith. Seven small crates without files or windows are added, and the components that exist learn more. Three of the new crates hold plain facts (formulas, letters, screws). Three turn a wish into edits (sketch tools, part templates, board tools). One reads and writes flat files.

| Subsystem | Component | Status | Tier | Responsibility | Serves | File | Tested alone with |
|---|---|---|---|---|---|---|---|
| Shared | Formula | new | Pure | Works out what a formula gives | R91, Q50 | `crates/shared/formula` | nothing, plain text |
| Shared | Lettering | new | Pure | Gives the outlines of letters | R98 | `crates/shared/lettering` | nothing, plain text |
| Shared | Fasteners | new | Pure | Knows the sizes of screws and what belongs to them | R99 | `crates/shared/fasteners` | nothing, plain values |
| Documents | DocModel | modified | Pure | Keeps named numbers, new steps, looks, notes and tolerances | R91 to R100, R103, R104 | `crates/documents/doc-model` | nothing, plain values |
| Documents | ElectronicsModel | modified | Pure | Keeps the current of a net class | R109 | `crates/documents/electronics-model` | nothing, plain values |
| Geometry | OcctBridge | modified | Compact | Exposes the OCCT calls for the new steps | R93, R98, R100, R101, R104 | `crates/geometry/occt-bridge` | the real OCCT |
| Geometry | KernelWorker | modified | Full | Builds the new steps, measures, and gives outlines | R92 to R94, R97, R98, R100, R101, R104 | `crates/geometry/kernel-worker` | the real OCCT |
| Modeling | SketchSolver | modified | Pure | Knows diameters and points that are given | R93, R97 | `crates/modeling/sketch-solver` | nothing, plain values |
| Modeling | AssemblySolver | modified | Pure | Finds the shapes that take joints over, and places like a given one | R103 | `crates/modeling/assembly-solver` | nothing, plain values |
| Modeling | Rebuilder | modified | Full | Builds from several changed steps, leaves steps out, and feeds edges into sketches | R91, R95, R97, Q46 | `crates/modeling/rebuilder` | a kernel that is played |
| Modeling | SketchTools | new | Pure | Turns a wish for a sketch into edits | R96 | `crates/modeling/sketch-tools` | sketches built in memory |
| Modeling | PartTemplates | new | Pure | Makes the steps of standard parts and cases | R99, R106 | `crates/modeling/part-templates` | nothing, plain values |
| Drawings | FlatFiles | new | Pure | Writes files for laser cutters and 3D printers, and reads DXF files | R105, Q50 | `crates/drawings/flat-files` | bytes built in memory |
| Drawings | DrawingEngine | modified | Full | Works out callouts, tolerances, notes and part numbers | R104, Q48 | `crates/drawings/drawing-engine` | a kernel that is played |
| Drawings | DrawingExporter | modified | Pure | Draws them | R98, R104 | `crates/drawings/drawing-exporter` | a sheet built in memory |
| Boards | BoardTools | new | Pure | Turns a wish for a board into edits | R107, R108, R110, R111, Q49 | `crates/boards/board-tools` | a small board built in memory |
| Boards | BoardChecker | modified | Pure | Checks currents and cuts in the ground | R109 | `crates/boards/board-checker` | a small board built in memory |
| Circuits | CircuitDrafter | modified | Pure | Renumbers and duplicates | R112 | `crates/circuits/circuit-drafter` | circuits built in memory |
| Circuits | CircuitChecker | modified | Pure | Compares two plugs | R112 | `crates/circuits/circuit-checker` | circuits built in memory |
| Rendering | FlatView | modified | Pure | Names what belongs to a net in the picture of a board | R107 | `crates/rendering/flat-view` | a small board built in memory |
| Rendering | Renderer | modified | Full | Hides bodies, cuts the picture open, and dims everything but some items | R102, R107 | `crates/rendering/renderer`, `crates/rendering/renderer-web` | scenes built in memory, drawn without a window |
| Session | Session | modified | Full | Carries each tool out as one change, and answers questions about sizes | R91, R95 to R97, R99 to R101, R103, R105 to R108, R110, R111 | `crates/session/session` | a kernel, a project folder and a library that live in memory |
| Agent | AgentTools | modified | Full | Offers all of it to agents | R113 | `crates/agent/agent-tools` | a session in memory |
| Desktop | AppShell | modified | Compact | Passes the new requests on, and asks for files | R96, R97, R99, R101, R103, R105, R106, R107 | `apps/desktop/src-tauri` | the app without its window |
| Desktop | PanelsUI | modified | Compact | Shows numbers, forms, looks, weights and checks | R91 to R95, R98 to R101, R103, R105, R106 | `apps/desktop/src/features/panels` | a backend that is played (`src/dev`) |
| Desktop | SketchUI | modified | Compact | Offers the sketch tools by mouse | R91, R93, R96, R97, R105 | `apps/desktop/src/features/sketch` | a backend (`src/dev`) and a renderer that are played |
| Desktop | ViewportUI | modified | Compact | Hides parts and moves the cut | R102 | `apps/desktop/src/features/viewport` | a backend (`src/dev`) and a renderer that are played |
| Desktop | DrawingUI | modified | Compact | Sets lines, tolerances, notes and lists | R104 | `apps/desktop/src/features/drawing` | a backend that is played (`src/dev`) |
| Desktop | BoardUI | modified | Compact | Offers the board tools by mouse | R107 to R112 | `apps/desktop/src/features/board` | a backend that is played (`src/dev`) |
| Desktop | CircuitUI | modified | Compact | Renumbers, duplicates, and leads to the board | R112 | `apps/desktop/src/features/circuit` | a backend that is played (`src/dev`) |

```mermaid
flowchart LR
  subgraph Window
    UI[PanelsUI, SketchUI, ViewportUI, DrawingUI, BoardUI, CircuitUI] --> SH[AppShell]
  end
  AT[AgentTools] --> S[Session]
  SH --> S
  S --> D[DocModel]
  D --> FO[Formula]
  S --> ST[SketchTools]
  S --> PT[PartTemplates]
  PT --> FA[Fasteners]
  S --> BT[BoardTools]
  BT --> BC[BoardChecker]
  S --> FF[FlatFiles]
  S --> AS[AssemblySolver]
  S --> RB[Rebuilder]
  RB --> KW[KernelWorker]
  KW --> LE[Lettering]
  S --> DE[DrawingEngine]
  DE --> KW
```

**Flows**
- R91: user → PanelsUI (Numbers) → AppShell → Session (set_number) → DocModel (works out all formulas) → Rebuilder (each part that has changed, from its first changed step) → boards that follow a sketch → one undo step
- R92, R93, R94, R98: user → PanelsUI (form of the step) → AppShell → Session → DocModel → Rebuilder → KernelWorker → OcctBridge
- R95: user → PanelsUI (menu of a step or part) → AppShell → Session → DocModel → Rebuilder
- R96: user → SketchUI (tool, clicks, number) → AppShell → Session (use_sketch_tool) → SketchTools → edits of the sketch → Rebuilder
- R97: user → SketchUI (Take edges) → AppShell → Session (take_edges) → KernelWorker (outline of the edges) → entities that follow. Later: any change of the body → Rebuilder asks for the outline again, then solves
- R99: user → PanelsUI (hole form) → the table that Fasteners writes for the window. Or user → PanelsUI (Standard part) → AppShell → Session (add_standard_part) → PartTemplates → Fasteners
- R100: user → PanelsUI (Look and material) → Session; weight: PanelsUI → AppShell → Session → KernelWorker (volume, centre)
- R101: user → two shapes in ViewportUI → PanelsUI (Selection) → AppShell → Session (measure) → KernelWorker
- R102: user → ViewportUI (Hide, Section) → Renderer. Agents: AgentTools (render_view) → Renderer
- R103: user → PanelsUI (Exchange, Repeat) → AppShell → Session → AssemblySolver (shapes at the same place, equal places) → DocModel → one undo step
- R104: user → DrawingUI → AppShell → Session → DrawingEngine → KernelWorker; export: Session → DrawingExporter
- R105: user → PanelsUI (Export) → AppShell → Session → KernelWorker (outline or mesh) → FlatFiles; import: SketchUI → AppShell (file dialog) → Session → FlatFiles → sketch
- R106: user → PanelsUI (Case for a board) → AppShell → Session (make_case) → PartTemplates → two parts and an assembly
- R107, R108, R110, R111: user → BoardUI → AppShell → Session (use_board_tool) → BoardTools → BoardChecker (nothing new may break a rule) → edits of the board
- R109: any change → ElectronicsBuilder → BoardChecker → list of problems
- R112: user → CircuitUI → AppShell → Session → CircuitDrafter, for plugs CircuitChecker; the way to the board and back: CircuitUI or BoardUI → the window's workspaces → the other one
- R113: agent → AgentTools → Session, for each of them

**Seams** (IDs from S155; earlier ones that change keep their ID)

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S155 | DocModel → Formula | call | value(text, numbers), names(text), renamed(text, from, to) | typed error with the place in the text, no change | T-DOC-41 |
| S156 | Session → SketchTools | call | draw(sketch, tool) | INVALID_ARGS with the reason, no change | T-SESSION-113 |
| S157 | Session → PartTemplates | call | standard(kind, size, length), plan_case and case(board as plain values, choices) | INVALID_ARGS with the reason, no change | T-SEAM-116 |
| S158 | PartTemplates → Fasteners | call | sizes of a screw and what belongs to it | none, a size that is not in the table cannot be asked for | T-TEMPLATE-01 |
| S159 | KernelWorker → Lettering | call | outlines(text, height) | step refused, naming the letters | T-WORKER-28 |
| S160 | DrawingExporter → Lettering | call | the font and its widths | none | T-DRAWEXP-11 |
| S161 | Session → FlatFiles | call | cutting(outlines) and printing(parts) to bytes, read(bytes, unit) to curves | INVALID_ARGS with the place, BUILD_FAILED with the part that is not closed, or IMPORT_FAILED with the reason, no change | T-SESSION-120, T-SESSION-121 |
| S162 | Session → BoardTools | call | work_out(board, copper, tool), figures(board, copper) | NOT_FOUND or INVALID_ARGS with the reason, no change | T-SESSION-124 |
| S163 | BoardTools → BoardChecker | call | which of the new pieces break a rule, width for a current | those are left out and named | T-BTOOL-05 |
| S164 | BoardTools → CopperGeometry | call | copper near a place, groups of a net | none | T-BTOOL-07 |
| S165 | PartTemplates → SketchTools | call | offset of an outline | the case is refused with the reason | T-TEMPLATE-04 |
| S166 | BoardTools → CopperFiller | call | the copper areas as they will be beside new vias and wider tracks | what would cut something off from an area is left out and named | T-BTOOL-08 |
| S167 | AgentTools → Fasteners | call | hole(size, fit, head) for a hole step | INVALID_ARGS with the sizes there are, no change | T-TOOLS-108 |
| S168 | PartTemplates → Formula | call | value(text, numbers), names(text) | none, its own formulas are sound | T-TEMPLATE-03 |
| S169 | PartTemplates → SketchOutline | call | an outline with its curves, area and extent | none | T-TEMPLATE-04 |
| S170 | DrawingEngine → Lettering | call | width(text, height), so that nothing runs through a note or a name | none | T-DRAW-24 |
| S171 | Session → CircuitChecker | call | compare_plugs(one, other, reversed), is_plug(component, symbol) | none, any two components can be compared | T-ERC-11 |
| S172 | Session → SketchOutline | call | cut_lines(sketch) to closed lines | INVALID_ARGS with the place, no file | T-SESSION-120 |
| S173 | DrawingExporter → FlatFiles | call | the frame of a DXF file: its tables, numbers of its objects and texts | none | T-DRAWEXP-11 |
| S1 | Session → DocModel | call | the new commands | typed error, no change | T-SESSION-111 |
| S2 | Session → Rebuilder | call | rebuild(part, several edited steps) | refuse or flag (D141) | T-SEAM-111 |
| S3 | Session → AssemblySolver | call | which shapes of a new part take joints over, which places are like a given one, and which of them are taken | the joint is lost and named, or INVALID_ARGS with the reason, no change | T-SESSION-118 |
| S4 | Session → DrawingEngine | call | notes, tolerances, part numbers | the item is marked with its reason | T-SEAM-117 |
| S6 | Session → KernelClient | call | measure, outline, interference with a gap | typed KERNEL error | T-SEAM-113 |
| S8 | Rebuilder → SketchSolver | call | solve(sketch) with points that are given | SKETCH_CONFLICT, naming the rule | T-SEAM-112 |
| S9 | Rebuilder → KernelClient | call | outline of edges before a sketch is solved | the sketch is flagged | T-SEAM-112 |
| S10 | DrawingEngine → KernelClient | call | projectView with hidden and smooth lines, from triangles for many bodies; where each part can be seen | view marked failed, or its numbers marked with the reason | T-WORKER-34, T-WORKER-35 |
| S15 | AgentTools → Session | call | everything above | structured tool error | T-E2E-61 |
| S17 | AgentTools → Renderer | call | picture with hidden bodies and a cut | RENDER_UNAVAILABLE | T-TOOLS-111 |
| S21 | AppShell → Session | call | the same as user actor | typed error to UI | T-SHELL-61 |
| S24 | ViewportUI → Renderer | WASM call | setHidden, setSection | fallback or message | T-SEAM-114 |
| S25 | SketchUI → AppShell | Tauri IPC | use_sketch_tool, take_edges, a DXF file | error shown inline | T-SKETCHUI-22, T-SHELL-62 |
| S26 | PanelsUI → AppShell | Tauri IPC | measure, weight, standard part, case, exchange, repeat | error shown inline | T-PANEL-69 |
| S42 | Session → CircuitDrafter | call | the new names beforehand; the steps renumber and duplicate | typed error with its field, nothing drafted | T-DRAFT-11, T-DRAFT-12 |
| S67 | BoardUI → AppShell | Tauri IPC | use_board_tool, figures, the nets of all pads | error shown inline | T-BOARDUI-41 |

**Repository layout**, with what this design adds or changes:

```
crates/
  shared/formula/                           new: value(text), names, renaming; its cases are also read by the window's tests
  shared/lettering/                         new: the font, its widths and outlines (the font moves here from drawing-exporter)
  shared/fasteners/                         new: one table for each kind of screw, nut, washer, insert, standoff
  modeling/sketch-tools/                    new: one file for each tool
  modeling/part-templates/                  new
    src/standard.rs       steps of screws, nuts, washers, inserts, standoffs
    src/case.rs, case/    steps of a case and its lid
  drawings/flat-files/                      new
    src/dxf/              the frame of a DXF file: its head, tables and blocks
    src/cutting.rs        lines, arcs and circles at 1:1 as DXF
    src/reading/          a DXF file as curves, with what was left out
    src/printing.rs       meshes with names as 3MF
  boards/board-tools/                       new
    src/arrange.rs        align, spread, grid, circle
    src/stitch.rs         vias in an area
    src/fence.rs          vias along tracks
    src/under_pad.rs      vias under a pad
    src/clean_up.rs, clean_up/      doubled, loose and useless pieces, and those in one line
    src/widen.rs, widen/  wider tracks where there is room, also for a current
    src/settled.rs        what areas keep connected beside new copper
    src/names.rs, names/  places for the names on the print
    src/channels.rs, channels/      groups that are wired alike, and the layout of one for the others
    src/figures.rs        what a board consists of
  boards/board-checker/src/currents.rs, currents/, ground_cuts.rs      new
  documents/doc-model/src/number.rs, look.rs, note.rs       new
  documents/doc-model/src/feature.rs, sketch.rs, reference.rs, drawing.rs, command.rs, apply/, validate/
  documents/electronics-model/src/rules.rs
  geometry/kernel-worker/src/features/ends.rs, bodies.rs, text.rs, thread.rs      new
  geometry/kernel-worker/src/measure.rs, outline.rs                               new
  geometry/occt-bridge/cpp/, build/libraries.rs
  modeling/sketch-solver/src/rules.rs, rebuilder/src/follow.rs
  geometry/kernel-worker/src/view/seen.rs, sightings.rs                           new
  drawings/drawing-engine/src/annotate/
  drawings/drawing-engine/src/notes.rs, pointing.rs, part_numbers.rs, room.rs, parts_list.rs      new
  circuits/circuit-drafter/src/numbering.rs, draft/renumbering.rs, draft/duplicating.rs, circuit-checker/src/cable.rs      new
  rendering/renderer/src/gpu/shaders/, pick.rs, viewport.rs
  session/session/src/numbers.rs, sketch_tools.rs, templates.rs, measuring.rs, board_tools.rs, weights.rs, flat_files.rs, inserting_dxf.rs, project_view/cables.rs      new
  agent/agent-tools/src/catalog/numbers.rs, measure.rs, make_part.rs, sketch_tools.rs, boards/tools.rs, cables.rs      new
apps/desktop/
  src-tauri/src/tools.rs                    new: the requests of the tools
  src-tauri/src/dxf.rs, picked.rs           new: DXF files for a sketch, and which files the user has picked
  src/shared/numbers/                       new: formulas in fields
  src/generated/screws.json                 new: the table of screws, written by its test
  src/features/panels/project/, forms/      new files: numbers, look, standard parts, screws
  src/features/sketch/tools/                new
  src/features/viewport/section/            new
  src/features/drawing/model/, forms/, sheet/      new files: notes, part numbers, parts list
  src/features/board/tools/, arranging/     new files
  src/features/circuit/                     new files: renumbering, comparing plugs
  src/app/workspaces/counterparts.ts        new: the ways between a circuit and its board
  src/dev/                                  the played backend learns each request
```

`tests/architecture` gets the seven crates with these edges: `formula`, `lettering` and `fasteners` use nothing; `sketch-tools` uses `doc-model` and `sketch-outline`; `part-templates` uses `doc-model`, `fasteners`, `formula`, `sketch-outline` and `sketch-tools`; `flat-files` uses `mesh-data`; `board-tools` uses `board-checker`, `copper-filler`, `copper-geometry`, `electronics-model` and `electronics-state`. `doc-model` may use `formula`, `kernel-worker`, `drawing-engine` and `drawing-exporter` may use `lettering`, `drawing-exporter` also `flat-files`, `session` the four that make edits or files, `fasteners` and `sketch-outline`, and `agent-tools` may use `fasteners`.

**Wired together in:** Session, which calls each of them directly.

**Where a change goes:**
- Another function in formulas: `formula/src/functions.rs` and its case in the shared list.
- Another screw size or a corrected number: one line in `fasteners`.
- Another sketch tool or board tool: one file there, one entry in the request, one button.
- Another start value for a case: `part-templates/src/case/choices.rs`.

## 7. Decisions

Chapters 4 to 6 are in the [details](more-tools.components.md). D139 to D160 were taken as recommended, because the owner asked for defaults.

| ID | Question | Answer | Consequence, and what else was possible | Status |
|---|---|---|---|---|
| D139 | Where do named numbers live? | One list for the project, and the name is what formulas use | One number drives several parts. A list for each part would need a second kind of name for shared ones | default |
| D140 | How is a formula kept? | As text beside the plain number that it gives | Kernel, checks, files and older code see plain numbers. Changing every number to a new type would touch each of them | default |
| D141 | What if a changed number breaks a step? | The change is refused as a whole, naming the step, as when that step is edited. Later steps that only stand on it are flagged | The same rule as today (D14). Letting it stand broken would hide what else the number drives | default |
| D142 | Are planes steps of their own? | No. A plane is said where it is needed: by a face and a distance, two faces, or an edge and an angle | No extra line in the list of steps. Many programs have plane steps, which then have to be hidden | default |
| D143 | How does an extrusion end at a face? | The end is a choice of the step. A flat face, in front of the whole sketch, with a distance before or behind it | Curved faces are refused at first, because other programs fail on some of them | default |
| D144 | How are bodies moved and split? | By two new steps. A moved body keeps its name and the names of its faces | Later steps go on working. Copies are bodies of their own | default |
| D145 | What does "switched off" mean for others? | Steps that need it are off with it, and say so. They are not problems | Switching it on again brings all back. Asking for each one would be tedious | default |
| D146 | How are tools built that change many things? | As a pure function that turns the wish into ordinary edits. Session carries them out as one change (like D52) | Window and agents get the same tool. Doing it in the window would leave agents without | default |
| D147 | How do agents get so many tools? | Seven new ones, each with a list of kinds: numbers, measure, sketch tool, make a part, look, board tool, cable. The rest are fields of tools that exist | The list of tools stays readable. One tool for each function would double it | default |
| D148 | Are threads real? | Both: a note as before, or a step that cuts a real thread with at most 150 turns | Real ones are for printing. Drawings and screws from the table keep plain cylinders, because real threads make everything slow | default |
| D149 | What is a standard part? | An ordinary part made of a few steps, named by its standard | It can be measured, changed and exported like any other. A library of files would have to be shipped and kept | default |
| D150 | Does a part have a material by itself? | No. Without one there is no weight, and allsmith says which parts have none | A silent default gives wrong weights | default |
| D151 | Are hiding and cutting part of the project? | No, they are how someone looks at it | No undo steps for looking. Views that are saved can come later | default |
| D152 | Which distance is measured? | The smallest one, exactly, by the kernel, with the distance of axes, centres and planes beside it | The two are easily confused, so both are named | default |
| D153 | What happens to joints when a part is exchanged? | A joint goes over if exactly one face or edge of the new part lies at the same place. Otherwise it is flagged, and the answer names it | Nothing is guessed. Losing all joints, as today, makes exchanging useless | default |
| D154 | How are large assemblies drawn? | From triangles, when there are more than 60 bodies or a real thread. Single parts keep exact lines | Seconds instead of a stop after 30 s. Dimensions always come from the model | default |
| D155 | Where do true lines and arcs go? | Into a cutting file of its own, for one flat face or sketch at 1:1 | A laser service gets what it wants. The sheet stays a sheet | default |
| D156 | What is a case? | Two ordinary parts with named numbers, and an assembly with the board in it | The user can go on from there. A step "case" that follows the board would be hard to change | default |
| D157 | How are currents checked? | A net class has a current. For each track the wider of two formulas counts, for vias the walls of all that work together. What the formulas do not cover is named as not judged | Honest and quick. A calculation of the whole copper needs a plan of its own | default |
| D158 | Do vias, texts and copies follow later changes? | No. They are ordinary items, and the tool can be used again | Simple files, and KiCad reads them. KiCad 11 keeps such groups alive, which can come later | default |
| D159 | How are channels matched? | By their connections, footprints and values, not by names | Works for any numbering. A channel that does not match is named with the reason | default |
| D160 | In which order is it built? | First what most depends on: numbers, measuring, board tools. In each group the most used comes first. The case is last | Each slice is useful by itself, so it can end after any of them | default |

## 8. Assumptions

The owner accepted all of them on 2026-12-31. Defaults that came up while a slice was built begin at A821, five numbers for each slice: B101 has A821 to A825, B102 A826 to A830, and so on up to B123 with A931 to A935. B116 needed one more, A936.

| ID | Default | If it is wrong |
|---|---|---|
| A701 | A name begins with a letter, followed by letters, digits and `_`, 64 characters at most. Units, functions and `pi` are no names, and two names may not differ in capital letters only | One rule |
| A702 | At most 1,000 numbers. A formula has at most 500 characters and 50 levels of parentheses | Two numbers |
| A703 | A number without a unit in a formula is in millimetres or degrees, in a project with inches too. The result stands beside the field. Units are `mm`, `cm`, `m`, `in`, `mil` and `deg` | Formulas would change their meaning with the display units |
| A704 | Formulas know `+ - * / ^`, parentheses, `min max abs sqrt sin cos tan asin acos atan round floor ceil` and `pi`. Angles are in degrees | More functions in one file |
| A705 | Formulas can stand for the numbers of steps, for distances, radii and angles in sketches, and for planes. Not for points, joints, drawings and boards | Joints next, if they are missed |
| A706 | Typing a number in place of a formula ends the formula. A field that an edit leaves as it is keeps it | An agent has to repeat all formulas |
| A707 | A number that is in use cannot be deleted. The message names up to five users | It could be replaced by its value |
| A708 | When a project is read, formulas win over numbers that were changed by hand in its files | The other way round |
| A709 | Only steps whose own number changes can have a change refused. A step that was broken before does not count | Numbers could not be changed in a part with a broken step |
| A710 | Middle planes only between faces that are parallel within 0.01° | The plane that halves the angle |
| A711 | A plane can be turned once, from -360° to 360°, around any axis or straight edge | Turning twice |
| A712 | "Through all" needs a body to cut or to share space with, and leaves it on the side it points to, with "both sides" on both | One more choice |
| A713 | A second side of an extrusion has its own distance, and only goes with a distance on the first | More combinations |
| A714 | An uneven chamfer names the face on which its second size is measured. That face has to be at every one of its edges | A choice for each edge |
| A715 | Walls that grow outward keep the body's old surface as the inside | None |
| A716 | The window offers a diameter for circles and a radius for arcs. Both rules work for both | Which one is offered first |
| A717 | Up to 20 steps can be repeated together, in their order: extrude, revolve, sweep, loft, hole and text | More kinds |
| A718 | A second direction only for rows. Counts multiply, 1,000 at most. Copies along the first direction keep the names they have today | None |
| A719 | A moved body can leave up to 100 copies, each one move further | One number |
| A720 | Bodies are scaled evenly, by 0.001 to 1,000, from the origin of the part | A chosen centre |
| A721 | After a split the half that the plane points to keeps the body's name | The other half |
| A722 | A part with steps that are switched off can be exported, and the answer says so | It is refused |
| A723 | A step moves up and down the list, but not across one that it uses or that uses it | Dependants could move along |
| A724 | A duplicate is called "… copy" and has the same look and formulas. Drawings and instances are not copied | One more question |
| A725 | A slot is given by its two centres and its width, a polygon by its centre, 3 to 50 sides and the size across its flats | Across its corners |
| A726 | Every sketch tool leaves rules, so that the shape holds, and its sizes as numbers that can be changed | Loose lines |
| A727 | A rounded or bevelled corner keeps its old corner as a construction point, so that distances measured to it hold | They would be lost |
| A728 | Trimming takes the piece away up to the next crossings, or the whole curve if there are none | It is refused |
| A729 | Offsetting works on one closed outline or one open chain of lines and arcs. Corners stay sharp. An open chain can become a closed wall | Round corners |
| A730 | A mirrored copy in a sketch follows its original | Loose lines |
| A731 | Taken-over edges are straight, or circles and arcs parallel to the sketch. Others are refused with the reason | Curves made of short lines |
| A732 | They count for the outline unless they are construction lines. They have a colour of their own and cannot be dragged | Always construction |
| A733 | When such an edge is gone, the sketch is flagged. "Let go" makes the line an ordinary one where it was | The sketch breaks for good |
| A734 | Text is one line of up to 100 characters from 1 to 1,000 mm high, in the font of the drawings. Its height is that of a capital letter | A choice of fonts |
| A735 | Letters that the font does not have are refused by name | A box is drawn |
| A736 | Real threads have the metric form with 60°, on a whole round face, with a pitch from 0.2 to 10 mm | Other forms |
| A737 | Play for printing is entered for each thread, 0 at first. The form names 0.1 to 0.2 mm as usual for printing | A value for the project |
| A738 | Screw sizes M1.6, M2, M2.5, M3, M4, M5, M6, M8 and M10 | Lines in a table |
| A739 | A hole for a screw is medium by ISO 273 unless chosen otherwise: fine, coarse, for cutting a thread, or for an insert (M2 to M6). It stays an ordinary hole with ordinary numbers | The step remembers the screw |
| A740 | Counterbores fit cap screws by DIN 974 with washers left out, countersinks have 90° | Lines in a table |
| A741 | Standard parts: cap screw ISO 4762, button head ISO 7380-1, countersunk ISO 10642, hexagon ISO 4017, nut ISO 4032, washer ISO 7089, insert, hexagon standoff. Shanks are plain and have the nominal size, heads the largest | More kinds |
| A742 | A standard part that is in the project already is used again | A second one is made |
| A743 | Screws, nuts, washers and standoffs are steel, inserts brass | No material |
| A744 | A part without a colour is grey as today. Choosing a material changes no colour | Materials bring colours |
| A745 | 24 materials with their density are offered. Others can be entered with name and density | A table |
| A746 | Weights are of solid bodies. The window says that printed parts with a filling are lighter | A share for the filling |
| A747 | Boards and what lies on them have no weight, and are named as not counted | A guess for the plate |
| A748 | Colours go into STEP files, not into STL and 3MF | Colours for printers that change filament |
| A749 | Two selected shapes are measured at once, without a button | A tool of its own |
| A750 | "Too close" lists pairs from 0.001 mm up to the chosen value. What touches is not listed, because most screws touch. 0 turns it off | Touching pairs are listed too |
| A751 | Things on the same board are not compared with each other (A139) | The board check does that |
| A752 | What is hidden stays hidden for an assembly or part until the project is closed. It still counts in checks, weights and files | It is saved |
| A753 | Keys: H hides what is selected, Shift+H shows everything, I shows only what is selected | Other keys |
| A754 | The cut lies across X, Y or Z and is moved with a slider. Cut faces are filled in the colour of their part, darker | A cut along any face |
| A755 | Where bodies lie in one another, the filling can show the wrong one | Exact cut faces from the kernel, which take seconds |
| A756 | When a part is exchanged, "the same place" means the same kind of face or edge within 0.01 mm and 0.1° | Looser or tighter |
| A757 | "All equal places" are round edges or faces of the same part with the same radius and direction, at the same level | Each is picked by hand |
| A758 | Hidden lines are on as today. The window switches them off for isometric views. Smooth edges are off | Off for all |
| A759 | Lines from triangles are exact to 0.05 mm of the model | One number |
| A760 | A hole callout names count, thread or diameter, depth, and head: `4× ⌀6.6 ↧10`, then `⌴ ⌀11 ↧6.4`. Holes of one step and its repeats are counted | Holes of equal size are counted |
| A761 | Tolerances: one value with ±, two values, or a fit (H7, H8, f7, g6, h6, k6, n6, p6, s6 up to 120 mm) with its values in brackets | More fits |
| A762 | The general tolerance is a text in the title block. The window suggests `ISO 2768-m` and `ISO 2768-f` | A table of values |
| A763 | A note has up to 500 characters in up to 10 lines, with an arrow to an edge or face, or without | Longer texts |
| A764 | The surface mark has the form of ISO 1302 with a value for Ra, and says whether material has to be removed, may not be, or either | The form of ISO 21920 |
| A765 | Numbers in circles follow the bill of materials. allsmith places them around the view, and they can be dragged | Placed by hand |
| A766 | The parts list has number, quantity, name and material, stands above the title block and has at most 40 lines. What does not fit is named | A second column |
| A767 | A cutting file holds the outline and holes of one flat face or sketch on one layer, in millimetres. Curves other than arcs become lines within 0.01 mm | Splines |
| A768 | From DXF files come lines, polylines, circles, arcs, ellipses, splines and blocks. The rest is counted by kind. Ends within 0.02 mm are joined | More kinds |
| A769 | The unit is that of the file, otherwise millimetres, and can be chosen before. The size is shown | A question each time |
| A770 | A DXF file has at most 20 MB and gives at most 4,000 curves (A102) | Two numbers |
| A771 | A 3MF file has one object with a name for each chosen part, where it stands in its own coordinates | They are spread over the bed |
| A772 | A case starts with 1 mm around the board, walls and floor of 2 mm, 5 mm below the board or 1 mm more than its lowest part, 2 mm above its highest, both with more room if the screws or their inserts need it, openings 1 mm wider than the part on each side, and upright edges rounded by 3 mm | Numbers in one file |
| A773 | The lid has a lip of 3 mm with 0.3 mm play | Numbers in one file |
| A774 | Mounting holes name the screw: 2.2 mm M2, 2.7 mm M2.5, 3.2 mm M3, 4.3 mm M4, each within 0.15 mm. One screw goes from above through lid and board into a post with an insert | Screws from below |
| A775 | A board without such holes lies on a ledge, and the lid holds by its lip | Posts at the corners |
| A776 | Openings are offered for components that reach to the edge of the board, and the user ticks them | Every component |
| A777 | A case does not follow later changes of the board. Making it again gives new parts | It follows |
| A778 | Aligning goes by courtyards, or by middles. The outermost component gives the line, or a locked one | The first selected gives it |
| A779 | Spreading leaves equal gaps between the two outermost, or a chosen gap | Equal distances of middles |
| A780 | A grid is filled in rows in the order of the names. Spacing starts with the largest courtyard plus 0.5 mm | Order by place |
| A781 | On a circle components turn with it, unless this is switched off | They keep their direction |
| A782 | Locked components never move, and are named. What overlaps afterwards is named, not prevented | It is refused |
| A783 | Measuring on a board goes between two clicks that catch pads, vias, ends, corners and middles. Nothing is saved | Dimensions on the board |
| A784 | The figures of a board: size, area, layers, components, tracks, vias, holes by size, finest track, and what costs extra at JLCPCB as of a named date | Other makers |
| A785 | The length of a net is that of its tracks and vias. Areas are not in it, and that is said | An estimate through areas |
| A786 | Stitching vias stand 3 mm apart, or twice their width if that is more, in the size of the net's class, only where the net has copper on two layers. 2,000 at most. With 2 mm, as first planned, a board that is ground all over would have more holes than JLCPCB drills without extra cost | Numbers in one file |
| A787 | Vias along a track stand 2 mm apart, as close as the rules allow | One number |
| A788 | Vias under a pad have 0.3 mm holes, 1 mm apart. The answer says that open vias draw solder away | Numbers in one file |
| A789 | Cleaning up removes doubled pieces, loose ends and vias that join nothing, and joins pieces that lie in one line. Loops stay, vias in areas on two layers stay, locked items stay | Loops are opened |
| A790 | Widening goes in steps of 0.05 mm as far as the rules allow. Pieces that stay narrower are named | They are cut into pieces |
| A791 | The current of a class counts for each of its nets, in ampere, steady or as RMS. A line that carries less than its net is accepted once, or gets a class of its own | A current for each pin |
| A792 | Copper may get 10 K warmer, one number for the board from 10 to 100 | A number for each class |
| A793 | Not judged: areas and their necks, more than 20 A, tracks over 10 mm wide. The answer says so | Silence |
| A794 | Walls of vias are 18 µm thick. Vias of one net that join the same two pieces of copper within 5 mm of each other work together (A919) | One number |
| A795 | One finding for each net, at its narrowest piece, with the number of others. It is a warning | One for each piece |
| A796 | Ground is a net with GND in its name, or one that is called EARTH, VSS or VSSA. KiCad tells ground pins in the same way. A cut counts if the track leaves the ground of the next copper layers and returns to it, and what flows back has a long way around it (A917) | A list in the rules |
| A797 | Names go to places along the four sides of their part, lying or upright, 0.15 mm from pads and at least 1 mm high with lines of 0.15 mm. What finds no place stays and is named | Smaller names |
| A798 | A channel is a set of chosen components. allsmith finds the others that are wired in the same way and offers them | The user names each |
| A799 | Tracks, vias and areas that belong to the chosen components are repeated (A927). What would break a rule is left out and named | The channel is refused |
| A800 | Renumbering goes page by page, from left to right in rows or from top to bottom in columns, from 1 for each letter | Other orders |
| A801 | A duplicated block gets new names for its components (A932). Nets with a name stay the same net | New nets |
| A802 | Two plugs are compared pin 1 to pin 1, or in reverse. Equal names fit, different ones are listed, a supply that meets ground is an error | A list of pairs by hand |
| A803 | Everything that agents are told about sizes is in millimetres with four decimals | Fewer |

## 9. Build plan

**Prototypes**

| Proto | Proves | Pass | If it fails |
|---|---|---|---|
| P21 | Real threads are valid and quick enough | **Done on 2026-12-30:** F143, eight sizes from M3 to M42, outside and inside | Threads stay a note |
| P22 | Text, splitting, uneven chamfers and walls outward work | **Done on 2026-12-30:** F144 | The slice goes without it |
| P23 | Large assemblies can be drawn from triangles | **Done on 2026-12-30:** F145, 25 times faster | A limit of bodies for each view |
| P24 | Currents: the worked example of the sources | 5 A on an outer layer, 35 µm, 20 K: 1.82 mm by the one formula, 2.49 mm by the other | B120 waits |

| ID | Slice | Components | Depends on | Done when |
|---|---|---|---|---|
| B101 | Walking skeleton: named numbers for agents | Formula, DocModel (numbers, formulas), Rebuilder (several edited steps), Session (set, rename, delete), AgentTools (edit_numbers) | none | T-FORMULA-01, T-FORMULA-02, T-FORMULA-03, T-DOC-41, T-DOC-42, T-DOC-43, T-DOC-44, T-DOC-45, T-REBUILD-21, T-SESSION-111, T-TOOLS-101, T-SEAM-111, T-E2E-61 |
| B102 | Numbers in the window: the list, and formulas in every field | PanelsUI (Numbers, fields), SketchUI (values) | B101 | T-PANEL-61, T-PANEL-62, T-SKETCHUI-21 |
| B103 | Planes, ends, uneven chamfers, walls outward, diameters | DocModel, OcctBridge, KernelWorker (ends, planes), SketchSolver (diameter), AgentTools, PanelsUI (forms), SketchUI | none | T-DOC-46, T-WORKER-21, T-WORKER-22, T-WORKER-23, T-SKETCH-21, T-TOOLS-102, T-PANEL-64, T-SKETCHUI-25 |
| B104 | Several steps repeated; bodies moved, copied, split | DocModel, KernelWorker (bodies, patterns), Rebuilder, AgentTools, PanelsUI (forms) | none | T-DOC-47, T-WORKER-24, T-WORKER-25, T-WORKER-26, T-REBUILD-22, T-TOOLS-103, T-PANEL-65 |
| B105 | Steps switched off and moved, parts duplicated | DocModel, Rebuilder (left out), Session (duplicate), AgentTools (edit_feature, make_part), PanelsUI (menus) | none | T-DOC-48, T-REBUILD-23, T-SESSION-112, T-TOOLS-104, T-PANEL-66 |
| B106 | Sketch tools | SketchTools, DocModel (reshape), Session (use_sketch_tool), AgentTools, AppShell, SketchUI | none | T-SKTOOL-01, T-SKTOOL-02, T-SKTOOL-03, T-SKTOOL-04, T-SKTOOL-05, T-SKTOOL-06, T-DOC-49, T-SESSION-113, T-TOOLS-105, T-SKETCHUI-22 |
| B107 | Edges of the body in a sketch | DocModel (follows), KernelWorker (outline), SketchSolver (given points), Rebuilder (follow), SketchTools (does not cut them), Session (take_edges), AgentTools, AppShell, SketchUI | B106 | T-WORKER-27, T-SKETCH-22, T-REBUILD-24, T-SESSION-114, T-TOOLS-106, T-SKETCHUI-23, T-SEAM-112 |
| B108 | Text and real threads | Lettering, DocModel, OcctBridge, KernelWorker (text, thread), DrawingExporter (font), AgentTools, PanelsUI (forms) | none | T-LETTER-01, T-DOC-50, T-WORKER-28, T-WORKER-29, T-DRAWEXP-11, T-TOOLS-107, T-PANEL-67 |
| B109 | Holes by screw size, standard parts | Fasteners, PartTemplates (standard), Session (add_standard_part), AgentTools (make_part), AppShell, PanelsUI | B105 | T-FASTEN-01, T-TEMPLATE-01, T-TEMPLATE-02, T-SESSION-115, T-TOOLS-108, T-PANEL-68, T-PANEL-69 |
| B110 | Colour, material, weight | DocModel (look), OcctBridge, KernelWorker (centre, colours in STEP), Session (weights, colours), AgentTools (set_look), PanelsUI | none | T-DOC-51, T-WORKER-30, T-WORKER-31, T-SESSION-116, T-TOOLS-109, T-PANEL-70 |
| B111 | Measuring between two things, parts too close | KernelWorker (measure, gaps), Session (measure), AgentTools (measure), AppShell, PanelsUI | none | T-WORKER-32, T-WORKER-33, T-SESSION-117, T-TOOLS-110, T-SHELL-61, T-PANEL-71, T-SEAM-113 |
| B112 | Hiding parts, looking inside | Renderer, ViewportUI, AgentTools (render_view) | none | T-RENDER-41, T-RENDER-42, T-VIEW-41, T-VIEW-42, T-TOOLS-111, T-SEAM-114 |
| B113 | Exchanging and repeating parts in assemblies | DocModel, AssemblySolver (exchange, equal places), Session (exchange, repeat), AgentTools (edit_assembly), AppShell, PanelsUI | none | T-DOC-52, T-JOINT-07, T-JOINT-08, T-SESSION-118, T-SESSION-119, T-TOOLS-112, T-PANEL-72 |
| B114 | Drawings: lines, large assemblies, hole callouts, tolerances | DocModel, OcctBridge, KernelWorker (lines), DrawingEngine, DrawingExporter, Session (texts of callouts), AgentTools, DrawingUI | none | T-DOC-53, T-WORKER-34, T-DRAW-21, T-DRAW-22, T-DRAW-23, T-DRAWEXP-12, T-TOOLS-113, T-DRAWUI-11, T-SEAM-117 |
| B115 | Drawings: notes, surface marks, part numbers and parts list | DocModel, KernelWorker (where parts can be seen), DrawingEngine, DrawingExporter, Session (the bill of materials), AgentTools, DrawingUI | B114 | T-DOC-54, T-WORKER-35, T-DRAW-24, T-DRAW-25, T-DRAW-26, T-DRAWEXP-13, T-TOOLS-114, T-DRAWUI-12 |
| B116 | Files: cutting, printing, DXF into a sketch | FlatFiles, KernelWorker (borders of a face), DrawingExporter, Session, AgentTools (export_file, use_sketch_tool), AppShell, PanelsUI, SketchUI | B107 | T-FLATFILE-01, T-FLATFILE-02, T-FLATFILE-03, T-FLATFILE-04, T-SESSION-120, T-SESSION-121, T-TOOLS-115, T-SHELL-62, T-PANEL-74, T-SKETCHUI-24, T-E2E-62 |
| B117 | A case around a board | PartTemplates (case), Session (make_case), AgentTools (make_part), AppShell, PanelsUI | B106, B109, B116 | T-TEMPLATE-03, T-TEMPLATE-04, T-TEMPLATE-05, T-SESSION-123, T-TOOLS-116, T-PANEL-75, T-SEAM-116, T-E2E-63 |
| B118 | Arranging and measuring on boards | BoardTools (arrange, figures), Session (use_board_tool), AgentTools (use_board_tool, get_board), AppShell, FlatView (names), Renderer (lit), BoardUI | none | T-BTOOL-01, T-BTOOL-02, T-BTOOL-03, T-BTOOL-04, T-SESSION-124, T-TOOLS-117, T-FLAT-08, T-RENDER-43, T-BOARDUI-41, T-BOARDUI-42, T-BOARDUI-43 |
| B119 | Stitching, cleaning up, widening | BoardTools (stitch, fence, under_pad, clean_up, widen), Session, AgentTools, BoardUI | B118 | T-BTOOL-05, T-BTOOL-06, T-BTOOL-07, T-BTOOL-08, T-TOOLS-118, T-BOARDUI-44 |
| B120 | Checks for currents and cuts in the ground | ElectronicsModel (current), BoardChecker (currents, ground cuts), BoardTools (width for a current), AgentTools, BoardUI (rules) | B119 | T-ELEC-51, T-DRC-21, T-DRC-22, T-DRC-23, T-DRC-24, T-BTOOL-09, T-TOOLS-119, T-BOARDUI-45 |
| B121 | Places for names on the print | BoardTools (names), Session, AgentTools, BoardUI | B118 | T-BTOOL-10, T-BTOOL-11, T-TOOLS-120, T-BOARDUI-46 |
| B122 | One channel's layout for the others | BoardTools (channels), Session, AgentTools, BoardUI | B118 | T-BTOOL-12, T-BTOOL-13, T-BTOOL-14, T-TOOLS-121, T-BOARDUI-47 |
| B123 | Circuits: renumber, duplicate, to the board and back, compare plugs | CircuitDrafter, CircuitChecker (cable), Session, AgentTools (edit_circuit, check_cable), CircuitUI, BoardUI | none | T-DRAFT-11, T-DRAFT-12, T-ERC-11, T-TOOLS-122, T-CIRCUITUI-31, T-CIRCUITUI-32, T-BOARDUI-48 |

**Side by side:** the three groups share only lists: commands, the names of undo steps, the list of tools for agents, the window's types and its played backend. A session adds its lines there in one short go, always in a state that compiles, and does the rest in files of its own. Within the first group the slices follow each other, because most of them change the same steps.

**After every slice** its session writes below what was built, what was measured and which defaults came up. Commits, pushes and a portable build wait for the owner (D33).

### What was built

| Slice | Built | Defaults that came up |
|---|---|---|
| B101, 2026-12-30 | As planned. All changes of numbers are one command with a list of edits, because an agent often sets several at once and the results are worked out only once at the end. What can follow a formula is a fixed list for each kind of step, so a word can never stand where a formula is expected | A821, A822 |
| B102, 2026-12-30 | As planned. The window has its own reader of formulas, so that the result stands beside the field while somebody types. It reads the same list of cases as the program's, and what is saved is what the program works out | A826 to A829 |
| B103, 2026-12-30 | As planned. A form shows only the fields that say something for the chosen end or plane, so nothing hidden can be wrong or be sent, and what somebody entered before is found again as long as the form is open. Agents could not write out what holds anyway, such as an offset of 0: a step leaves that out when it is written, and what was missing there counted as unknown. Now a field is unknown only when nothing reads it | A831 to A835 |
| B104, 2026-12-30 | As planned. Steps that are repeated together belong together at each place: a hole through a repeated plate goes through the copy of the plate, not through the original again. The numbers of copies are given out so that another count changes no name, neither in a row nor in a grid | A836 to A840 |
| B105, 2026-12-30 | As planned. What a step needs is asked in one place, for switching off, for moving and for finding what is broken. A copy of a part is made from its written form with new IDs everywhere, so nothing in it can point at the original | A841 to A845 |
| B106, 2026-12-30 | As planned. A tool draws its result into a copy of the sketch, and the edits are the difference between the two. So the preview at the pointer is always what the click does, and the window and agents get the same. A request can bring points along that are drawn first in the same step, for a shape that sticks to a line or a middle | A846 to A850 |
| B107, 2026-12-30 | As planned. The project keeps both where a taken line lies and which edge it follows, and after every change it stands where the edge is now. The solver gets the old and the new places. The old ones tell on which side of an edge the user's own lines belong, so nothing turns over, however far the body moves. A sketch that has lost an edge has no place in the picture until it is let go, like one that has lost its face | A851 to A855 |
| B108, 2026-12-30 | As planned, but without another library: a spiral is a straight line on a cylinder, which OCCT can draw already. Trials showed a fault in OCCT that nobody is told about. If the side of a groove is one single face over several turns, cutting it gives an empty or an unchanged body, and OCCT calls that valid. So each turn has faces of its own, and a test compares the volume with the formula. A thread takes about 60 ms for each turn, and only faces are named by turn, so another length changes no name | A856 to A860 |
| B109, 2026-12-30 | As planned. One table says which holes and parts there are. The program reads it directly, and its test writes the list for the window, so the form, the agents and the standard parts always have the same numbers. A hole does not remember its screw: the form finds that by the numbers. All 62 parts are built in the real geometry by a test, and those in M3 have the heights and volumes that were worked out by hand | A861 to A865 |
| B110, 2026-12-30 | As planned. The kernel now also gives the middle of each body, so the window and agents get the weight without asking for it separately. Whoever wants the weight of an assembly sees at once which parts have no material and can set it on the spot | A866 to A870 |
| B111, 2026-12-30 | As planned. The search goes through the triangles of both shapes first, and only the pieces that can be closest are measured exactly. OCCT's own search compares every corner with every edge, which takes too long for perforated plates. On the drone with its boards, the check takes 4 s without a length, 7 s up to 2 mm and 53 s up to 10 mm | A871 to A875 |
| B112, 2026-12-30 | As planned. Where one would look into a body through the cut, the renderer paints it in one flat colour. No new shapes have to be worked out, so the cut follows the slider in every frame: on the drone, at most 15 ms passed between two. A known limit: where something touches a cut body from behind, single pixels of the filling can be slightly darker | A876 to A880 |
| B113, 2026-12-30 | As planned. Both work with the faces and edges that the session knows already, so the kernel has nothing to do. An exchange moves nothing: a joint goes over where the new part has the same shape at the same place, and every other joint is flagged and leads to its repair. What is repeated hangs on joints of its own, like the first. On the drone, each takes about half a second. There, a motor screw also went into two equal holes of the arm that other screws use, so places can be picked as well | A881 to A885 |
| B114, 2026-12-30 | As planned. The lines of a large view come from the triangles that every part keeps, and pieces that belong to one edge are joined again, so that dashes run on. In an unoptimized build, the whole drone with its boards is there after 1.3 s without hidden lines and after 3.7 s with all lines, and after 0.3 s when it is drawn again. A real thread is drawn that way too: seen along its axis, an M6 thread with 20 turns takes 5.5 s with exact lines and 6 ms from triangles. A known limit: behind a round edge that is seen at a shallow angle, a line from triangles can end up to 0.6 mm sooner or later than the exact one. A callout takes its numbers from the step that drilled the hole, so it also says what the view does not show, such as the depth | A886 to A890 |
| B115, 2026-12-30 | As planned. To know where a number may point, the kernel draws the parts of a view into a picture in which every pixel knows its part. So a leader ends on what shows of a part, never on something in front of it. Numbers find their places after everything else on the sheet and keep clear of it. On the drone pulled apart, with 49 kinds of parts, that takes 1.1 to 1.5 s in an unoptimized build, and 30 to 80 ms when the sheet is drawn again. On 400 random sheets from A4 to A2 with up to 40 parts, no leaders crossed and no number was missing. A known limit: 3 of them, all A4, were too full, and circles stood on the view, a leader ran through the title block, or the name of the view stood in it | A891 to A895 |
| B116, 2026-12-30 | As planned. Cutting files and sheets share one frame for DXF, and the files of sheets are the same byte for byte as before. The kernel gives the borders of a face as true lines and arcs, seen from outside of the body. A 3MF file has the triangles of the 3D view, like an STL file, so nothing is worked out again for it. The reader was compared with another program on 320 files with random content: no curve was more than 0.02 mm away from where that one has it. A DXF file goes into a sketch after its size, its unit and what it leaves out have been shown, and hangs at the pointer until it is put down. The centre of each arc is moved by less than a millionth of a millimetre, so that both ends are equally far from it and the solver leaves everything where the file has it | A896 to A900, A936 |
| B117, 2026-12-30 | As planned. Case and lid are drawn where the board lies, so they stand right without being moved, whatever numbers they get later. How much room each component needs comes from its 3D shape, and only a height that nobody has entered is a guess, which the form names. In the real geometry, a case for a bare board has the volume that was worked out by hand. Around a full board with screws in its holes and cables in its openings nothing shares space, also with other values for seven of its numbers. A known limit: an outline of more than 60 lines and arcs gets a box around it, because the solver would need seconds for the walls | A901 to A905 |
| B118, 2026-12-30 | As planned. A tool answers with ordinary edits of the board, with what it left out and with what somebody should look at now. The figures of a board stand in `get_board`, so agents need no second tool for them. For the net that lights up, the renderer got a veil: it lies over the picture, and what is lit is drawn once more above it in its own colours. So nothing has to be drawn anew when another net is chosen | A906 to A910 |
| B119, 2026-12-30 | As planned. Every new via and every track that changes goes through the same check as what a user lays. After a clean-up, what each net joins is compared with what it joined before, and a net that would have come apart is left as it was. New copper pushes areas back, so they are filled once more with it, and what would cut something off is given up. Without that, widening and stitching on the boards of the keyboard and the drone cut pads and vias off from areas, now no tool leaves a new problem there. The slowest use, stitching the drone's power board every 1 mm, takes 8 s in an unoptimized build | A911 to A915 |
| B120, 2026-12-30 | As planned, except when a cut in the ground counts. On real boards its width says little, because the ground keeps its distance from every hole and nearly all of those gaps do no harm. What counts is how far what flows back has to go around it. The check and the widening ask the same function how wide a track has to be, so a track that was widened for its current never gives a warning. With a usual current on every net, checking the boards of the keyboard and the drone takes at most 4 % longer, and looking for cuts on boards with four layers 8 to 11 %. At the most, with 2 A on every net, the boards of the drone take 41 to 48 % longer. The keyboard has two layers, and if every single net there asked for unbroken ground, its check would take twice as long, 35 instead of 18 ms. As the drone's boards are now, four nets cross from one piece of the ground to another: two on the speed controller and two on the power board. On the keyboard, once USB asks for it, `USB_DP` crosses a cut with 161 mm around it | A916 to A920 |
| B121, 2026-12-30 | As planned, with places all along the four sides of a part instead of eight. A name that can be read stays where it is, so a second use changes nothing. KiCad judged the result with JLCPCB's values for print. On the keyboard it finds 73 faults with the names at the places that the library gives them, and none after 71 of the 152 have moved. The drone's boards are too crowded for all 199 names: 116 can be read afterwards, the other 83 are listed because there is no room for them or their part is locked, and KiCad finds no fault between two names that can be read, or between such a name and a pad. Each board takes less than a second in an unoptimized build, and 1,000 crowded parts take 7 s | A921 to A925 |
| B122, 2026-12-30 | As planned. The search goes from net to net, so the names of components and nets play no part in it. On the drone's speed controller it finds the two other motor channels with their 12 components each, and on the keyboard the 65 other keys with their diodes, each time within 10 ms. Repeating takes less than half a second on the keyboard. What would be too close to something is left out and named, there 11 tracks of 8 nets, whose connections are open afterwards. Nothing touches that should not. The three channels of the speed controller were laid out one by one and are not quite alike, so with all 12 components both others are left out as a whole, with the reason. A star of 64 equal parts can be matched in more ways than anybody waits for. If it differs somewhere, the search gives up after about 1.5 s in an unoptimized build and says so | A926 to A930 |
| B123, 2026-12-30 | As planned. A copy never connects with what is there already: it has to have the same connections as the original, and nothing else may change. A test compares both net by net on random blocks, and one in about 360 is refused, because two of its pins are too close to write a name at each. What a component shares with others is joined by names, so a block can be copied out of the middle of a circuit. On the five circuits of the drone sample, 33 blocks of 1 to 70 components were copied in 0.3 to 1.5 s each, and new numbers for a whole circuit took at most 1.1 s. Every net was as it has to be, and undo brought everything back. Of its cables one pin was named: it is `BATT_READ` on one board and `+BATT` on the other, with a resistor between them that is meant to be there | A931 to A935 |

| ID | Default that came up while building | Impact if wrong |
|---|---|---|
| A821 | In a formula, too, `1/2 in` is half an inch, as in the fields of the window. Otherwise a unit belongs to the number or the parenthesis before it, and none can follow a name. `round` takes halves away from zero | One rule, and one line in the list of cases |
| A822 | When files from two versions of a project come together, as after a crash, a formula that uses a number which is gone ends, and its plain number stays | The step would have to be flagged |
| A826 | The list of numbers stands under Parts only, folded as long as it is empty. It shows results in millimetres or degrees, as the formulas read them | One more place in the other tabs |
| A827 | While a formula is typed, names are offered right behind `=` and from the first letter of a word. Nothing is filled in without being chosen. A formula that is not finished yet is called a mistake only when the field is left | Reasons would flicker while typing |
| A828 | As long as a form is open, a formula stays with its place: whoever switches a hole to "through" and back finds it again. Saving drops the formulas of places that are not in use | It would have to be typed again |
| A829 | In a sketch, `ƒ` stands before a number that follows a formula, and the formula appears when the pointer rests on it. A distance that is measured backwards keeps its direction, as `-(…)` | The sketch could turn over when a number becomes a formula |
| A831 | A turned plane goes through its axis: the plane it comes from is first moved along its normal to the axis, unless the axis crosses it, then it turns around that point. So it turns like a door, and what is drawn on it keeps its distance from the axis | A sketch would float beside the edge that it was turned around |
| A832 | The distance past a face counts along the extrusion and square to the face: above 0 beyond it, below 0 before it. The whole plane of the face counts, not its outline, and it can stand at an angle to the sketch | Only faces that lie parallel and cover the outline could be an end |
| A833 | A middle plane looks where its first face looks. The form asks for the second face as soon as the first is picked, and for the edge of a turned plane as soon as its face is | One more click for each |
| A834 | With walls outward, the new outer faces get names of their own and the old names stay with the inside. Corners stay sharp, and an open face is still needed | Steps that use the old faces would jump to the outside |
| A835 | An extrusion that ends at a face or goes through all keeps no distance. In an open form the old one comes back with "After a distance", in a saved step it has to be entered again | A number that does nothing would stand in the step and mislead agents |
| A836 | The order in which steps are picked has no meaning. They are repeated in the order of the part, and a step that changed a body of another repeated step changes the copy of it at the same place. One that changed any other body changes that one at every place | The user would have to pick them in the right order |
| A837 | A second direction begins in the form with the spacing of the first, along Y, or along X when the first goes along Y. Its bodies are numbered from 1,001 on, so more copies in a row change no name | Fillets on copies would break when a row gets longer |
| A838 | Without copies the body itself is moved. With copies it stays, and each goes one move or turn further. What is mirrored or scaled gives one copy at most. No copy at all is not accepted while "Keep the original" is ticked | One more field |
| A839 | A move also counts for what is repeated later: a pattern of a hole begins where the hole is after the move | Copies would begin where nothing is any more |
| A840 | The half that is behind the plane is a new body of the split, with the old names behind `back`. A half that is kept alone keeps the body's name, whichever it is. A plane beside the body is refused | Steps after the split would lose their body |
| A841 | What is switched off is not judged. A step that is off, or that needs one that is, can be changed without being built, and the answer says so. When it is switched on again, whatever cannot be built is flagged, not refused | Switching on could be refused, and nobody would see what is broken |
| A842 | A copy of a part stands right behind the original, as "Lid copy" and then "Lid copy 2". The window opens it like a new part | One more click |
| A843 | A step that was built before has to be built at its new place as well, otherwise the move is refused. Later steps that break by it are flagged | A move could leave its own step broken |
| A844 | An export names the steps that are switched off themselves, for an assembly those of all its parts. The list of parts for STL files says it beforehand | A forgotten step would be noticed only on the finished part |
| A845 | An agent switches, changes and moves a step with one call of `edit_feature`, which is one undo step | Three calls, and three undo steps |
| A846 | A slot or polygon stays on what was clicked: a point, the origin, the middle or any place of a line. One that is drawn level stays level. Between two points of the sketch a slot has no length of its own. Both can be drawn as construction lines | Each shape would have to be tied down by hand |
| A847 | An offset is held by one construction circle in each corner, all of the same size, with the distance as their radius. So the copy follows its original, and one number changes the distance everywhere | The copy would stay behind when the original changes |
| A848 | A distance above 0 goes outward, or to the left of an open chain, which runs from the curve that was named first. The window takes the whole chain at the pointer, up to its end or a branch, and offers "Other side" and "Closed wall" | One more click for each line |
| A849 | Copies of construction lines are construction lines. When something is trimmed, a construction line cuts only other construction lines | A guide would cut the outline that it helps to draw |
| A850 | The numbers of a tool stand in a box over the picture, without formulas, and are kept as long as the sketch is open. What is to be mirrored is selected first. After a click nothing happens until the pointer has moved, so a double click does nothing twice | Numbers would have to be typed again, and shapes would lie on top of each other |
| A851 | Edges that meet in a corner of the body share a point in the sketch. When they no longer meet there, by more than 0.001 mm, the sketch is flagged | The outline would be open, and nobody would know why |
| A852 | What cannot be taken is left out and named with its reason. That is also an edge that the sketch follows already, or one that would lie exactly on another line. When nothing is left, or a reference is out of date, the whole request is refused | One upright edge would keep a whole face from being taken |
| A853 | A face gives all its edges, also those of its holes, and each only once. In the window "Take edges" (E) stays chosen for the next click, and what follows the body is purple | Every edge would need its own click |
| A854 | A taken line cannot be moved, reshaped, trimmed, rounded or bevelled, and the refusal says to let go of it first. Its corners can carry lines of one's own, and copies of it are ordinary lines | It would stop following without being asked |
| A855 | When the body changes, taken lines move along in the same undo step, and lines of one's own stay on their side of them. A flagged sketch names all lost edges at once, and one button lets go of all | One edge after the other would have to be let go |
| A856 | On a face, the middle of the face is the place 0, 0, and a text begins there centered. "Cut" goes into the body, everything else away from it, and "To the other side" turns that around. A text that is a body of its own is one body, however many letters it has | Each letter would be a body in the list |
| A857 | Play moves the whole thread back, all around and by at most a quarter of the pitch. It also moves the round face between the turns, which keeps its name | Play would only make the groove wider, and the thread would still bind at its tips |
| A858 | A thread runs out into the open where the round face ends at an edge, and stops half a pitch before a shoulder or the floor of a hole. A length that is longer than the face ends with it | A last turn that cuts into the head, or that is missing at the tip |
| A859 | Where a groove begins around the axis is counted from the origin of the part. So a screw and a nut that are drawn on the same axis fit into each other as they stand | Printed parts would fit anyway, but a check for overlaps in one part would find some |
| A860 | A round face counts as whole when it goes all the way around, even with cross holes in it that take up to half of it. The pitch can be at most the radius | Shafts with a cross hole could not have a thread |
| A861 | The hole for an insert is 1 mm deeper than the insert, so that molten plastic has somewhere to go | Inserts would stand out of the surface |
| A862 | Standard parts stand around the vertical axis. The origin lies where they touch what they are put on: shanks go down, heads up. A countersunk screw and an insert end level with it | They would have to be turned or moved in every assembly |
| A863 | The form names a screw if diameter, head and note of a hole are those of the table, for an insert the depth as well. A hole for cutting a thread gets the thread as its note. What was chosen stays as long as the form is open and the numbers fit to it | An ordinary hole of 5 mm would be called one for M6 |
| A864 | Lengths from 3 to 100 mm are offered that are 1.5 to 10 times the diameter, and one's own can have up to 1,000 mm. When a kind is not made in the chosen size, M3 is shown, and of the lengths the nearest one | A list of lengths for each norm |
| A865 | DIN 74 has no countersinks for M2 and M2.5, so they are 0.2 mm wider than the heads, as for M3. The side of a button head is a piece of a ball between its rim and the flat around its socket, a little rounder than the norm | Two numbers in the table, and another curve |
| A866 | The list has 24 materials, from steel to birch plywood, with densities from data sheets. One's own can have up to 25,000 kg/m³, a little more than the heaviest metal | One line for each further material |
| A867 | The window takes a density in g/cm³, as most data sheets state it. Files and agents use kg/m³ | One's own density would have to be converted by hand |
| A868 | A weight is shown in grams and from 1,000 g on in kilograms, in projects in inches as ounces and pounds, always with four digits | Other digits in two places |
| A869 | A color belongs to the whole part. What it consists of cannot have a color of its own | Single bodies or faces would need a color of their own, also in STEP files |
| A870 | Color, material and weight stand in the details of a part as long as nothing in the picture is selected. The weight of an assembly has a panel of its own | One more click, or a longer panel |
| A871 | Parts are found as too close up to 10 mm. The search takes longer with every millimetre | With a higher limit, the check would not finish in time on large assemblies |
| A872 | An angle goes from 0° to 90°, and 0° always means parallel, also for an axis along a face. Beside the smallest distance stands the one between planes, axes, lines or centres. Planes and lines that meet somewhere have none, and for two axes it tells how closely they pass | Another angle or distance would be shown |
| A873 | A click on a pair selects both things, for overlaps as well, and H and I work on both | Only one of the two would light up |
| A874 | The length for "too close" is off at first. It is kept for each assembly until the project is closed | It would have to be saved in the project |
| A875 | For measuring and for this check, OCCT makes the triangles in its quicker way. In 241 real STEP files with 27,251 faces, none was missing. Pictures and files for printing are made as before | The check would take longer |
| A876 | The pictures beside the export lists also show parts that are hidden, and the files contain them | Whoever hides a part would have to be told that it is missing in the file |
| A877 | Each panel hides and cuts for itself, as with the exploded view, and forgets it when the project is closed. In a part, the bodies of one step are hidden together. On a board, also on one in an assembly, single components can be hidden | One setting for all panels |
| A878 | H also hides the part whose row is open in the list. Afterwards nothing is selected. The view says how many things are hidden, and a click on that shows them all again | Only what is selected in the picture could be hidden |
| A879 | A cut begins in the middle, across X, and takes away the right half, or the front or top one for Y and Z. A button shows the other half, and each axis keeps its place. Cut faces cannot be clicked, nor what lies behind them. Parts with several colours are filled in dark grey, and glass stays glass | Other values to begin with. Cut faces that can be measured would have to come from the kernel |
| A880 | In pictures for agents a cut takes away the half that is nearer to the viewer. A cut that would show nothing is refused, and the answer says from where to where the model reaches | Agents would have to name the half |
| A881 | An instance that is called after its part, such as "Screw 3", is called after the new part, with the next free number. Every other name stays | Instances would be called after a part that they no longer show |
| A882 | All instances of a part can be exchanged in one step. Nothing moves by it. A joint that finds no shape, or several, keeps its old one, is flagged, and is named with the reason | Each instance would have to be exchanged by itself |
| A883 | When several shapes lie at the same place, the one with the same radius counts, then the one that is as large, to 1 %. If that leaves more than one, the joint is lost | More joints would have to be repaired by hand |
| A884 | An instance can also be repeated on all other instances of the part that holds it, such as screws on all four arms. And when equal holes serve something else, the places can be picked in the 3D view instead, only faces or only edges like the one that holds it now. Both are off at first | It would have to be repeated on each arm, and what is too much would have to be deleted |
| A885 | A place is taken when one of the same part hangs there or stands there, even if it is turned around its axis. Rounded corners are no places, and the two halves of a hole are one. At most 1,000 are added at once | Parts would stand inside one another, or free places would be left out |
| A886 | A callout shows the numbers of the hole step. A thread is written as `4× M6x1`, and if it ends in the part, the size of its hole and the depth stand below it: `⌀5 ↧10`. A countersink is `⌵ ⌀12.6 × 90°`, and a hole that goes through has no depth. A round edge that no hole step made, also one of a chamfer, shows its own diameter. The tool for callouts offers full circles only | The view would have to tell what it does not show |
| A887 | The holes of a step count together with their copies by patterns and moves. In a body that was split, a hole counts once. Holes of a body that was scaled later have another size and count by themselves | The number would not be the one that has to be drilled |
| A888 | A tolerance at a callout belongs to the diameter. A threaded hole takes none, because its class is part of the thread, as in `M6x1-6H`. A fit over 120 mm stands without its values | More places for tolerances in one callout |
| A889 | A new isometric view begins without hidden lines, and a view that is turned to isometric or back switches them off or on. A view that comes from another one takes over its lines. Smooth edges are thin, and only those that can be seen are drawn | It would have to be set for each view |
| A890 | A size with a tolerance has one decimal more than others. Two limits have the same number of decimals, and a 0 stands without a sign. The general tolerance has a cell beside the material, but only if there is one | Other digits in one place |
| A891 | A text hangs from its upper left corner, and a mark stands on its tip. An arrow ends on an edge, away from its corners, and a dot inside of a face. In the window one points at edges, agents can also point at faces. A note belongs to the view of its edge and moves along with it. Without an arrow it stands on the sheet, and where it covers what it points to, it has none | The window would have to offer faces, too |
| A892 | The roughness is always in micrometres, from 0.001 to 1,000, and sheets in inches say so. A mark stands upright. Within 2 mm of its edge it stands right on it, in the window by a second click on the edge, and otherwise it has an arrow | Marks would have to turn with their edge |
| A893 | Equal parts have one number, which points at the nearest of them. What cannot be seen is named, unless another view has its number. A number that was dragged stays, and the others make room. All numbers of a view come and go together. The circles stand in rows and columns around the view, clear of texts, other views, the title block and the parts list, and leave room for the name of the view. On a sheet that is too full they stand along its border and cover a view rather than a text | Each number would have to be placed or deleted by itself |
| A894 | The parts list belongs to the first view that shows an assembly. Its heading is at the bottom, so that it grows upwards. A board is one part. The sheet says how many lines are missing, as in "9 more parts do not fit here", and the window names them | The list would need a choice of its assembly |
| A895 | The numbers also stand in the bill of materials. They follow the order in which the parts were added, so a new part gets the next one | Numbers of their own would have to be saved in the project |
| A896 | A DXF file counts as its program shows it: what is hidden, frozen or on a page for printing is left out and counted. A unit other than mm, cm, m, mil, inch or foot counts as not named. A spline that names only points on its way is left out | Lines that nobody sees would be in the sketch |
| A897 | An arc that comes back to its beginning within 0.02 mm is a circle, and one with a radius above 100 m becomes lines. Places are rounded to a millionth of a millimetre | Rounded numbers of other programs would leave gaps |
| A898 | A cutting file shows a face as it looks from outside. Of a sketch it has all closed lines. A sketch is refused, with the reason, when its lines cross or touch each other, or when it is broken or switched off, because its lines may then have other sizes than its dimensions say. A 3MF file is as fine as an STL file | A part would come back as its mirror image or with a wrong size |
| A899 | What comes from a DXF file has no rules, so its points can be moved like those that were drawn. Ends that meet are one point, but nothing joins what the sketch has already | The whole drawing would hold together, and could only be moved as one |
| A900 | In the window the middle of the drawing goes to the click and sticks to points. A button puts it where the file has it, which is also what agents get who name no place | One would have to know where the file has its origin |
| A901 | Where walls follow the board, short edges and small arcs that vanish at their distance are left out. If the walls cannot follow an outline even so, the case is a box around the board, and the form says it | A board with small bevels or a narrow notch would get no case |
| A902 | At the upper end of the wall, 60 % of its thickness makes way for the lip of the lid. So the lip takes no room from the board | The gap around the board would have to be wider |
| A903 | On fewer than three posts a board also lies on a ledge, which reaches 1 mm under its edge and makes way for what stands there | The board could tip |
| A904 | An opening goes up to the lid if less than 2 mm of wall would be left above it, and also if the component stands out from the board into the wall | A thin strip would break off, or the board could not be put in |
| A905 | Openings are ticked at first for plugs, sockets and switches within 0.5 mm of the edge, known by their references (J, P, X, CN, CON, USB, S, SW, BTN), and for whatever stands in the wall. A hole gets no screw if a component is in the way of its post or of the lid, and the form names it | The user would have to tick or untick them |
| A906 | Middles are aligned half-way between the two outermost ones. Of several locked components the outermost gives the line. With a chosen gap the component on the left or on top stays, or the first locked one, and locked ones part a row | The first one that was selected would give the line |
| A907 | In a grid and on a circle a locked component keeps its slot in the order. Across and down can be given one by one. Without a centre the middle of the present places counts, without a radius the circle is as small as leaves 0.5 mm between the components. The first one keeps its direction, and the others turn by as much as they have gone round, counterclockwise unless told otherwise | More fields would have to be filled in |
| A908 | "Arrange" stands beside "Suggest places". Its forms stay open and work on what is selected at that moment. The note about a tool appears only when something was left out or should be looked at, and stays until it is closed. In narrow windows the toolbar's buttons get narrower before their names go | One more click after every tool, or a note after each |
| A909 | "Measure" catches only what can be seen, middles of lines too, and otherwise the grid. With Shift it takes the pointer's place exactly. Its key is Ctrl+Shift+M, as in KiCad | Clicks would have to be more exact |
| A910 | One net at a time lights up, by a button at each thing that has a net, with the key N or from the list of the figures. It is drawn in its own colours above everything else with its open connections, the rest goes three quarters into the background, and the view stays where it is. The figures tell why a board costs extra at JLCPCB, but no amounts, because those change | KiCad's key for it is the back-tick, which many keyboards do not have by itself |
| A911 | The tools for copper stand with the details of what they work on: a net, a copper area, tracks or a pad. Cleaning up the whole board stands in the router's panel. The forms stay open and work on what is selected at that moment | One more click, or a second menu in the toolbar |
| A912 | A stitching via stands where its whole ring lies in copper of the net on two layers, one of which is connected already. So pieces that nothing connected come back. The rows go around the middle of the area. What is too close to something, near a via or pin of the net, in one of its pads or would cut something off from another area is left out and counted by reason | Vias with half a ring at the border of an area |
| A913 | Vias along tracks stand on both sides, as close as the rules allow, and on an arc around the outside of a bend. Vias that are there already count on their side. A stretch of one distance without room counts as one place that was left out | Every place that was tried would be counted |
| A914 | Vias under a pad have 0.3 mm holes and are 0.5 mm wide, or more if the rules ask for it, in rows that turn with the pad. Of several pads with one number the largest one gets them. The answer says when the net has no copper area on another layer, because then the heat goes nowhere | The vias of the net's class, which are wider |
| A915 | Tracks and vias cannot be locked, so only copper without a net is left alone. A track with a loose end goes away or ends where something last needs it. Pieces become one only if they are equally wide and nothing else ends between them. Widening gives the first of several nets the room first. What would break a rule stays and is named. No track gets so wide that it cuts something off from a copper area | Tracks and vias would need a lock of their own |
| A916 | On boards with four layers or more, every net but ground is looked at for cuts in the ground. On two layers only the nets of classes that ask for it, as for USB and clocks | Nearly every track of a board with two layers would give a warning |
| A917 | A cut counts when what flows back has to go 5 mm or more around it, or when the ground ends in one piece and goes on in another. Gaps around vias and pads of the track's own net do not count. Each net gives one warning, at the longest way | Every row of holes would give one |
| A918 | What misses the tables by less than 2 % is wide enough, because they are no more exact than that. They end at 20 A and at 10 mm. The list of problems names what nobody has checked: nets beyond that, narrow places in copper areas, boards without any current, and cuts in the ground where nobody looks for them | An empty list would be taken for a proof |
| A919 | Vias work together when they join the same two pieces of copper within 5 mm of each other, and between two copper areas however far apart, because an area spreads the current | Each via between two areas would have to carry all of it |
| A920 | "Widen tracks" without a width gives each track the width that the current of its class asks for on its layer, rounded up to 0.01 mm. In the window the empty field says "For 5 A", and without a current it stands for 1 mm. What needs more than 10 mm is left out, with the advice to lay a copper area | Every width would have to be worked out by hand |
| A921 | Places lie along the four sides of a part and turn with it, in steps of 0.25 mm up to 1.5 mm from the middle, and 0.2 to 1.4 mm away. Above is best, then below, right and left. No name stands on its head | Names in corners or farther away |
| A922 | Names keep 0.2 mm from the edge of the board. The body of another part would hide a name, so none goes below it. Vias under the solder mask only count against a place | Fewer names would find a place, or some could not be read |
| A923 | A name that can be read stays, unless another part is nearer to it by more than 0.4 mm. Of those that move, the one with the fewest places chooses first | Names that somebody has put in order would jump |
| A924 | Hidden names stay hidden. Names of locked parts stay, and are listed if they are hard to read. Letters below 1 mm grow to it, with lines of 0.15 mm. A value counts as well when it is on the print | Names would appear or grow that nobody wants there |
| A925 | It is the last entry of the menu "Arrange", without a form. It moves the names of the selected parts, or of all. What finds no place is listed one by one | One more button in the toolbar |
| A926 | A component can stand for another one if it has the same footprint and each pad is on the net that stands for the other's. A net that only chosen components are on must have nothing else in the group either. A part with two pads that is wired the other way round is different, and is named. Of equal ones the same value comes first, then what stands where the group is or is joined to it by tracks, then what has no place yet, then the nearest. A part on nothing but nets that all groups share, such as a capacitor of the supply, is left alone if tracks join it with something else | Capacitors at the input could move to a channel |
| A927 | Repeated are the places of the components and of their names, tracks and vias that lead to no other component, wherever they lie, areas among the components, and vias between two areas there. What leads on to others is repeated as far as it lies among them, and only at pads without copper. Texts, drawings and mounting holes are not | More would have to be laid by hand, or taken away again |
| A928 | The component with the most pads stays where it is, unless somebody names another one. Other values are laid out as well, and named. A group is left out as a whole if there is no place to go by, if a locked component stands elsewhere, or if one would stick out of the board or be too close to something of others. Bodies that overlap are only named | Half a group would move |
| A929 | Copper that served only this group makes way, and what lies there just as it is wanted stays. So a later change of the first group can be repeated as well | Old and new copper would lie on each other |
| A930 | A group is given up after 10,000 tries, all of them after 100,000. Up to 10 that are not alike are named, each once, and components that every group has but nobody chose. In the window it is an entry of the menu "Arrange". All groups are ticked at first, and one whose component to go by has no place yet cannot be ticked | Nobody would know whether to wait on |
| A931 | Rows are read from top to bottom, each from left to right. What stands less than 5.08 mm lower than the first of a row belongs to it, and columns work likewise. A component with several units counts where the first of them is read, and those on no page come last. Names without a number stay. Of selected components only those get new numbers, and the numbers of all others are left out. The form shows old and new names first and says that printed names change as well | Numbers would jump between neighbours that stand nearly level |
| A932 | Copies get the first free numbers, in the order of the originals, with the same beginning. Value, footprint, fields, simulation model and the places of texts go along. In the window exactly what is selected is copied. An agent names components, and gets what is drawn only for them as well. Their pins stay on nets that have a name, which is written at the pin where the copied wires do not say it. Pieces of a net without a name that no longer hold together get a new one | Copies would hang in the air |
| A933 | A copy without a place goes to the nearest free room on its page, rather below or to the right than above or to the left, then to the first page with room, then to a new page of the same size. With a place it goes exactly there and is refused if it would connect with something. In the window it stays in the hand, and each click puts down another one, until Escape | A copy could join two nets that nobody wanted joined |
| A934 | The way to the board leads to the one that a pane shows already, or else the one that was open last, or else the first. It is offered only where the circuit has a board and the component belongs on it. A net lights up there with the whole board in view, and if nothing on the board belongs to it, that is said. Back in the circuit, all that a page shows of a net is selected, first on the open page. A component that is only on the board or stands on no page has no way | More questions before each jump |
| A935 | A plug has at least two pins, and its name begins with J, P, CN or CON, or its symbol comes from a library of connectors. The window offers only those. Agents may compare any two components and are told what does not look like a plug. A plug may be compared with itself, to see what happens when it goes in the wrong way round. Equal pin numbers meet, or in reverse counted from the other end among pins with the same letters, and pins that only hold the plug are left out. Names are compared without their page and without regard to capitals. Ground fits ground, whatever it is called. A net without a name of its own never counts as equal | A cable could look right because two nets happen to have the same automatic name |
| A936 | When a part is too large for one answer, agents see its largest sketches as numbers of points, curves and rules, and read one sketch in pages. Nobody else is concerned | An answer would be cut off, or cost the agent all of its memory |

## 10. Risks and rollout

| Risk | Likelihood | Impact | Mitigation | Test |
|---|---|---|---|---|
| A number changes a part that nobody looked at | medium | medium | The answer names every part that has changed. One undo takes all back | T-SESSION-111, T-TOOLS-101 |
| Window and program work out a formula differently | low | high | One list of cases that both have to pass. What counts is what the program says | T-FORMULA-01, T-PANEL-62 |
| A real thread or a long text makes a part slow | high | medium | Limits, switching the step off, drawings from triangles | T-WORKER-28, T-WORKER-29, T-WORKER-34 |
| The check of currents is taken for a proof | medium | high | Each finding says what it was compared with. What was not judged is named, and no text says "safe" | T-DRC-21, T-DRC-24 |
| A tool for boards breaks a rule that it did not know | medium | high | New pieces go through the same check as those that a user lays | T-BTOOL-05, T-BTOOL-08, T-BTOOL-14 |
| A wrong number in the table of screws | medium | medium | Two sources for each, and rules between the numbers | T-FASTEN-01 |
| A harmful DXF file | low | high | Limits for size, count and nesting. The reader runs without panic on broken files | T-FLATFILE-03 |
| Old projects change | low | high | New fields are left out when they are not used, compared byte for byte | T-DOC-44 |
| A cut picture shows a wrong filling | medium | low | Said in the window's text. Drawings have exact sections | T-RENDER-41 |

**Rollout:** nothing has to be converted. A project that uses something new cannot be opened by older versions, which say that they do not know the field. There is no published version yet, so this concerns only the owner's own builds.

## 11. Test plan

The [test spec](more-tools.tests.md) has 170 rows. Those that matter most:

- T-SEAM-111: one number changes a box, its lid and what lies in it, with the real kernel.
- T-SESSION-111: a number that breaks a step changes nothing at all.
- T-DOC-44: old projects stay the same byte for byte.
- T-WORKER-22: extrusions end at the face, wherever it moves.
- T-SEAM-112: a lid follows the box whose edges it took over.
- T-WORKER-29: a printed bolt fits its nut.
- T-WORKER-34: the view of 250 bodies within 5 s.
- T-DRC-21: the worked example for currents.
- T-BTOOL-14: a repeated channel breaks no rule.
- T-E2E-63: a case around a board, and nothing in it collides.
