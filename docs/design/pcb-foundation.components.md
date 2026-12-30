# allsmith: circuit boards, release 2 (components)

Design: [pcb-foundation.md](pcb-foundation.md) · Tests: [pcb-foundation.tests.md](pcb-foundation.tests.md)

For whoever works on a component: its card, the seams inside its subsystem, the key flows, and the defaults that the owner has accepted. For modified components only what release 2 adds to [release 1](cad-foundation.components.md).

**Words used everywhere**, in the window, the tools, the code and the files:

- **Part:** a 3D part. **Electronic part:** a symbol, a footprint, or both (D55).
- **Circuit:** the document. **Schematic:** its drawing, on one or more **pages**. **Board:** the document with the copper.
- **Component:** one thing in a circuit and on its board, such as R1. It uses a **symbol** and a **footprint**, both copies in the project.
- **Net:** all pins that are connected, known by its name (D41). **Open connection:** what a net still lacks on the board.
- **Track, via, area:** copper that was laid or filled. **Pad:** copper that belongs to a footprint.
- **Problem:** what a check has found. **Accepted:** one that the user has noted as fine (D53).
- **Scene:** what the renderer gets to draw, a **flat scene** for pages and boards.
- **View of the project:** one version of it that goes on answering while the project changes.

## Documents

### ElectronicsModel (new) · Pure
- **Interface:** `validate`, `apply(command)` → changed documents, INVALID_ARGS, NOT_FOUND, REFERENCE_TAKEN, LOCKED, IN_USE, LIMIT_REACHED; `read(text)` → document, CORRUPT_FILE; `write`.
- **Data:**
  - Circuit{pages, components, accepted problems}. Page{name, size, wires, labels, supply symbols, texts}. Component{reference, value, symbol, footprint, page and place of each unit with moved texts, net names at pins (D40), pins marked as unused, fitted or not, on the board, in the bill of materials and in the placement list or not (A176), further fields}.
  - Board{its circuit or none, outline (own or a sketch of a part), thickness, copper layers and how thick they are outside and inside (D122), rules with net classes and their nets (A181), openings in solder mask and paste (A178), placement of each component with lock and moved texts, footprints without a component and the nets of their pads, tracks, vias with the layers they join and those on which they have rings (A254), areas, texts, accepted violations, whether it is left out when several boards are exported at once (D127)}.
  - Symbol{pins with number, name, kind and place; graphics}. Footprint{pads, pads joined on purpose, graphics by layer, courtyard, height, 3D shape}. Both are the project's copies (A147). They are corrected by small edits, not replaced: one pin, the texts of a symbol, one pad, height or description of a footprint. Everything that uses the copy follows.
- Lengths are whole nanometres and y points up; tools and fields speak mm.
- Pure: no I/O.

### DocModel (modified) · Pure
- A project also lists circuits, boards, symbols and footprints; an instance in an assembly is a part or a board. Files get schema version 2, and version 1 is upgraded when read (A24).
- Every kind of document and command has to be handled wherever kinds are told apart, or the program does not compile.
- `choose_for_export` takes boards as well as parts (D127).
- Depends on: ElectronicsModel

### Seams inside Documents

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S29 | DocModel → ElectronicsModel | call | validate, apply, read, write | typed error, no change | T-SEAM-29 |

## Session

### ElectronicsBuilder (new) · Full
- **Interface:** `update(project, changes, sketches, previous)` → state of each circuit and board with the edits that follow from the change, or NETS_WOULD_JOIN(names), RULE_BROKEN(rule, item, measured, needed); `settle(state)` → copper areas and problems; `finerThan(state, least width on each layer)` as BoardChecker finds it.
- **State of a board:** fresh (nets, tracks, open connections) → settled (areas and problems too). A new change makes it fresh and drops a `settle` that still runs.
- **Invariants:** a state belongs to exactly one version of its documents; what a change does not touch is not worked out again; nothing is dropped because it broke (D14).
- **Failure behavior:** Pure: no I/O. An area that cannot be filled is empty and listed.
- **Concurrency:** `update` runs in the session's queue, `settle` on a second thread with data that no longer changes. **Security:** gets only validated documents within the limits of A159. **Observability:** duration of each step.
- Depends on: Netlister, CircuitChecker, BoardSync, CopperGeometry, CopperFiller, BoardChecker, SketchOutline

### Session (modified) · Full
- **New operations** (all errors leave the state unchanged):

| Operation | Errors |
|---|---|
| change, now also with names to resolve (a library part, pins to connect, a part description) | those of ElectronicsModel, ElectronicsBuilder and CircuitDrafter; BOARD_BUSY; NOT_ALLOWED for an agent that accepts a violation |
| previewTrack(board, start, pointer, width, layer) | NOT_FOUND; changes nothing |
| lift(board, items), which gives what the window shows while they move; moveOnBoard(items, how) | LOCKED with the reference, NOT_FOUND, INVALID_ARGS for pads, and for tracks and vias when the user moves them (A183, A221, A272), and for the name or value of a component that would change the side alone (A255) |
| arrange(board, components) | as change |
| scene(page, board or library part), problems(document), netOf(item) | NOT_FOUND |
| openKicad(folder), importPart(KiCad file with one symbol or footprint) | KICAD_UNREADABLE, KICAD_VERSION, LIMIT_REACHED |
| export, now also KiCad folder, factory package, files for JLCPCB, PDF; with files to make a board comes the copper to order, and for JLCPCB what is too fine in it (D123, D124) | BOARD_HAS_PROBLEMS with the list, FILE_EXISTS, PATH_OUTSIDE_PROJECT; INVALID_ARGS with the component whose turn for JLCPCB is no angle (A534) |
| exportAll, now also for boards; checkExports, asked before the user picks a folder. No folder is replaced when somebody else has written into one of them (A590) | those of export, with the name of what is refused and of what is written already; BOARD_HAS_PROBLEMS with every board that has errors (A592) |
| jlcpcbKinds(board), asked before that export: which parts JLCPCB could solder, by kind, and which of them it does (D125) | BOARD_HAS_PROBLEMS unless the user goes on all the same (A547), NO_OUTLINE, NOT_FOUND |
| reserve(board) with the agent's revision, release, for RoutingJobs | ROUTER_BUSY, STALE_REVISION |
| save, for an agent with its revision | STALE_REVISION, SAVE_FAILED, EXTERNAL_CHANGE_CONFLICT |
| recover, for an agent only to restore | NOT_ALLOWED, EXTERNAL_CHANGE_CONFLICT |
| drawingScene(drawing) | NOT_FOUND, KERNEL_* |

- **Invariants:** a circuit's change and what follows on its board are one undo step (D42); only the user accepts violations (D53); factory files always contain areas worked out for the exported state. An agent's repeated call is refused by its revision, as in release 1. The result of a routing job is the one exception: its board has been reserved since the start (A172).
- More than 7 operations is accepted: Session stays the one place that changes documents, and the components below do the work.
- **Reading:** everything that only asks goes through `view()`. A view is one version of the project and goes on answering from it while the project changes, so several answers fit together. A transaction has its own, with what it has changed so far.
- **Concurrency:** areas, checks and 3D shapes are worked out beside the queue; their result counts only if the board has not changed since. A long interference check is split into requests that each stay short (A179).
- **Failure behavior:** as in release 1. **Observability:** the log also names the document kind, never contents.
- Depends on: ElectronicsBuilder, CircuitDrafter, PartLibrary, KicadFormat, TrackTool, Placer, BoardSolid, FabricationWriter, FlatView

### Seams inside Session

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S30 | Session → ElectronicsBuilder | call | update, settle | refused or listed as a problem | T-SEAM-30 |

## Modeling

### AssemblySolver (modified) · Pure
- Joints can sit on a board's plate. Its edges and holes are named after the outline's lines and the footprints' holes, so references survive changes as they do on parts.

## Circuits

### Netlister (new) · Pure
- **Interface:** `nets(circuit, symbols)` → nets with name, pins and places, and the places where two names meet.
- Pure: no I/O.

### CircuitChecker (new) · Pure
- **Interface:** `check(circuit, nets)` → problems{kind, severity, items, place, accepted}.
- Pure: no I/O.

### CircuitDrafter (new) · Pure
- **Interface:** `place(components)`, `placeText(component, name or value)`, `connect(net, pins)`, `disconnect(pins)` → commands, or NOT_FOUND, AMBIGUOUS_PIN(numbers), INVALID_ARGS.
- Pure: no I/O.

## Boards

### CopperGeometry (new) · Pure
- **Interface:** `shapes(board)`, `near(place, radius)`, `distance(a, b)`, `groups(net)`, `openConnections(net)`. It finds out on which layers a via has a ring (A254), and all that check, fill, draw or write a board go by that. Works on whole numbers; polygons with `i_overlay`, search with `rstar` (MIT or Apache-2.0).
- Pure: no I/O.

### CopperFiller (new) · Pure
- **Interface:** `fill(area, layer)` → polygons.
- Pure: no I/O.
- Depends on: CopperGeometry

### BoardChecker (new) · Pure
- **Interface:** `check(state)` → problems; `checkNew(pieces, state)` → the first rule each piece breaks. The refusal of a change, the red preview and the list of problems all come from here.
- `finerThan(state, least width on each layer)` → how many tracks, gaps and areas are too fine for a manufacturer, and the 20 worst (A544). The board's own rules play no part in it.
- Components take each other's room when their courtyards overlap, or when pins or screws of one come out under the other (A279).
- Pure: no I/O.
- Depends on: CopperGeometry

### BoardSync (new) · Pure
- **Interface:** `follow(board, nets before, nets after)` → edits. A net is recognized by its pins, and copper follows the pads it touches.
- Pure: no I/O.
- Depends on: CopperGeometry

### TrackTool (new) · Pure
- **Interface:** `lay(state, start, pointer, width, layer, bend)` → pieces, where they end, what is too close. Without a start: where a track would begin.
- Pure: no I/O.
- Depends on: BoardChecker, CopperGeometry

### Placer (new) · Pure
- **Interface:** `suggest(state, circuit, components)` → placements, and the components without room.
- Pure: no I/O.

### BoardSolid (new) · Full
- **Interface:** `bodies(state)` → the plate and one body per component: its shape, or a box with the reason and whether its height is known; `loadNext()` → one more shape.
- **Data:** for each shape waiting, loaded or failed; nothing is stored in the document.
- **Invariants:** a stand-in always says that it is one; components stand where KiCad puts them.
- **Failure behavior:** a missing or unreadable shape, a crash or a timeout makes that component a box until the project is opened again. When the plate cannot be built, the board is marked as broken in its assembly.
- **Concurrency:** one shape at a time, and only while no edit waits for the kernel. **Security:** STEP bytes are untrusted, capped (A18) and read only in the worker. **Observability:** duration and outcome per shape.
- Depends on: KernelClient, ShapeRefs

### FabricationWriter (new) · Pure
- **Interface:** `package(state, circuit)` → one zip file as bytes (A156), in it a job file with what the pictures cannot say (A542); `jlcpcb(state, circuit)` → the three files for JLCPCB, the components without an order number (D121, A531 to A534), those that the user solders (D125), and the weight of copper to choose with the finest width it allows on each layer (A543); `jlcpcbKinds(state, circuit)` → the parts that JLCPCB could solder, by kind (A545). The first two refuse a board without an outline. All text is escaped for its format.
- Pure: no I/O.

### Seams inside Boards

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S35 | BoardSync → CopperGeometry | call | groups | none | T-SEAM-39 |
| S37 | CopperFiller → CopperGeometry | call | near, distance | none | T-SEAM-38 |
| S39 | BoardChecker → CopperGeometry | call | near, distance | none | T-SEAM-38 |
| S48 | TrackTool → BoardChecker | call | checkNew(pieces) | none | T-SEAM-40 |
| S71 | TrackTool → CopperGeometry | call | near, distance, area at a point | none | T-SEAM-40 |

## Routing

### Specctra (new) · Pure
- **Interface:** `write(state, nets)` → DSN bytes and a table of names; `read(ses, table)` → tracks and vias, ROUTER_BAD_RESULT. Components and nets get neutral names in the file, so no text of the user reaches the router. Copper without a net, such as texts and logos, is handed over as keep-out (F22).
- Pure: no I/O.

### RouterClient (new) · Full
- **Interface:** `round(file, last result, seconds, stop)` → result and number of open connections, ROUTER_UNAVAILABLE, ROUTER_FAILED(reason).
- **State:** idle → running → idle. A stop ends the process at once.
- **Invariants:** the router ends with the program that started it; its folder is removed after each round.
- **Failure behavior:** a round that is 10 s over its time is ended and counts as failed; nothing is tried twice. Folders that a crash left behind are removed at the next start.
- **Security:** fixed path next to the executable; new temporary folder for each job; no way to the network (F18); low priority and at most half of the cores (A143). **Concurrency:** one process. **Observability:** duration, passes and exit code; the router's own log only when it failed.
- Depends on: Freerouting

### RoutingJobs (new) · Full
- **Interface:** `start(board, nets, actor, revision)` → job, ROUTER_BUSY with the running job, NOTHING_TO_ROUTE, NO_OUTLINE, NOT_FOUND for an unknown net, STALE_REVISION; `wait(job, seconds)` and `report()` → state, rounds, open connections, components without a place; `stop(job)`; `stopForAgents()` when they are locked out (A173); `finish()` when the program ends or the user saves on leaving; `giveUp()` when the project is left without saving. A listener hears of each round and of the end.
- **State machine:**

| State | Goes to | When |
|---|---|---|
| running | running | a round ends |
| running | applying | stopped, nothing left to do, no more progress or time over (A141), or the router fails after a finished round |
| running | failed | the router fails in the first round |
| running | ended without a change | stopped in the first round, or given up by the user when leaving the project (A173) |
| applying | done | the session has taken the result over |
| applying | failed | the session refuses it |

- **Invariants:** the board stays reserved from start to end; the document changes once, at "applying", as one undo step; pieces that break a rule are never taken over (A142); the open connections reported at the end are allsmith's own count, after the areas are filled.
- **Failure behavior:** see the table; the reservation ends in every case. **Security:** passes on only what Specctra has read and BoardChecker has checked. **Concurrency:** one job per project; `stop` and `wait` may come from anywhere. **Observability:** open connections per round.
- Depends on: Session, Specctra, RouterClient, BoardChecker, CopperGeometry

### Seams inside Routing

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S57 | RoutingJobs → Specctra | call | write, read | ROUTER_BAD_RESULT | T-SEAM-42 |
| S58 | RoutingJobs → RouterClient | call | round(file, last result, seconds) | ROUTER_FAILED, last result kept | T-SEAM-42 |

## Library

### KicadFormat (new) · Pure
- **Interface:** `readProject(files)` → documents, what was left out, where schematic and board differ; `writeProject(circuit, board)` → files; `readSymbols`, `readFootprint`, `writeSymbol`, `writeFootprint`; KICAD_UNREADABLE(file, line), KICAD_VERSION(found).
- Own reader for S-expressions with limits for depth, length and number. It accepts only what it knows and reports the rest (D48). Of the layers of a board one by one, its "stackup", it keeps how thick the copper is, and it always writes a complete one (A541).
- Pure: no I/O.

### PartLibrary (new) · Full
- **Interface:** `search(text, kind, page)`, `item(kind, library, name)` → symbol or footprint, `shape(name)` → STEP bytes; for the own library `add(part, replace)`, its folder with the files that cannot be read, and `look_in(folders)`; NOT_FOUND, LIBRARY_UNAVAILABLE, FILE_EXISTS, SAVE_FAILED. Session refuses `add` with `replace` for agents with NOT_ALLOWED.
- **Data:** the shipped library: one file with an index and packed blocks of about 256 KB of text, made by `scripts/fetch-libraries.ps1` from a fixed KiCad release. The own library: a folder of KiCad files (A148). KiCad's folder of 3D shapes, read only.
- **Invariants:** the shipped library and KiCad's folder are never written; an agent adds to the own library but never replaces a part of it (D62).
- **Failure behavior:** shipped library missing or damaged → LIBRARY_UNAVAILABLE, everything else works; a bad file in the own library is skipped and listed.
- **Security:** names of 3D shapes are looked up inside KiCad's folder only; names of new files contain nothing that Windows forbids or treats specially. **Concurrency:** read by several threads, written by one. **Observability:** duration of searches and skipped files, not the search text.
- Depends on: KicadFormat

### PartMaker (new) · Pure
- **Interface:** `make(described part)` → symbol and footprint, or INVALID_ARGS naming the pin or pad.
- Pure: no I/O.
- Depends on: CopperGeometry

### Seams inside Library

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S44 | PartLibrary → KicadFormat | call | read or write a symbol or footprint | item skipped and listed | T-SEAM-31 |

## Rendering

### FlatView (new) · Pure
- **Interface:** `page(circuit, page)`, `board(state, layers)` → a scene in pieces, one per layer and kind, each with a mark of its content, so that only changed pieces are sent on; `pdf(circuit)`. The name and the value of a component have ids of their own (A255).
- Pure: no I/O.

### Renderer (modified) · Full
- Flat scenes with lines of a width, filled polygons, layers and picking by id. Bodies that share one mesh, and a colour for each face. A scene with an index out of range or a value that is no number is rejected.

## Geometry

### SketchOutline (new) · Pure
- **Interface:** `outline(sketch, positions)` → outline and cut-outs, or why there is none (open, several, crossing). KernelWorker uses it too, so a board and an extruded part never disagree. Most of this code is part of KernelWorker today. The check for crossings is new, because there OCCT finds them. Lines and loops become types of this crate, and the worker translates them for OCCT.
- Pure: no I/O.

### KernelWorker (modified) · Full
- New requests: read STEP with colours and return a prepared form; load a prepared form; interference between groups instead of all bodies. A prepared form from another version is refused, and the caller sends the STEP file instead.
- Depends on: SketchOutline

### OcctBridge (modified) · Compact
- New calls: STEP with colours, writing and reading a prepared shape. Each returns `Result`. **Failure behavior:** C++ exception → `Err(message)`.

### Seams inside Geometry

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S41 | KernelWorker → SketchOutline | call | outlines for extruding | step refused as today | T-SEAM-36 |

## Drawings

### DrawingEngine (modified) · Full
- A view of an assembly shows boards as plate and boxes (A140).

### DrawingExporter (modified) · Pure
- **New operation:** `to_scene(sheet)` → the page as a flat scene, from the same primitives as PDF and DXF, so all three show the same drawing (A270). Pure: no I/O.

## Storage

### ProjectStore (modified) · Full
- Folders `circuits/`, `boards/`, `symbols/`, `footprints/`; 3D shapes in `imports/`, their prepared forms in `.allsmith/shapes/`, which do not count as part of the project. Reading a KiCad folder; writing one with all files or none, together with a list of what was written (A224). `checkExportFolder` says beforehand whether a folder could be replaced (A590). A journal over 64 MB starts again with the current state, by writing a new file and renaming it.

## Agent

### AgentTools (modified) · Full
- **New tools:** search_library, get_library_item, define_electronic_part, edit_electronic_part, add_circuit, add_board, get_circuit, edit_circuit, get_board, edit_board, arrange_board, route_board, get_problems, import_kicad, render_sheet. Extended: export_file, edit_assembly, get_model, rename_item, delete_item.
- A tool that only reads is handed a view, and nothing to change the project with. All that one reply says comes from one view.
- `edit_circuit` and `edit_board` take a list of edits that apply together or not at all. Every reply to a change lists the new problems of the circuit and its board.
- `set_layers` in `edit_board` takes the copper outside and inside in mm, and `get_board` names it. With files to make a board, `export_file` says which copper to order, and for JLCPCB what is too fine in it (D122 to D124) and which parts the user solders (A549). `get_model` and `get_board` show which boards are left out when several are exported at once (A594).
- `edit_electronic_part` corrects the project's copy of a symbol or footprint, with its height. `get_topology` also names the holes and edges of a board, for joints. `import_kicad` takes a project or a single part.
- `route_board` starts a job and names it, or waits for or stops the one it is given. Long replies come in pages (A166). There is no tool to accept a violation, and refusals say so.
- **Around the project** (D61, D62): `Host` is the port to the program that runs the tools. `get_log` and `app_info` ask it, `show_in_app` and `render_app` lead and picture the window. `save_project` and `restore_project` go to the session. The tools that lead to another project (`list_projects`, `create_project`, `open_project`, `reload_project`, `close_project`) are `ProjectTools` on the port `ProjectDesk`, because they close the project whose tools the others are, and work without one as well. What a host does not have is refused as NOT_IN_APP. Scripts reach none of these.
- What comes from the log is shortened to what an agent may see: paths outside the project are taken out here, whatever the host hands over (A269).
- Depends on: RoutingJobs, PartLibrary, PartMaker, AppShell, McpServer

### McpServer (modified) · Compact
- Uses library and router when it hosts the session itself, and reads the two folders of A149 from the app's settings. **Failure behavior:** when its client goes away during a job, the last finished round is applied and saved before it ends (A145).
- Leaves the answers themselves to McpHandler, which was a part of it in release 1.
- As `Host` it offers the latest part of its own log, which it keeps in memory (A269). It has no window and stays with its one project (A277).
- Depends on: RoutingJobs, McpHandler

### McpHandler (new) · Compact
- **Interface:** `new(tools)`; answers the handshake or the question what the server can do, the list of tools with their schemas and hints, and calls of tools.
- **Failure behavior:** an error of a tool → a result marked as error with code, message and details; an unknown tool → protocol error; a tool that panics → INTERNAL, and the next call works. A call that is cancelled is passed on to the tool.
- **Security:** arguments are validated by AgentTools. No I/O of its own.
- Depends on: AgentTools

### AgentPort (new) · Full
- **Interface:** `open(number, key, limits, server)` → the open port with its number and address, TAKEN, RESERVED (Windows keeps the number for itself); dropping it closes the port and every connection. `Key::random`, `Key::parse`. `Limits`: connections, silence, size of a request (A262).
- **Data:** none. The key is handed in, and the caller keeps it.
- **Invariants:** it listens on 127.0.0.1 only. Nothing reaches the handler without the key, and the handler never sees the key.
- **Who gets in**, decided from the head of the request alone, in this order: a header `Origin`, or a `Host` other than `127.0.0.1` or `localhost` with the port → 403; a path other than `/mcp` → 404; no `Authorization: Bearer` with the key, or more than one → 401. The key is compared in constant time.
- **Failure behavior:** number taken → TAKEN, nothing is opened. A request over 32 MB → 413, one whose body does not arrive in time → 408, one that is not MCP → 400, each without an effect on others. When a connection cannot be accepted, it tries again. When a client hangs up or the port is closed, its running call is cancelled.
- **Concurrency:** requests run side by side; the queue is that of the session. At most 64 connections, others wait (A262).
- **Observability:** logs opening, closing and why a connection failed, never the key or a message.
- Knows neither tools nor projects, so it can be tested with any MCP server.

## Desktop

### AppShell (modified) · Compact
- Sends changed documents and changed pieces of a scene instead of the whole project; the event `job` carries progress; settings for the own library and KiCad's folder. The installer takes the router of an earlier version away before it brings its own (A256). **Failure behavior:** as in release 1.
- `agent_access` holds both ways in: the pipe of each open project and the one port of the app, with its key in a file of its own. A call from the port goes to the project that is open at that moment (A261). A port that cannot be opened is shown in the settings, and the pipe works without it. The switch and the number are separate commands, so that a number typed right before the switch is used is not lost.
- As `Host` it gives the tools its log, of which it keeps one earlier run (A269). As `ProjectDesk` it opens only what it has listed itself and compares the path of an agent as text, without touching it (A277); the window hears of a switch through the event `project-switched`. A question to the window goes out as the event `agent-asks` with a number, and the window answers with that number; a silent one is given up (A275). The picture of the window comes from the web view itself and is refused while the settings are open (A274).
- The window can be split into panes, each with a document of its own (D60). `workspace` keeps the active one and the others apart. What a pane that is only watched reads of tools and selection is always at rest, so that no view has to know about it.
- Depends on: RoutingJobs, PartLibrary, McpHandler, AgentPort

### CircuitUI (new) · Compact
- **Interface:** place, move, turn, mirror, delete, also the name or value of a component alone; wires, names, supply symbols, unused pins; pages; values and footprints; export as PDF. What a click is meant for is decided as in BoardUI (A257). The components of the circuit are listed in the left panel, what is selected stands in the right one (D59, A268).
- **Failure behavior:** a refused change leaves the page as the session reports it, with the reason; for NETS_WOULD_JOIN it asks which name stays.
- **Security:** names are shown as text, never as HTML.
- Depends on: AppShell, Renderer

### BoardUI (new) · Compact
- **Interface:** move, turn, flip, lock, and move the name or value of a component alone; tracks and vias; areas; outline, layers and how thick their copper is, rules, texts; router, suggested placement, export of factory files and of those for JLCPCB, with the list of the parts that it solders (D125, A545 to A548), both also for several boards at once (D127, A587 to A593), the copper to order, what is too fine for it (A540, A543, A544) and what to check on JLCPCB's page (A535). One folder with a group of files for each tool. The Renderer tells what is drawn at a place; what a click there is meant for is decided here, only for selecting (A257). Layers and components are listed in the left panel, what is selected stands in the right one (D59, A268).
- **Failure behavior:** as CircuitUI. While the router works, editing is off and Stop is shown.
- **Security:** input is validated again by ElectronicsModel; export paths come from the system's file dialog.
- Depends on: AppShell, Renderer

### LibraryUI (new) · Compact
- **Interface:** search with preview, place, table of pins and pads, own library, import of a KiCad part.
- **Failure behavior:** errors inline; without a preview the table still works.
- **Security:** texts from libraries are shown as text, never as HTML.
- Depends on: AppShell, Renderer

### PanelsUI (modified) · Compact
- A tab in the menu bar for each mode. The tree shows the documents of the open one, with symbols under the circuits and footprints under the boards (D59). One list shows the problems of the open circuit or board; a click leads to the place, and the user can accept one with a note. Assemblies take boards, and the interference list has a third part, "height unknown".
- Opening a KiCad project, from the menu and the start page, with the list of what was left out; saving as KiCad; the schematic as PDF; the two folders of A149 in the settings.
- The settings open the port for agents and show what an agent program has to be told (A258 to A263), and name the folder in which agents may create projects (A277).

### DrawingUI (modified) · Compact
- The left panel lists the views of the open drawing (D59). A click selects one, a view that cannot be drawn is marked with the reason (A268).

### ViewportUI (modified) · Compact
- A click on a component shows its reference and value. Stand-in boxes look different from real shapes.

### Seams inside Desktop

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S65 | CircuitUI → AppShell | Tauri IPC | change, scene, problems | page as the session reports it | T-SEAM-47 |
| S67 | BoardUI → AppShell | Tauri IPC | change, preview, scene, job | board as the session reports it | T-SEAM-48 |
| S69 | LibraryUI → AppShell | Tauri IPC | search, item, add | error shown inline | T-SEAM-46 |

## Key flows

An agent changes a circuit that already has a board:

```mermaid
sequenceDiagram
  participant A as Agent
  participant S as Session
  participant D as CircuitDrafter
  participant B as ElectronicsBuilder
  A->>S: connect U1.3 and R1.1 to SDA (revision 40)
  S->>D: names to edits
  alt pin unknown, or its name is shared by several pins
    D-->>A: NOT_FOUND or AMBIGUOUS_PIN, nothing changed
  else drafted
    S->>B: update
    alt two named nets would become one
      B-->>A: NETS_WOULD_JOIN, nothing changed
    else ok
      B-->>S: circuit and board edits as one change
      S->>B: settle (areas, check)
      S-->>A: revision 41, problems of circuit and board
    end
  end
```

The router works on a board:

```mermaid
sequenceDiagram
  participant U as User or agent
  participant J as RoutingJobs
  participant S as Session
  participant R as RouterClient
  U->>J: start(board)
  J->>S: reserve(board)
  loop rounds
    J->>R: round(file, last result)
    R-->>J: result, open connections
    J-->>U: progress
  end
  alt stopped, finished, or failed after a finished round
    J->>S: apply the last result without pieces that break a rule
    S-->>U: one undo step, connections still open
  else failed in the first round
    J-->>U: ROUTER_FAILED, nothing changed
  end
  J->>S: release(board)
```

## Accepted defaults

The owner confirmed A115 to A170 on 2026-12-23, A171 to A252 on 2026-12-25, A253 to A257 on 2026-12-26 and A258 to A278 on 2026-12-27. A171 to A186 come from an independent review after the first confirmation, whose other findings are corrected in place. The rest came with building: KiCad's projects (A187 to A199), schematics and checks (A200 to A209), agents and window (A210 to A213, A219), boards in cases (A214 to A218, A227 to A231, A250), tracks, rules and areas (A220 to A223, A240, A242), saving as KiCad (A224 to A226, A252), drawing schematics (A232 to A236, A239), nets (A237, A238), placement (A241, A251), the router program (A243), own parts (A244 to A246, A248), the tools for tracks and drawings (A247, A249), the gaps that were left after building (A253 to A257), the address for agents (A258 to A263), tabs, panes and lists (A264 to A268), what agents see and control (A269 to A278).

| ID | Default |
|---|---|
| A115 | A project holds any number of circuits and boards; a circuit has at most one board. Deleting a circuit deletes its board in the same undo step, and assemblies that use the board are marked |
| A116 | Wires connect as in KiCad: an end on a pin or anywhere on another wire connects, a mere crossing does not. Symbols and wires lie on KiCad's 1.27 mm grid |
| A117 | References such as R1 are unique in a circuit, whether written large or small. A new component gets the first free number of its kind; one that is taken is refused |
| A118 | A net has one name. A change that would join two named nets is refused unless it says which name stays; the window asks for it |
| A119 | A net without a name gets KiCad's name after its first pin, such as `Net-(U1-PB0)` |
| A120 | Wires at the pins of a moved symbol follow at right angles. Deleting a symbol removes the short name wires at its pins; drawn wires stay |
| A121 | Hidden supply pins belong to the net of their name, as in KiCad |
| A122 | Both checks use KiCad's checks, pin table and severities, as far as they concern what allsmith knows. A supply net needs a power output or KiCad's mark PWR_FLAG. One check is added: once the circuit has a board, a component without a footprint, or with a pin that has no pad, is an error |
| A123 | Pages are A4 landscape at first. When a new symbol finds no room, a page is added |
| A124 | An agent names a pin by its number, or by its name if only one pin has it. Otherwise the refusal lists the numbers |
| A125 | New boards have 2 or 4 copper layers, and new vias go through all of them. KiCad boards with up to 32 layers and with buried vias open, too, but speed is promised only for D39's size |
| A126 | Curves are worked with as straight pieces that deviate by at most 5 µm, KiCad's value. A distance that is short by less than 1 µm is no mistake |
| A127 | Curved tracks of KiCad boards become short straight pieces. Teardrops are left out and listed |
| A128 | The sketch of a board's outline has exactly one closed outline; closed loops in it are cut-outs. While that is not so, the board has no outline and says why, and everything on it stays |
| A129 | Components without a place lie beside the board until they get one. When a component is moved, its tracks stay where they are. A locked component is moved by nobody before it is unlocked, which user and agents can do |
| A130 | Rules start with KiCad's values in mm: tracks 0.2, distance 0.2, vias 0.6 with a 0.3 hole, copper to edge 0.5, copper to hole 0.25, hole to hole 0.25, smallest hole 0.3, ring 0.1. The narrowest track is 0.1; KiCad sets no limit there. Boards are 1.6 mm thick. Where two net classes meet, the larger distance counts |
| A131 | Errors in the check of the board and of its schematic block the factory files. Open connections and components without a place are errors. Warnings block nothing |
| A132 | An accepted violation is known by its kind and the items at it. When one of them moves or changes, it counts again |
| A133 | Copper areas follow KiCad's defaults: four spokes to a pad, vias joined fully, pieces without a connection removed, the higher priority wins. Hatched areas from KiCad become solid and are listed. An area that cannot be filled is empty and listed as a problem |
| A134 | The window shows a user's change at once. Copper areas and check follow within a second and are marked as outdated until then. Agents' replies and exports wait for them, a script only at its end |
| A135 | What D43 says about distances holds for every rule that a new track or via can break: width, ring, hole, edge, keep-out area |
| A136 | The suggested placement gives the same result for the same board and takes at most 10 seconds. New components go on the front, placed ones keep their side. What finds no room stays beside the board and is named; without an outline the components form one compact block |
| A137 | A height is entered for a footprint and holds for all components with it. The box covers the body that KiCad draws on its F.Fab layer, otherwise the courtyard, otherwise the pads; without a height it is 1 mm high. A 3D shape that cannot be read also gives a box, until the project is opened again. Since B94 a simple body stands in its place, as high as usual for its kind ([D134](part-shapes.md)) |
| A138 | 3D shapes of used components are copied into the project like imported STEP files, so it looks the same on a computer without KiCad. A form that loads faster lies in the project's private folder and can be deleted |
| A139 | The interference check compares a board with everything around it, but not its components with each other. The 3D plate has holes for pins and mounting, and shows no vias and tracks. Since [boards in 3D](board-3d-view.md) (D101) it shows tracks, pads and printing, and still has no holes for vias |
| A140 | The bill of materials of a device lists a board as one row. Drawings show a board as a plate with boxes |
| A141 | The router works in rounds of 20 seconds, each going on from the last. Stopping keeps everything up to the last finished round. It ends by itself when nothing is left to do, after three rounds in a row without progress, or after 10 minutes. Vias that it tried and did not need can still be there then. They stay, the board check lists them as warnings, and the user or an agent deletes them. A round that runs 10 seconds over is ended and counts as failed. If allsmith itself crashes, the job's result is lost, but no other work |
| A142 | Tracks from the router that break a rule are left out, and their connections stay open |
| A143 | The router runs with low priority on at most half of the processor cores |
| A144 | The router gets no way to the network and writes only into a temporary folder, which is removed afterwards |
| A145 | One routing job runs at a time per project. Besides board and schematic (D45), whatever else would alter the board is refused meanwhile: a change to its outline sketch, or an undo that reaches it. Closing the window asks as for unsaved work. When the client of a headless server goes away, the last finished round is kept and saved |
| A146 | An agent's call to the router returns after at most 45 seconds with the state. The router goes on, and the next call waits again |
| A147 | Used symbols and footprints are copied into the project and do not change with the library. A copy in use cannot be deleted; an unused one stays until it is deleted |
| A148 | The own library is the folder `allsmith\library` in the user's documents, unless another is chosen. Adding writes a new file and replaces one only when asked. Files that cannot be read are skipped and listed |
| A149 | A2 becomes wider: a headless server also reads the shipped library, the own library and KiCad's folder of 3D shapes, where the app's settings say they are. It still writes only inside the project |
| A150 | KiCad's folder is found where its installer puts it, the newest version first, or set in the settings |
| A151 | Files of KiCad 8, 9 and 10 can be opened; saving writes files for KiCad 10. Others are refused, naming the version they have |
| A152 | Opening a KiCad project adds its circuit, board and parts to the open project; on the start page it makes a new project first. A board without a schematic opens, too: its components then belong to the board alone |
| A153 | When several KiCad sheets use the same local name for different nets, the page's name is put in front. When one net has several names, KiCad's order decides. Buses are resolved into their nets |
| A154 | Saving as KiCad writes a new folder with project, schematic, board and parts |
| A155 | Where a KiCad board differs from its schematic, connections come from the schematic and footprints from the board, and every difference is listed |
| A156 | The factory package is one zip file: Gerber X2 for every layer, drill files for plated and other holes, placement list and bill of materials with KiCad's columns. Components marked as not fitted are missing in the last two |
| A157 | Text in CSV files that a spreadsheet would run as a formula gets an apostrophe in front |
| A158 | Schematics can be exported as PDF, one sheet for each page (R29) |
| A159 | Limits for each circuit or board: 5,000 components, 200 pages, 100,000 track pieces, 20,000 vias, 2,000 areas, everything within 1 m of the origin |
| A160 | All undo steps are kept (A5). 1,000 of them on a board of D39's size need less than 500 MB of memory |
| A161 | A journal over 64 MB starts again with the current state, so it no longer fills up. When that state alone is large, it starts again at twice its size |
| A162 | The release gets the number 0.2.0. A project it has saved cannot be opened by 0.1.0 (A24) |
| A163 | The non-goals in section 1 of the [design](pcb-foundation.md) |
| A164 | Text on pages and boards uses KiCad's stroke font. Text in other fonts is changed to it and listed; a character it lacks appears as a box |
| A165 | Lengths on boards can be typed in mm, mil or inches and are shown in the project's unit |
| A166 | Replies to agents stay below 25,000 tokens; longer lists come in pages |
| A167 | A part described by an agent gets a box as symbol, with inputs left, outputs right, supply on top and ground below, and a footprint with a courtyard 0.25 mm around body and pads. A list that contradicts itself is refused, naming the pin |
| A168 | A reference between documents that leads nowhere, for example after files were merged by hand, is kept and listed as a problem |
| A169 | The numbers in Q6 to Q9 and in P5 to P7, and 0.2 seconds for a library search |
| A170 | The grid on boards is 0.1 mm at first and can be changed. A track ends exactly on a pad, via or track of its net that lies under the pointer, also off the grid |
| A171 | Saving as KiCad replaces a folder only when asked, and only when allsmith wrote every KiCad file in it. A folder with files from KiCad itself is always refused, so an original is never overwritten |
| A172 | Starting the router carries the agent's revision and is checked like any change. From then on the reservation of board and schematic takes the place of that check, so other edits do not make the result stale. `route_board` names the job; waiting and stopping use that name, and the result can be read until the next job starts |
| A173 | A running job counts as unsaved work whenever a project is left: closing the window, opening another project, reloading. When the call or connection of an attached agent ends, the job goes on. Switching agent access off works like Stop |
| A174 | A symbol or footprint counts as already copied into the project only when its content is the same. Another content under the same name becomes a second copy with a number |
| A175 | The router works on whole nets: all with open connections, or the chosen ones. A net with a copper area is handed over as a plane on that layer, as KiCad does. Components without a place are left out and named |
| A176 | A component also says whether it belongs on the board, in the bill of materials and in the placement list, and a footprint which of its pads are joined on purpose. Violations that were accepted in KiCad are listed when a project is opened, but not taken over: the user accepts them again (D53) |
| A177 | When a KiCad board is read, ends of its edge up to 0.01 mm apart are joined. Edge lines inside a footprint belong to the board's outline, on new boards too |
| A178 | On new boards the openings in solder mask and solder paste have the pad's size, and vias are covered by solder mask, as in KiCad. The board and each pad can set other margins. Further fields of the components become columns of the bill of materials |
| A179 | The interference check runs in portions, so that no request comes near the kernel's 30 seconds. An edit waits at most for the portion or the one 3D shape that is being worked on |
| A180 | An interference check and an export to STEP or STL wait up to 45 seconds for 3D shapes that are still loading, then go on with boxes and name those components. STEP and STL contain the plate, the shapes and the boxes whose height is known; the others are left out and named |
| A181 | The board keeps the net class for each net by name, and it goes along when the net is renamed. KiCad's name patterns become the nets they match when a project is opened |
| A182 | In a KiCad schematic, a single straight wire from a pin to a name is read as a name at the pin (D40) and keeps its length |
| A183 | Changing a name at one pin or wire changes only that one; renaming a net is an action of its own. Making a laid track or via wider counts as laying it (D43). Laid tracks and vias are not dragged, but deleted and laid again. While a component is dragged, it and its connection lines follow as a picture, everything else at the drop |
| A184 | 3D shapes show the colours of their STEP file |
| A185 | A single KiCad file with a symbol or a footprint can be taken into the project, by an agent only from inside the project folder. In a described part, one number can stand on several pads, and those may lie on top of each other |
| A186 | Agents may also export factory files as .zip and KiCad projects as a new folder. This widens A62 |
| A187 | Pages may be up to 2 m wide and high, because KiCad's A0 has 1,189 mm. Boards keep the 1 m of A159 |
| A188 | An opened KiCad board gets its origin where KiCad puts that of the factory files, if one is set there, otherwise at the lower left corner of its edge |
| A189 | A footprint on a KiCad board belongs to the component it names by KiCad's id, otherwise to the one with its reference. Every other footprint belongs to the board alone and is listed, unless KiCad marks it as existing only on the board |
| A190 | An opened schematic stays on the 1.27 mm grid: a page's lower edge is taken at the last grid line of KiCad's page, and saving as KiCad turns that around. Schematics from the preview of KiCad 8 (format 20230819) are read too, because one of KiCad's own demo projects has one |
| A191 | Several numbers that KiCad writes for one pin, such as `[1,15,38]`, become several pins at the same place, which are drawn as one |
| A192 | A click on a page or board chooses what lies on top under the pointer and is at least 24 pixels wide, then the nearest thin line within 4 pixels, then larger things below |
| A193 | A text on a layer of the back reads right from the back. Texts of a footprint never stand on their head, as in KiCad |
| A194 | A net of KiCad's top sheet loses the slash in front of its name, unless another net already has the name without it |
| A195 | On an opened KiCad board, a filled zone on a layer without copper becomes a filled drawing, a track's own opening in the solder mask a drawing on that mask, a via with several sizes gets the largest, and copper islands below a chosen size count as always removed. Each of these is listed |
| A196 | An area that is connected to nothing at all stays filled, as in KiCad, so that a new area can be seen. Otherwise its pieces without a connection are removed |
| A197 | A KiCad file that goes on after its last closing bracket is refused with the line, because everything after it would be lost. Boards from the previews of KiCad 9 (format 20231007) are refused as well. What only goes beyond allsmith's own limits costs just that item, which is listed; a text of more than 1,000 characters costs its whole footprint |
| A198 | In an opened schematic, wires that lie on each other are connected, as in KiCad's editor. A net with several names keeps one of them by KiCad's rules, and the others are listed. If it has different global names on different pages, the first page wins. A hidden supply pin that meets another supply through a sheet joins both nets and is listed (A121). With several top-level sheets, pages and nets whose names clash get the name of their top-level sheet in front |
| A199 | On an opened KiCad board, pads without a number keep a net only if all of them in the footprint share it, and copper areas inside a footprint become areas of the board. Both are listed. Only 3D shapes from KiCad's own folder are taken; hidden ones and those from elsewhere are listed |
| A200 | A pin number that a symbol shows in several places, and that is wired to different nets there, belongs to the first of them and is an error |
| A201 | When an agent connects a pin, the net's name is put at the end of a short straight wire. If the usual 2.54 mm would touch something, other lengths are tried, and if none fits, it is refused. So are pins that must stay unconnected. Disconnecting takes back only such names: a pin held by a drawn wire, a supply symbol or another pin is refused with the reason |
| A202 | Giving a net the name of another one needs the explicit wish to join both. A net whose name comes from hidden supply pins cannot be renamed. When a net is split, the new part starts with the net class of the old one, and footprints without a component go along with the copper they touch |
| A203 | Deleting a page also deletes its components, unless a further unit of the component stands on another page. The only page of a schematic cannot be deleted |
| A204 | The checks list a mistake once: an open pin is not also "not driven", and two items that are too close in several places are listed where it is worst. At most 500 of a kind are listed, and the last entry says how many more there are |
| A205 | Which findings are only warnings follows KiCad; an area that stays empty is one, too. A component sticks out of the board only when copper of its pads does, so a connector's body may reach over the edge. Drawings on KiCad's layer Margin are only drawn, and print over pads and thin bridges of solder mask are not checked |
| A206 | Agents can neither accept a violation nor take one back, nor bring accepted ones along with a new schematic or board. A refused export names the first 20 violations and their number. A board without an outline gives no factory files, whatever was accepted |
| A207 | Only a change that lays a track or via is refused for breaking a rule (D43). A track that only gets another net's name because the schematic changed is not laid. Opening, undoing and bringing in a KiCad project are never refused for that reason, and names that already met at one net in an opened project may go on meeting |
| A208 | An outline, area or keep-out whose line crosses itself more than 1,000 times is refused as too tangled to work out its inside. With [A538](board-3d-view.md#8-assumptions) that also holds for a filled line with two open ends |
| A209 | In the factory files, components that are not fitted keep their pads and print, as in KiCad, and are only missing in the placement list. An unplated hole keeps a ring of copper when its pad is wider than the hole |
| A210 | For an agent, a copper area without an outline of its own covers the rectangle around the whole board. A new net class starts with the values of `Default`, and a net that is given to a class leaves its former one. New texts lie on the front print and are 1 mm high |
| A211 | A reply to an agent's change names up to 10 new problems and counts them all; the whole list is a question of its own. Pictures of a board for agents wait until its copper areas are current |
| A212 | The window shows the first 50 problems of each rule and a button for the rest, and accepted ones in a closed section. That areas and checks are being updated is only said after 0.3 seconds. When the factory files are kept back, the window offers to show the problems, to export anyway or to cancel |
| A213 | Opening a KiCad project from the start page asks first for the folder of the new allsmith project, then for KiCad's file. The list of what was left out or did not fit appears only when there is something in it, and the schematic is shown first |
| A214 | A sketch that a board follows has the board's coordinates and may reach 1 m from its origin. Choosing a sketch that gives no outline is refused. One that stops giving it later leaves the board without an outline, with the reason in the list of problems, and everything on the board stays (A128) |
| A215 | A joint finds the side of a board by its place: a side stays the same while it does not move, also when it is drawn in other pieces. Sides and holes that belong to a footprint move with it. A side or hole that was changed counts as gone, and its joints are marked |
| A216 | The plate of a board begins at z = 0 and is as thick as the board. Components stand 0.05 mm off its surface, as in KiCad's STEP export. Components that are not fitted or have no place yet get no body. A footprint without a 3D shape gets a box only when it is in the bill of materials or the placement list or has a height, so mounting holes and logos get none |
| A217 | When one of several 3D shapes of a component is missing, the whole component is a box. A hole that touches the board's edge, a cut-out or another hole is left out of the 3D plate and counted |
| A218 | Deleting a board or its schematic leaves its places in assemblies, marked as missing, as with a deleted part. An instance without a name of its own takes the board's name |
| A219 | A search in the library finds the parts in which every word occurs, in the name, the description or the keywords. A name that fits exactly comes first, then names that begin like the search, then the others: the more of the words their name has, the earlier. A whole word counts more than the beginning of one, and that more than a part inside one, so `resistor 0603` finds `R_0603_1608Metric` first |
| A220 | A hand-drawn track belongs to the net of what it begins at: a pad, via, track, copper area or drawing. If it begins at nothing, it gets the net of what it ends at. Things on the chosen layer come first, then those on the other layers that are shown. A new via goes through the whole board. What only breaks a rule that counts as a warning, such as two holes too near to each other, is refused as well |
| A221 | Several things on a board that are moved, turned or flipped together keep their places to each other: they turn around the middle of them, one thing alone around its own place. If one of them is locked, none of them moves, and the locked one is named |
| A222 | The rules of a board also hold how many spokes must at least join a pad to its copper area: 2 at first, KiCad's value. A pad that fewer of them reach is listed as a problem. Tracks and vias that lead from the pad into the area count too, on whatever layer they lie, as in KiCad |
| A223 | Curved tracks from KiCad are split into pieces that stay within 0.9 µm of the curve, closer than other curves (A126). A track that just keeps its distance in KiCad would otherwise count as too near here |
| A224 | A folder saved as KiCad also holds `allsmith-export.json`, which names its files and their content. The folder can be replaced (A171) as long as everything in it is as that list says, so not once KiCad has opened it and written files of its own. An empty folder counts as new |
| A225 | A project saved for KiCad has its further schematic pages as sheets inside the first page. Every symbol and footprint goes into the project's own KiCad library; where it was copied from stays in its keywords as `copied from Device:R`, and is taken from there when the project is opened here again. The files name `allsmith` as the program that wrote them. What no file or net of KiCad can be called gets another name there: brackets and signs that Windows forbids are replaced, and a number keeps two of them apart. Everything that KiCad has no place for is listed after saving, such as changed names, references without a number at the end and accepted problems |
| A226 | KiCad's schematics count in steps of 100 nm. Things on a finer grid move by up to 50 nm when saved as KiCad, and are listed |
| A227 | What only the project knows about a footprint, its height (A137) and its copies of the 3D shapes (A138), does not make it another footprint: adding the same one from the library again takes the project's copy. A height that is entered holds for all components with that footprint and is one undo step |
| A228 | In an interference check, components without a 3D shape and without a height are not compared but listed by their reference, and so are boards without a usable outline. A change waits at most 5 s for such a check, which then goes on. Drawings and pictures of assemblies for agents wait up to 45 s for 3D shapes, like exports (A180) |
| A229 | A board has faces and edges to join to only while it stands in an assembly. A joint keeps to its hole or side while the component, hole or sketch line it belongs to exists. A side of an outline that was drawn on the board or came from KiCad loses its name when it changes; the joint is marked then. A sketch line that is drawn anew is another line |
| A230 | Boards are shown with a green plate, blue-grey boxes for components of known height and orange boxes for those of unknown height. In STEP and STL files a component is called `<board>/<reference>`. Since B94 the boxes are simple bodies in the colours of parts ([D134](part-shapes.md)) |
| A231 | A 3D shape from a STEP file is refused with a scale outside 0.000001 to 1,000,000 or with more than 10,000 solids. Other files that it names are never opened, only counted. Slightly invalid solids are repaired. Faces that cannot be shown are still compared. A shape that takes longer than 30 s to read is a box until the project is opened again |
| A232 | Selecting on a schematic: a rectangle replaces the selection, and also takes what it only touches when drawn to the left. Clicking a pin selects its component. One thing turns around its own place, several around the grid point nearest their middle. A drop where nothing changed is no undo step, and nothing can be moved while a change is still under way |
| A233 | Drawing wires: a wire bends horizontally first, `/` turns that around and stays chosen, Enter ends it at the pointer, a second click on its start abandons it. Names and supply symbols go to the pin or wire under the pointer, also off the grid. Another page keeps the new thing in the hand but drops a wire that was begun |
| A234 | When a wire would join two named nets, the window asks which name stays, and Cancel is chosen first. Marks such as PWR_FLAG are not offered as names |
| A235 | A new circuit is called "Circuit N" and has one page of 297 x 210 mm. A new page is as large as the last one and opens at once. Deleting a page asks only when components stand on it, and says how many stand on no other page |
| A236 | Pages and boards show at most 50 selected things in the details, and the first 100 pins of a component with a button for the rest. Every dialog gives the focus back when it closes |
| A237 | A pin that is drawn in several places is one pad. When these places lie on different nets, the pad gets the first, and each further one is an error |
| A238 | When a net is split, each group of copper goes to the net of most of its pads. Copper without a pad stays with the part that keeps the name. A new part gets the net class of the old net |
| A239 | A single symbol in the library is shown with `U?` and a footprint with `REF**`, as in KiCad. Pad numbers are white and lie above all layers |
| A240 | Copper areas stay out of the whole box around a text, and the spokes of a pad end at its hole, as in KiCad. The corners of that box are rounded by the distance |
| A241 | A suggested placement puts a component near those it is drawn next to on the page, such as a capacitor beside its chip |
| A242 | A distance or width that a rule, a net class, a pad or a copper area asks for is at most 100 mm |
| A243 | The router ships as Freerouting's Java archive with a cut-down OpenJDK (GPL-2 with Classpath exception), not as its ready-made program, whose terms do not fit GPL-3 (F14). `scripts/fetch-router.ps1` builds both parts from fixed versions. That takes about 27 MB of the installer instead of 17 MB, and each round starts about 2 s later. It runs with the priority "below normal". Java does not start from a folder whose path has characters outside the system's code page, such as `Łukasz` on a Western Windows; the user is then asked to move allsmith |
| A244 | In the folder of the own library, parts that were added lie in `Own.kicad_symdir` and `Own.pretty`, one file each, so KiCad can use the folder, too. Libraries that the user puts there are found as well. One that is called like a shipped library is skipped and listed, so that a name never means two parts |
| A245 | A part that was described or taken from a file is called `Own:` and its name, in the project as well as in the own library. A KiCad file with several symbols gives all of them in one step, at most 100. A name that the project has already is refused |
| A246 | In a described part, pins and pads belong together by their numbers, and each pin needs a pad. Pins that are neither input, output nor supply stand on the shorter side. The outline of the body is printed where no pad is in the way, with a dot at the first pin. A hole as large as its pad has no copper and belongs to no pin |
| A247 | While a track is drawn, V and the keys for layers put a via where it changes sides. Backspace takes back the last pieces only when they are the user's latest step, otherwise it says so. A width that is typed stays for this board until the project is closed. What a rule forbids is bright red with a white cross |
| A248 | A symbol that is added to the own library takes the footprint that it proposes along, if that is an own part which the library lacks. The library notices by itself when files in its folder change, and reads at most 5,000 of them. A server without a window learns at its start which folders the user has chosen |
| A249 | A new text, drawing or footprint without a component goes on the layer on top. When that is the edge, or none is, it goes on the front print. Texts stand centred at the pointer, 1 mm high with a 0.15 mm pen, and on the back they are read from behind. New footprints have no reference and no value until someone types them. By hand, copper can only get a net that the board has, and pads only at footprints without a component |
| A250 | A height typed at a component in an assembly belongs to its footprint, so the field says how many components it changes, in all circuits and also those without a component. A height of 0 means that nothing stands there, so the component gets no box and is not listed. A selected component is let go when it loses its place or is no longer fitted. "Stop following and keep the edge" turns the edge from a sketch into the board's own shapes. An edge drawn in place of one from a sketch keeps its cut-outs. An export names what is missing in the file, such as components without a known height |
| A251 | "Suggest places" places all components without a place when none is selected, otherwise the selected ones, also those that have a place already. What finds no better room stays where it was. Its note offers Undo until something else changes. While the router works, things can still be selected and looked at, but board, schematic and edge are read only and say why. Its result is told until the user closes it, also when an agent started it. A failed router also warns when another document is open |
| A252 | "Save as KiCad project" saves a circuit together with its board, whichever of the two is open, also when the board check finds errors. When a folder is refused, the question stays open until another one is taken or the user cancels. What KiCad has no place for is listed afterwards. The settings show the folder of the own library and that of KiCad's 3D shapes, and each can be set back to the usual one. A symbol or footprint that nothing in the project uses can be deleted |
| A253 | A copper area whose outline crosses itself is filled as in KiCad: a part that the outline goes around the other way round than the larger part stays empty, and the window says so. A cut-out counts once, so where the outline goes around twice, it changes nothing. A208 stays |
| A254 | A via has a ring on every layer that it goes through, or only where something is joined to it, or there and on its first and last layer. Something is joined where a track, via or pad of its net reaches its hole, and where the area that goes first at its hole is of its net, as in KiCad. Where it has no ring, distances are measured from its hole. New vias have all rings, vias of a KiCad board keep their setting, and it can be changed in their details. KiCad's "start and end only" counts as the last kind, and pads always have all rings; both are listed when a board is opened |
| A255 | The name and the value of a component are things to point at by themselves. Alone they can be moved and turned, also those of a locked component, and from then on they keep that place to their component. Delete hides them. The details of the component show them again. Their own details put them back to the place that the symbol or footprint has for them, and change what they say, on a board only for a footprint without a component. A rectangle selects components, not their texts. A text changes the side of the board only with its component, and as long as that lies beside the board, both are one thing |
| A256 | The installer removes the router of an earlier version as a whole before it brings its own. It does so only in a folder that holds a router of allsmith, and not before a running allsmith is closed. Nothing else in the folder is touched |
| A257 | Where nothing but a copper area or a keep-out is drawn on a board, a click is meant for the smallest thing around that place: a text between its letters, a footprint between its pads, or the area. So both can be taken hold of on a board that is covered with copper. On a page, the place between the letters belongs to the text where nothing is drawn. Everything else stays as in A192, and a tool that asks what lies there, such as for the net of a new area, sees only what is drawn |
| A258 | The port has a switch of its own below agent access and is closed until the user switches it on. It is open only while allsmith runs and agents are let in, and it answers on 127.0.0.1 only, so no other computer reaches it |
| A259 | Every request needs a key of 32 random bytes. allsmith makes it, keeps it in `agent-key.txt` beside its settings, and replaces it at a click, which locks out everyone who has the old one. A request that comes from a web page or asks for another host name is refused even with the key. On a computer that several people share, `cad-mcp` is safer, because there both sides check the Windows user (A88) |
| A260 | The number is 46464, which is registered for nothing. The user can choose one from 1024 to 65535. While another program has it, also a second window of allsmith, the settings say so, and allsmith tries again when a project is opened |
| A261 | The address belongs to the app, not to a project. A call works on the project that is open at that moment, and is told when there is none. After the user has changed to another project, the revision an agent knows is out of date, so it has to read first. When a project is closed, calls that still run in it are cancelled |
| A262 | One request has at most 32 MB, as on the pipe (A20). There are at most 64 connections, and one that is silent for a minute is closed |
| A263 | The settings offer the finished text for Claude Code (`.mcp.json`) and for Codex (`config.toml`), and address and header by themselves for other programs |
| A264 | There are at most four panes. A new one shows the same document as the one it was split from, and it is active. A divider can be dragged until a side has 15% of the room. Closing a pane gives its room to its neighbour |
| A265 | A press with the left button makes a pane active and goes on to do there what it always does. The wheel and the other buttons only move the camera, so that the user can look around without leaving a tool. Whoever turns to another pane puts away what is in the hand; a sketch or form is open again on the way back, without what had been typed |
| A266 | Each pane has its own way of looking at a document: camera, page of a circuit, layers and grid of a board. A new pane starts with those of the one it was split from, except for the camera |
| A267 | The split belongs to the window and not to the project. It is not saved, and another project starts with one pane |
| A268 | What is selected in the picture is marked in the list on the left. While nothing is selected, the right panel of a circuit or board says how to get to details. A click on a view in the list of a drawing selects it and puts away the open tool |
| A269 | `get_log` gives the latest 100 entries, 500 at most, of this run or the one before, if wanted only warnings and errors. A path outside the project reads `<path>`. The app keeps the log of one earlier run. A server without a window writes no file and remembers only its latest 256 KB |
| A270 | The picture of a drawing shows what its PDF shows, black on white. Its letters are drawn as lines, as on boards, and take the room that they have in the PDF. It waits for 3D shapes as an export does |
| A271 | A correction to a symbol or footprint of the library is read from the project's copy, when `get_library_item` or `render_sheet` is asked for that copy. Without the wish the answer is the library's, as before |
| A272 | An agent can also move laid tracks and vias, and give them another net, layer or size. They count as laid again (D43): what breaks a rule is refused. Nothing goes along that was not named. In the window A183 stays as it is |
| A273 | While the user is in the middle of something, such as a sketch, a form, a track in the hand or a question that is open, an agent cannot turn the window to something else (USER_BUSY). Showing something works in the active pane, changes no document and does not bring the window to the front |
| A274 | The picture of the window holds only what allsmith itself draws, never another program. There is none while the settings are open, because they show the key of the port |
| A275 | A window that does not answer within 5 seconds is reported as WINDOW_SILENT, and nothing waits for it any longer |
| A276 | Saving takes the revision like a change does. If the user has changed something since, the agent has to read first, so it never saves what it does not know. Without a window everything is saved already, and the tool says so |
| A277 | Listing, creating, opening, reloading and closing projects works only over the port of the app, because a `cad-mcp` belongs to one project. `list_projects` names what can be opened. The folder for new projects is chosen in the settings, and until then none can be created. A KiCad project that becomes a new project lies in that folder, too. A router that works counts as unsaved (A173), and what would lose work is refused as UNSAVED_WORK, for the window as well |
| A278 | Restoring is refused when files have changed since the crash; only the user puts the work over them or discards it |
| A279 | A pin or a screw that goes through the board needs its place on both sides. A hole that reaches into the courtyard of another component, on either side, is an error, as in KiCad 10: `pth_inside_courtyard`, and for a hole without copper `npth_inside_courtyard`. All such holes of one component under the same other one are one problem, which names the first and counts the rest. Where the courtyards of both overlap anyway, that is not listed once more (A204). Vias do not count, because nothing sticks out of them. That goes for round plated holes under 0.4 mm in footprints too, such as those that lead heat away from a chip: 505 of the 15,468 footprints in KiCad's library have some, and none is for a pin. KiCad instead leaves out what a footprint marks as a heat sink. 73 of the 505 lack that mark, and so do the copies in projects. A project that was free of errors can get some by this, and then has no factory files until they are gone or accepted (D53) |
| A531 | The export for JLCPCB is a new folder with `gerbers.zip` for the bare board, `bom.csv` with the parts to buy and `cpl.csv` with their places. As in a folder for KiCad, `allsmith-export.json` beside them says what was written, and only an untouched folder can be replaced (A224). Pictures and holes are those of the factory files (A156). Only the endings of the pictures (`.gtl`, `.g1`, `.gm1`) and the way slots are written differ, both as KiCad does it for JLCPCB (F111). The same errors keep it back as the factory files, and the user can export anyway (D49). Whether JLCPCB can make such a board is not checked |
| A532 | Both lists name the same components: those that are fitted, lie on the board, belong in the bill of materials and in the placement list, and have a reference other than KiCad's `REF**`. `bom.csv` has one line for each value, footprint and order number, with at most 200 references. The order number is a `C` with digits, such as C25804, in a field of the component whose name begins with `LCSC` or, if there is none, with `JLC`, whether written large or small. Components without one are listed all the same and named after the export, because their part is chosen on JLCPCB's page |
| A533 | The place of a component is the middle of the box around its pads, without unplated holes. Its angle is the one on the board, on the underside as seen from below, plus the turn that JLCPCB's drawing of the part needs to lie on the footprint. For chips in SOIC, SO, SOP, QFP, QFN, DFN, SON and DIP packages, for SOT-23-6, SOT-23-8, SOT-363 and SOT-143 that turn is 270°, for the other SOT-23 packages, SOT-223, SOT-89, SOT-323 and SOT-353 180°, and for everything else 0°. The name of the footprint tells the package, so a chip with a name of its own, such as `ICM-42688-P`, gets 0°. Chips with four pins (SO-4, SOP-4) get it, too, and so do footprints with names as in JLCPCB's own library (`SOIC-8_L4.9-W3.9-…`), which are drawn like its parts |
| A534 | The field `JLCPCB turn` of a component replaces that turn. It holds the degrees, counterclockwise, by which JLCPCB's drawing of the part has to be turned to lie on the footprint, usually 0, 90, 180 or 270. A value that is no angle refuses the export and names the component. Fields of KiCad plugins, such as `FT Rotation Offset`, are not read, because they add to a table of their own |
| A535 | After the export the window says where the files are, which components have no order number, and that JLCPCB shows all parts on the board before anything is paid: there each one has to lie on its pads, with pin 1 and plus at their marks. An agent learns the same from its reply and from the description of `export_file` |
| A539 | The thickness is that of the finished copper, plating included, as manufacturers name it. It lies above 0 and is at most 1 mm, so that 35 (µm) typed as millimetres is refused, and all copper together has to be thinner than the board. The usual copper is not written into the file of a board, so boards that nobody has changed stay the same. A project in which a board has other copper does not open in versions from before B82 |
| A540 | The window offers 17.5, 35, 70, 87.5, 105, 122.5, 140 and 157.5 µm, each with its weight in ounces, and any other value that a board has already. For the inner layers it asks only when there are some, but a board keeps their value. Agents set any value, in mm |
| A541 | A KiCad project always gets a stackup, with insulation as KiCad assumes it for a board without one (F114). When one is read, only the copper is kept. A copper layer without a thickness, or with an impossible one, counts as usual. Everything else is listed as left out, each matter on its own, unless KiCad would assume the same by itself: materials, colours, finish, the thickness of other layers, insulation of several sheets, controlled impedances, edge connectors and plated edges |
| A542 | The factory files get a job file, `<board>-job.gbrjob` (F113). It has no date, so the same board still gives the same bytes. It names the insulation without a thickness, because nobody has chosen one, and no solder paste, which is on no bare board. The specification means copper without its plating, so a note says that ours is the finished one. The `gerbers.zip` for JLCPCB stays without the file |
| A543 | The weight to choose at JLCPCB is the lightest that is at most 5 % thinner than the board asks for. When even the heaviest is thinner, the app says that JLCPCB has no such copper, advises thinner copper or another manufacturer, and measures with the heaviest. The widths of F112 count for outer layers by the outer copper and for inner layers by the inner one. For 2 oz it is 0.16 mm on every board. The exceptions at pads are left out, so a track may come within 0.09 mm of any pad, and one of 3 mil below a BGA is listed |
| A544 | Too fine are tracks, lines and texts in copper, gaps between copper that is not connected, and areas that may get too narrow by their own setting. What is corrected as a whole counts once, at its worst place: the tracks and vias of a net, a component, an area, and two of them that come too near to each other. As in the board check (A126), 1 µm does not count. The window shows the 5 worst places, how many there are and how to see each track and gap of them: with the smallest values in the board's own rules raised, its check lists those. It does not look at the width of lines, texts and areas. An agent gets the 20 worst. Holes are drilled and not etched, so nobody looks at the rings around them, nor at the distance to a hole that has no ring on a layer |
| A545 | The list holds every part that could stand in the lists for JLCPCB (A532), whether "In the placement list" is ticked or not: it is fitted, lies on the board, belongs in the bill of materials and has a name. A line stands for one value, footprint and order number, as in `bom.csv`, and the lines are in the order of their first names. None is split at 200 references. When only some parts of a kind are ticked, the line shows that, and a click ticks them all |
| A546 | The choice is sent only with "Export…", only for parts whose tick differs, and as one undo step. "Cancel" sends nothing. When the user gives up later, such as at the folder, the choice stays, and no files are written. Footprints without a component can be chosen as well, such as those of a KiCad board without a schematic |
| A547 | The list comes before every export of a board for JLCPCB (for several at once see D128). A board without an outline or with errors is refused before it, so that nobody goes through it in vain, and after "Export anyway" the list follows. Errors that turn up while the list is open are asked about after it. A board without such parts goes straight to the folder. A turn that is no angle (A534) is refused only after the list, because the user may leave out just that part |
| A548 | The message after the export names up to 20 of the parts that the user solders and counts the rest. Parts that are not fitted or not in the bill are not among them, because nobody buys them. The pictures in `gerbers.zip` stay as they are, because JLCPCB itself leaves the pads of parts that it does not solder without paste (F115) |
| A549 | An agent is asked nothing. It sees the tick in `get_circuit`, sets it with `edit_circuit`, and learns from the reply of `export_file` which parts the user solders. Only the user can leave out a footprint without a component |
| A587 | The list shows every board of the project, in the order of the left panel, with a tick for each and one for all of them on top. A new board is ticked. A tick counts for both kinds of files. A board with errors says how many, with those of its circuit, and can be ticked all the same |
| A588 | The choice is sent like that of the parts (A555), as the step "Choose boards to export". A project in which a board is left out does not open in versions from before B87. While the router works on a board, its tick cannot change either (D45), and the message names the board |
| A589 | The user picks one folder. For JLCPCB each board gets a folder in it, called like the board and "JLCPCB". As factory files each board gets a zip file that is called like it. Names that Windows does not allow and equal names are changed as for parts (A556) |
| A590 | Everything else in the picked folder stays. Files and folders of the same names are asked about once, as in A557. A folder into which somebody else has written is never replaced. Then nothing is written at all, so that new files of one board do not lie beside old ones of another, and the user can pick another folder. When the disk refuses a board only while its files are written, such as when another program has one of them open, the message names it and says which boards are written already, as for parts (A558) |
| A591 | All files show the boards at the same revision. When one board cannot be made, such as one without an outline, nothing is written, and the message names the board |
| A592 | Boards with errors are asked about once, before the folder. The question names each of them with its errors, the first five of each, and "Export anyway" counts for all of them, also for errors that come up while the user picks the folder. "Show problems" leads to those of the first one |
| A593 | After the export for JLCPCB one message names the folder, and for each board what to choose on the order page, what is too fine, which parts have no order number and which ones the user solders. What goes for every order stands there once. After the factory files the app says which copper to order for which board. The boards are called like their folders or zip files there, so that two of the same name can be told apart |
| A594 | Agents see in `get_model` and `get_board` which boards are left out, and choose with `choose_for_export`. They export one board at a time with `export_file`, as before |
