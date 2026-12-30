# allsmith: circuit boards, release 2 (design)

**Status:** Agreed, built as version 0.2.0 · **Last updated:** 2026-12-30 · **Builds on:** [release 1](cad-foundation.md) · **Details:** [pcb-foundation.components.md](pcb-foundation.components.md) · **Test spec:** [pcb-foundation.tests.md](pcb-foundation.tests.md)

Numbers continue those of release 1 (R15, Q6, D34, A115, F9, S29, B12, P4), so every ID means one thing across both documents. What release 1 says still holds unless this document changes it.

## Decision brief

**What was built:** schematics and circuit boards in the same project, the same app and the same agent access as parts, from the circuit idea to the files a manufacturer needs. The board can be put into its case, and KiCad projects can be opened and saved.

**Order:** four throwaway prototypes (P4 to P7), then 13 slices (B12 to B24). After a thin first slice come KiCad boards in the case (D54). Five more slices (B25 to B29) then make the structure easier to keep up (D56), four (B30 to B33) close the gaps that were left after building (D57), B34 lets programs reach the running app at an address (D58), B35 gives each mode a tab (D59), B36 splits the view (D60), and B37 moves the lists of layers, components and views to the left panel (D59). B38 to B41 let agents see and control what they could not reach before (D61, D62). B81 adds an export for JLCPCB (D121), B82 says how thick the copper of a board is (D122), B84 lets the user choose which parts JLCPCB solders (D125), and B87 exports several boards at once (D127).

**Decided:** D34 to D54 in three rounds of questions, D55 to D63, D121 to D125, D127 and D128 after building (section 7).

**Accepted defaults:** A115 to A279, A531 to A535, A539 to A549 and A587 to A594, listed in the [details](pcb-foundation.components.md#accepted-defaults). These weigh most:

- A118: a change that would join two named nets is refused until it says which name stays.
- A125: new boards have 2 or 4 copper layers. KiCad boards with up to 32 layers open, too.
- A131: open connections, components without a place and errors in the schematic all block the factory files.
- A138: the 3D shapes of used components are copied into the project.
- A141: stopping the router keeps everything up to its last finished round.
- A149: a headless server also reads three folders outside the project. This widens A2.
- A155: where a KiCad schematic and its board differ, connections come from the schematic and footprints from the board.
- A163: what release 2 leaves out.
- A279: a pin or a screw that comes out under another component is an error, on either side of the board.
- A533: the export for JLCPCB turns chips and small transistors by the name of their package. That is wrong for some parts, so the user looks at JLCPCB's preview before paying (A535).

**Top risks** (section 10): a mistake in factory files costs a batch of boards; KiCad projects can lose something when opened; 23 new components are a lot for one developer.

## 1. Requirements

An engineer who designs a device needs its case and its circuit board to fit together. Today that takes two programs and a file exchange, and an AI agent has to learn both. Release 2 adds schematics and boards to the project, session and agent access that release 1 has for parts, so that one person with an agent gets from a circuit idea to files a board manufacturer accepts.

| ID | Requirement |
|---|---|
| R15 | A user can draw a schematic: symbols, wires and named nets, on one or more pages |
| R16 | A user can check a schematic and gets a list of electrical mistakes with their places |
| R17 | A user gets a board whose components and connections come from the schematic |
| R18 | A user can move, turn, flip and lock components on the board |
| R19 | A user can draw tracks and vias and sees at once where something is too close |
| R20 | A user can have all or chosen connections routed automatically |
| R21 | A user can fill an area with copper that belongs to a net |
| R22 | A user can check a board against its rules and gets a list of violations with their places |
| R23 | A user can export the files a manufacturer needs to make and assemble the board |
| R24 | A user can search symbols and footprints, use them and add own ones |
| R25 | A user can open KiCad projects and save as KiCad project |
| R26 | A user can put the board with its components into an assembly |
| R27 | An agent can do all of this through typed tools and scripts, attached or headless, except what D53 and D63 reserve for the user |
| R28 | An agent can get a picture of a schematic or a board |
| R29 | A user can export a schematic as PDF |
| R30 | A user can have a placement of the components suggested |
| R31 | An agent program can reach the running app at an address on this computer, without a command that adds it first |
| R32 | An agent can see what the user can see: what is open and selected, pictures of drawings, parts and the window, and the log |
| R33 | An agent can show the user something in the window |
| R34 | An agent can save, create, open, reload, close and restore projects and add parts to the own library, within the limits of D62 |

Rules of release 1 that hold for the new documents too, and that the tests cite: broken items are kept and marked (R3, D14), projects are text files (R9, D19), every change can be undone (R10), stale agent edits are refused (R14, D20), a crash never loses work (Q1, A5), a failed save never damages a project (Q5), everything can be done by mouse (D12), scripts reach only their tools (D15), nothing goes to the network (A10), nothing is overwritten without asking (A13), agents stay in the project folder (A19).

| ID | Quality attribute |
|---|---|
| Q6 | On a board of D39's size with 5,000 track pieces, a change shows within 0.1 s; copper areas and check are up to date within 1 s |
| Q7 | Panning, zooming and dragging on such a board run at 60 fps |
| Q8 | A project with such a board in an assembly can be used within 5 s after opening; 3D shapes may follow |
| Q9 | The router stops within 2 s, never costs work when it fails, and makes no connection to the network |
| Q10 | KiCad reads the same nets, copper and holes from our files, and our factory files show the same picture as KiCad's |
| Q11 | Nobody gets in at that address without its key: no other computer, no web page, no other program |

**Non-goals (A163):** circuit simulation (until [release 3](circuit-simulation.md), D70), impedance calculation, length-matched tracks and differential pairs (D39), several boards in one panel, IPC-2581 and ODB++, buses and nested sheets as such (D41), drawing editors for symbols and footprints (D46), tracks on the 3D plate (until [boards in 3D](board-3d-view.md), D101), flexible boards, own check rules as text, macOS and Linux.

**Constraints:** the stack and rules of release 1, GPL-3, a solo developer with AI agents, the file formats of KiCad 10.

## 2. Verified facts and findings

"Measured" means on the development computer, with the programs' release versions.

| ID | Fact | Consequence |
|---|---|---|
| F9 | [KiCad 10](https://www.kicad.org/blog/2026/03/Version-10.0.0-Released/) came out in March 2026. Its command-line tool checks schematics and boards and exports netlists, Gerber, drill and placement files | Contract tests compare our results with KiCad's |
| F10 | Several MCP servers drive KiCad, for example [kicad-mcp-pro](https://github.com/oaslananka/kicad-mcp-pro) and [kicad-agent](https://lobehub.com/mcp/santanu-p-kicad-agent) | Boards by agent are possible today. None of them has case and board in one model, with one undo history and refusal of stale edits |
| F11 | KiCad's [libraries](https://www.kicad.org/libraries/license/index.html) are CC-BY-SA 4.0 with an exception: designs that use them are free of conditions, collections passed on keep the license | They may ship with allsmith, with license and attribution |
| F12 | KiCad 10.0.8 brings 22,911 symbols, 15,468 footprints and 7,256 3D shapes. Symbols and footprints are 412 MB of text and about 22 MB packed (measured). The shapes take 3.3 GB | Symbols and footprints go into the installer, which grows from 32 to about 76 MB together with the router (F14). The shapes do not |
| F13 | KiCad's files are [S-expressions](https://dev-docs.kicad.org/en/file-formats/sexpr-intro/index.html) in millimetres with a resolution of 1 nm and at most 32 copper layers. A schematic contains copies of its symbols | Lengths on boards are whole nanometres; copying used library items into the project is the usual way |
| F14 | [Freerouting](https://github.com/freerouting/freerouting) 2.6.0 (November 2026, GPL-3.0) routes boards without a window. It reads Specctra DSN and writes SES files. Its ready-made command-line version for Windows needs no Java, because it contains parts of Oracle's GraalVM, whose terms allow passing it on only free of charge. The same program also comes as a Java archive | It runs as a separate helper process, like the geometry worker, and from the archive (A243) |
| F15 | [Topola](https://codeberg.org/topola/topola), a router in Rust, calls itself work in progress | Not a base for release 2 |
| F16 | [i_overlay](https://docs.rs/crate/i_overlay/latest/) 9.4 (MIT or Apache-2.0) and [clipper2-rust](https://docs.rs/crate/clipper2-rust/latest) 2.0.4 (Boost) join, cut and widen polygons with whole numbers in pure Rust | No second C++ library, and no crash isolation needed for copper |
| F17 | Since version 10, a KiCad project can have [several top-level sheets](https://docs.kicad.org/10.0/en/eeschema/eeschema.html), joined by global labels and power symbols | Plain pages have a direct counterpart |
| F18 | Freerouting 2.6.0 asks a server for updates at every start, also with its statistics switched off. With its proxy setting pointed at a closed local port, no connection left the computer (measured). Its offline switch and a soft stop exist only in [version 2.7](https://github.com/freerouting/freerouting/blob/master/docs/cli-daemon-protocol.md), which is in development | The router is started that way and works in rounds |
| F19 | Of the footprints, 7,519 have their 3D shape in an installed KiCad, 7,337 name one that is not there, 612 name none. Half of the shapes are below 240 KB, 90 % below 1.3 MB, the largest has 9 MB (measured) | Components without a shape are the normal case (D47) |
| F20 | KiCad's stroke font [Newstroke](https://vovanium.ru/sledy/newstroke/en) is CC0 | Text is drawn as strokes, the same on screen, in pictures and in Gerber files |
| F21 | [kiutils_kicad](https://crates.io/crates/kiutils_kicad) 0.3.0 (MIT) reads and writes KiCad files; it is ten months old and has one author | We write our own small reader for S-expressions; the translation into our model is most of the work either way |
| F22 | Routing in rounds of 20 s, each going on from the last result, on 2 threads (measured): 478 open connections of 160 components went down to 47 after one minute and 12 after three; 176 of 114 components to 16 after 20 seconds, and no further. One run without a break took longer for the same and got to 7 in the end. KiCad's check found no wrong distance between two nets, but contact with a text in copper that the router had not been told about, tracks narrowed at pins below the board's smallest width, and six open connections more than the router counts | The router does most of a board, not all of it. It is told about all copper (Specctra), its result is checked before it is taken over (A142), and allsmith counts the open connections itself |
| F23 | The geometry worker needs about 1 s per MB of STEP; a project with 14 component shapes took 10 s to open (measured) | Shapes are kept in a form that loads faster, and load in the background (A138, P5) |
| F24 | Codex ends a tool call after [60 s](https://learn.chatgpt.com/docs/config-file/config-reference) by default. Claude Code cuts replies at [25,000 tokens](https://code.claude.com/docs/en/mcp) | A146, A166 |
| F25 | The largest of KiCad's demo boards has 1,508 components, 12 copper layers, 24,858 track pieces and 4,374 vias (measured) | The limits in A159 leave room for boards like that |
| F26 | [gerber_parser](https://docs.rs/crate/gerber_parser/0.5.0/source/README.md) 0.5.0 (MIT or Apache-2.0) reads Gerber X2 files | Tests read KiCad's and our factory files with a reader that is not ours |
| F27 | KiCad's demo boards (measured): on 4 of 19 the ends of the edge miss each other, by up to 0.0035 mm; on 2 part of the edge lies in a footprint; 11 keep footprints out of the placement list; 4 have net ties; all cover their vias with solder mask. Ten footprints in two of them differ from the shipped ones of the same name | A174, A176 to A178 |
| F28 | `rmcp` 3.17 also answers MCP over HTTP, for clients of all protocol versions from 2024-11-05 to 2026-07-28 and without sessions. It does not listen by itself (read in its source) | AgentPort listens with hyper (MIT) and hands the requests to `rmcp` |
| F29 | Since version 2026-07-28, [MCP over HTTP](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http) knows no sessions, and closing the connection cancels a call. Claude Code 2.1.358 asks for that version first, needs nothing but address and header, and says when the key is refused (measured). Codex takes a fixed header from its settings (read in its source) | No sessions, so agents go on working after allsmith was restarted. A call that an older client gives up runs to its end |
| F30 | Since version 150, scrolling returns a promise in Chromium ([caniuse](https://caniuse.com/wf-scroll-promises)). React calls what an effect returns as its clean-up, so an effect that hands that promise on stops its whole view. The app did that with web view 159 when the circuit view closed, and not with 147 (measured). Windows updates the web view by itself, so the same build works on one computer and not on another | No effect returns what a call answers, and the stand-in of the window's tests answers with a promise (B43) |
| F111 | JLCPCB asks for three files: a zip file with Gerber files under KiCad's usual endings and drill files with slots in KiCad's ["alternate" form](https://jlcpcb.com/help/article/how-to-generate-gerber-and-drill-files-in-kicad-8), a [list of parts](https://jlcpcb.com/help/article/how-to-generate-the-bom-and-centroid-file-from-kicad) with JLCPCB's order numbers, and a [list of places](https://jlcpcb.com/help/article/pick-place-file-for-pcb-assembly). Its own drawing of a part [can be turned](https://jlcpcb.com/help/article/39-pcb-assembly-faqs-part-2) against ours, and it publishes no list of these turns. Among 174 chips and transistors in a [public copy](https://github.com/CDFER/JLCPCB-Kicad-Library) of its most common parts, the name of the package gives the right turn for 155, and for 107 of 114 drawings the place of the part is the middle of the box around its pads (measured) | The export turns parts by the name of their package, a field corrects it, and the user is told to look at JLCPCB's preview (A533 to A535) |
| F112 | JLCPCB sells boards by the weight of the finished copper ([copper weight](https://jlcpcb.com/help/article/jlcpcb-copper-weight), [capabilities](https://jlcpcb.com/capabilities/pcb-capabilities), read on 2026-12-30): outside 1, 2, 2.5, 3.5 or 4.5 oz with two layers and 1 or 2 oz with more, inside 0.5 (the usual one), 1 or 2 oz. 1 oz is 35 µm. The thicker the copper, the wider its finest tracks and gaps: up to 1 oz 0.10 mm with two layers and 0.09 mm (3.5 mil, so 0.0889 mm counts) with more, then 0.16, 0.20, 0.25 and 0.30 mm. For 2 oz with more than two layers one page says 0.15 and the other 0.16 mm. Two exceptions with more than two layers: 0.10 mm between a track and a pad, except at a BGA, and tracks of 3 mil between the pads of a BGA. Neither page says that JLCPCB takes the weight from a file | It is chosen on the order page, so the user has to be told (D123, A543) |
| F113 | A [Gerber job file](https://www.ucamco.com/en/gerber/downloads) (revision 2020.08) says what pictures cannot: size, number of layers, thickness, and all layers from front to back with the thickness of each. What it leaves out is undefined, there are no defaults. KiCad writes one with every export | A542 |
| F114 | KiCad keeps the thickness of each layer in the "stackup" of a board. For a board without one it assumes 35 µm of copper on every layer, also inside, and divides the rest evenly among the insulation (measured with 13 boards). Of its 19 demo boards 15 have one, and in 2 of them the inner layers are not all equally thick | A541 |
| F115 | JLCPCB cuts its stencil only for the parts that it solders: "Pads for components not selected for placement will not have stencil openings" ([stencil data](https://jlcpcb.com/help/article/smt-stencil-data-prepared-for-smt-orders), read on 2026-12-30). A name that stands in only one of the two lists is reported as unmatched ([matching](https://jlcpcb.com/help/article/common-bom-and-cpl-matching-issues-and-explanations)) | The pads of the other parts come clean, ready for soldering by hand. Both lists have to leave out the same parts (A532) |

**Build vs. buy:** D2 settled this for the product: own app and data model, exchange with KiCad. Bought in are KiCad's libraries, Freerouting as router, and polygon operations.

**Findings in existing code**

| Finding | Consequence |
|---|---|
| Project files get no upgrade, although A24 promises it ([files.rs](../../crates/documents/doc-model/src/files.rs)) | Upgrade in B12, before the first new kind of document |
| Every change copies the whole project, every undo step keeps a copy, and the journal repeats the full text of every changed file up to 1 GiB ([apply.rs](../../crates/documents/doc-model/src/apply.rs), [history.rs](../../crates/session/session/src/history.rs)) | Unchanged documents and unchanged parts of a board are shared (A160), the journal starts again when it is large (A161) |
| After every change the window fetches the whole project ([session.ts](../../apps/desktop/src/shared/state/session.ts)) | It gets only what changed (B13) |
| A new kind of document or command silently counts as a drawing, or as nothing to rebuild ([ProjectBrowser.tsx](../../apps/desktop/src/features/panels/project/ProjectBrowser.tsx), [workshop.rs](../../crates/session/session/src/workshop.rs)) | Made to fail when the program is compiled, in B12 |
| Nothing runs in the background with progress and a way to stop it ([background.rs](../../apps/desktop/src-tauri/src/background.rs)) | RoutingJobs |
| The renderer knows no flat view, no repeated shapes and one colour per body ([renderer](../../crates/rendering/renderer/src)); STEP is read without colours ([exchange.cxx](../../crates/geometry/occt-bridge/cpp/exchange.cxx)) | Extended in B12 and B14 |

## 3. Architecture

**Processes:** those of release 1, plus `freerouting-cli`. The process that hosts the session starts it for one round at a time.

| Subsystem | Component | Status | Tier | Responsibility | Serves | File | Tested alone with |
|---|---|---|---|---|---|---|---|
| Documents | ElectronicsModel | new | Pure | Defines circuits, boards and their parts as documents with validated edits | R15, R17, R18, R21 | `crates/documents/electronics-model` | nothing, plain values |
| Documents | DocModel | modified | Pure | Carries the new documents in a project | R9, R15 | `crates/documents/doc-model` | nothing, plain values |
| Session | Session | modified | Full | Applies changes to circuits and boards like those to parts | R10, R14, R15, R23, R25 | `crates/session/session` | a kernel, a project folder and a library that live in memory |
| Session | ElectronicsBuilder | new | Full | Derives everything circuits and boards show from their documents | R16, R17, R19, R22, Q6 | `crates/session/electronics-builder` | documents built in memory, no files |
| Modeling | AssemblySolver | modified | Pure | Places boards by their joints | R26 | `crates/modeling/assembly-solver` | nothing, plain values |
| Circuits | Netlister | new | Pure | Works out which pins are connected | R15, R17 | `crates/circuits/netlister` | nothing, plain values |
| Circuits | CircuitChecker | new | Pure | Finds electrical mistakes | R16 | `crates/circuits/circuit-checker` | a net list from the Netlister |
| Circuits | CircuitDrafter | new | Pure | Turns names of parts and pins into edits of a schematic | R15, R24, R27 | `crates/circuits/circuit-drafter` | the Netlister, to see that the nets stay the same |
| Boards | CopperGeometry | new | Pure | Answers where copper lies | R17, R19, R22 | `crates/boards/copper-geometry` | nothing, plain values |
| Boards | CopperFiller | new | Pure | Fills areas with copper | R21 | `crates/boards/copper-filler` | a small board built in memory |
| Boards | BoardChecker | new | Pure | Finds broken board rules | R19, R22 | `crates/boards/board-checker` | a small board built in memory, its areas filled by hand |
| Boards | BoardSync | new | Pure | Carries changes of a circuit over to its board | R17 | `crates/boards/board-sync` | a circuit built in memory |
| Boards | TrackTool | new | Pure | Leads a track to the pointer | R19 | `crates/boards/track-tool` | a small board built in memory |
| Boards | Placer | new | Pure | Suggests places for components | R30 | `crates/boards/placer` | boards built in memory; KiCad's demo boards for the quality |
| Boards | BoardSolid | new | Full | Gives a board its 3D bodies | R26, Q8 | `crates/boards/board-solid` | a kernel that notes what it is asked; the real one for STEP files |
| Boards | FabricationWriter | new | Pure | Writes the files for manufacturers | R23, Q10 | `crates/boards/fabrication-writer` | a small board built in memory, and a Gerber reader that is not ours |
| Routing | Specctra | new | Pure | Translates between boards and the router's files | R20 | `crates/routing/specctra` | a small board built in memory |
| Routing | RouterClient | new | Full | Supervises the router program | R20, Q9 | `crates/routing/router-client` | a program that plays the router; the real one for one board |
| Routing | RoutingJobs | new | Full | Leads one routing job from start to result | R20, Q9 | `crates/routing/routing-jobs` | a router that is played, and a session in memory |
| Library | KicadFormat | new | Pure | Translates between KiCad's files and our documents | R25, Q10 | `crates/library/kicad-format` | text of KiCad files; KiCad itself for the comparison |
| Library | PartLibrary | new | Full | Finds symbols, footprints and 3D shapes | R24 | `crates/library/part-library` | a small library in a temporary folder; the shipped one for the order of what is found |
| Library | PartMaker | new | Pure | Makes symbols and footprints from the lists of a data sheet | R24 | `crates/library/part-maker` | nothing, plain values |
| Rendering | FlatView | new | Pure | Draws pages and boards as flat scenes | R15, R28, R29, Q7 | `crates/rendering/flat-view` | a small page or board built in memory |
| Rendering | Renderer | modified | Full | Shows flat scenes and repeated bodies | R26, R28, Q7 | `crates/rendering/renderer` | scenes built in memory, drawn without a window |
| Geometry | SketchOutline | new | Pure | Finds the closed outline in a sketch | R17, R26 | `crates/geometry/sketch-outline` | nothing, plain values |
| Geometry | KernelWorker | modified | Full | Prepares component shapes for fast loading | R26, Q8 | `crates/geometry/kernel-worker` | the real OCCT |
| Geometry | OcctBridge | modified | Compact | Exposes the OCCT calls for that | R26 | `crates/geometry/occt-bridge` | the real OCCT |
| Drawings | DrawingEngine | modified | Full | Draws assemblies that contain boards | R26 | `crates/drawings/drawing-engine` | a kernel that is played |
| Drawings | DrawingExporter | modified | Pure | Draws a sheet as a flat scene, too | R7, R32 | `crates/drawings/drawing-exporter` | a sheet built in memory |
| Storage | ProjectStore | modified | Full | Keeps the new files safely | R9, R25, Q5 | `crates/storage/project-store` | a temporary folder |
| Agent | AgentTools | modified | Full | Offers circuits, boards and the program around them to agents | R27, R28, R32, R33, R34 | `crates/agent/agent-tools` | a session in memory and a router that is played |
| Agent | McpServer | modified | Compact | Ends a routing job when its client goes away | R27, Q9 | `crates/agent/mcp-server` | a client over real pipes, a project in a temporary folder |
| Agent | McpHandler | new | Compact | Answers MCP requests, whatever carries them | R11, R31 | `crates/agent/mcp-handler` | tools that are played |
| Agent | AgentPort | new | Full | Lets programs that know the key talk MCP over a port of this computer | R31, Q11 | `crates/agent/agent-port` | a server that is played, and raw HTTP requests |
| Desktop | AppShell | modified | Compact | Sends the window what changed, and opens the ways in for agents | Q6, Q7, R31, R32, R33, R34 | `apps/desktop/src-tauri` | the app without its window |
| Desktop | CircuitUI | new | Compact | Edits schematics by mouse | R15, R16 | `apps/desktop/src/features/circuit` | a backend that is played (`src/dev`) |
| Desktop | BoardUI | new | Compact | Edits boards by mouse | R18, R19, R20, R21, R22 | `apps/desktop/src/features/board` | a backend that is played (`src/dev`) |
| Desktop | LibraryUI | new | Compact | Shows and corrects symbols and footprints | R24 | `apps/desktop/src/features/library` | a backend that is played (`src/dev`) |
| Desktop | PanelsUI | modified | Compact | Lists circuits, boards and their problems | R16, R22, R26, R31 | `apps/desktop/src/features/panels` | a backend that is played (`src/dev`) |
| Desktop | DrawingUI | modified | Compact | Lists the views of a drawing | R7 | `apps/desktop/src/features/drawing` | a backend that is played (`src/dev`) |
| Desktop | ViewportUI | modified | Compact | Names the component that was clicked | R26 | `apps/desktop/src/features/viewport` | a backend and a renderer that are played |

One component is one crate or one feature folder. Other folders use only what its `lib.rs` or `index.ts` gives away. "In memory" means without files, processes or network. Tests lie in the crate's `tests/<name>/`, or beside the code where they need something private; those of the window lie beside its code.

**Crates that are no component of their own**, because several components share what they hold:
- `crates/shared/ids` and `crates/shared/doc-checks`: the ids of everything in a project, and the checks on single values.
- `crates/shared/flat-scene`: flat drawings in pieces, and the form in which they travel to the window.
- `crates/shared/stroke-font`: text as the lines that a pen draws.
- `crates/documents/electronics-state`: what ElectronicsBuilder has worked out, for everything that shows, checks or exports it.

Used unchanged: Rebuilder, SketchSolver, KernelClient, ShapeRefs, AttachChannel, ScriptSandbox, SketchUI.

```mermaid
flowchart LR
  subgraph Desktop
    UI[CircuitUI / BoardUI / LibraryUI] --> SH[AppShell]
    UI --> R[Renderer]
  end
  subgraph Agent
    M[McpServer] --> H[McpHandler] --> AT[AgentTools]
    P[AgentPort]
  end
  subgraph Documents
    DM[DocModel] --> EM[ElectronicsModel]
  end
  subgraph Session
    S[Session] --> EB[ElectronicsBuilder]
  end
  subgraph Geometry
    SO[SketchOutline]
    SR[ShapeRefs]
    K[KernelClient]
  end
  subgraph Circuits
    NL[Netlister]
    CC[CircuitChecker]
    CD[CircuitDrafter]
  end
  subgraph Boards
    BS[BoardSync] --> CG[CopperGeometry]
    CF[CopperFiller] --> CG
    BC[BoardChecker] --> CG
    TT[TrackTool] --> BC
    PL[Placer]
    SB[BoardSolid]
    FW[FabricationWriter]
  end
  subgraph Routing
    RJ[RoutingJobs] --> SP[Specctra]
    RJ --> RC[RouterClient] --> FR[(Freerouting)]
    RJ --> BC
  end
  subgraph Library
    LIB[PartLibrary] --> KF[KicadFormat]
    PM[PartMaker]
  end
  SH --> S
  AT --> S
  EB --> NL
  EB --> CC
  EB --> BS
  EB --> CF
  EB --> BC
  S --> CD
  S --> TT
  S --> PL
  S --> DM
  S --> SB --> K
  SB --> SR
  EB --> SO
  S --> FW
  S --> KF
  S --> LIB
  S --> FV[FlatView]
  SH --> RJ
  SH --> P
  SH --> H
  AT --> RJ
  RJ --> S
```

**Flows**
- R15: CircuitUI → AppShell, or AgentTools → Session → CircuitDrafter (names to edits), PartLibrary (copies) → DocModel → ElectronicsModel → ElectronicsBuilder → Netlister; shown by FlatView → Renderer
- R16: ElectronicsBuilder → CircuitChecker → Session → PanelsUI, AgentTools
- R17: circuit change → ElectronicsBuilder → BoardSync → Session (one change)
- R18: BoardUI → AppShell → Session → ElectronicsModel
- R19: BoardUI → AppShell → Session → TrackTool → BoardChecker (preview); then as a change through ElectronicsBuilder
- R20: BoardUI or AgentTools → RoutingJobs → Specctra, RouterClient → Freerouting; result → Session
- R21, R22: ElectronicsBuilder → CopperFiller, BoardChecker → CopperGeometry
- R23: Session → FabricationWriter → ProjectStore
- R24: LibraryUI or AgentTools → PartLibrary → KicadFormat; AgentTools → PartMaker → CopperGeometry
- R25: PanelsUI or AgentTools → Session → ProjectStore (files), KicadFormat; saving the other way
- R26: PanelsUI → Session → BoardSolid → KernelClient → KernelWorker; joints by AssemblySolver
- R27: client → McpServer → AgentTools → Session, RoutingJobs, PartLibrary
- R28, R29: Session → FlatView → Renderer (picture) or ProjectStore (PDF)
- R30: Session → Placer
- R31: agent program → AgentPort → McpHandler → AppShell (the project that is open) → AgentTools → Session
- R32: AgentTools → Session → DrawingExporter or FlatView → Renderer (picture); AgentTools → AppShell (log, window) or McpServer (log)
- R33: AgentTools → AppShell → the window
- R34: AgentTools → AppShell → Session, PartLibrary

**Seams**

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S31 | ElectronicsBuilder → Netlister | call | nets(circuit) | joined names reported | T-SEAM-30 |
| S32 | ElectronicsBuilder → CopperGeometry | call | shapes, groups, open connections | none, checked input | T-SEAM-30 |
| S33 | ElectronicsBuilder → CircuitChecker | call | check(circuit, nets) | none | T-SEAM-39 |
| S34 | ElectronicsBuilder → BoardSync | call | follow(board, nets before, after) | none | T-SEAM-39 |
| S36 | ElectronicsBuilder → CopperFiller | call | fill(area) | area empty, listed as a problem | T-SEAM-38 |
| S38 | ElectronicsBuilder → BoardChecker | call | check, checkNew | none | T-SEAM-38 |
| S40 | ElectronicsBuilder → SketchOutline | call | outline(sketch) | no outline, with the reason (A128) | T-SEAM-36 |
| S42 | Session → CircuitDrafter | call | names to commands | typed error, nothing drafted | T-SEAM-31 |
| S43 | Session → PartLibrary | call | item, shape, add | NOT_FOUND, LIBRARY_UNAVAILABLE | T-SEAM-31 |
| S45 | Session → KicadFormat | call | read or write a project | KICAD_UNREADABLE, no change | T-SEAM-35 |
| S46 | KicadFormat → KiCad | files | KiCad 10's formats | KiCad reports a broken file | T-KICAD-01, T-KICAD-04 |
| S47 | Session → TrackTool | call | lay(state, start, pointer) | pieces marked, nothing stored | T-SEAM-40 |
| S49 | Session → Placer | call | suggest(state, components) | those without room are named | T-SEAM-43 |
| S51 | Session → BoardSolid | call | bodies(board), loadNext | box with the reason | T-SEAM-37 |
| S52 | BoardSolid → KernelClient | call | build, prepare, load | KERNEL error becomes a box or a broken board | T-SEAM-37 |
| S53 | Session → FabricationWriter | call | package(state) to bytes, jlcpcb(state) to three files, jlcpcbKinds(state) to the parts to choose from | error, nothing written | T-SEAM-34 |
| S54 | FabricationWriter → manufacturer | files | Gerber X2, Excellon, CSV | file refused by the factory | T-FAB-03, T-FAB-05, T-FAB-09 |
| S55 | Session → FlatView | call | page, board, pdf | none | T-SEAM-32 |
| S56 | RoutingJobs → Session | call | reserve, change, release | ROUTER_BUSY; a refused result ends the job | T-SEAM-41 |
| S59 | RouterClient → Freerouting | child process, files | DSN in, SES out | ended after its time, typed error | T-SEAM-42 |
| S60 | AgentTools → RoutingJobs | call | start with a revision, wait, stop | structured tool error | T-SEAM-44 |
| S61 | AgentTools → PartLibrary | call | search, item | structured tool error | T-E2E-08 |
| S62 | AppShell → RoutingJobs | call, events | start, stop, progress | error shown at the board | T-SEAM-45 |
| S63 | AppShell → PartLibrary | call | search, item, add | error shown in the window | T-SEAM-46 |
| S64 | McpServer → RoutingJobs | call | finish when the client is gone | last round kept | T-MCP-06 |
| S66 | CircuitUI → Renderer | WASM call | flat scene, camera, pick | fallback or message | T-SEAM-33 |
| S68 | BoardUI → Renderer | WASM call | flat scene, camera, pick | fallback or message | T-SEAM-33 |
| S70 | LibraryUI → Renderer | WASM call | preview | preview empty, table works | T-SEAM-46 |
| S72 | BoardSolid → ShapeRefs | call | names of the plate's faces and edges | none | T-SEAM-37 |
| S73 | RoutingJobs → BoardChecker | call | which of the new pieces break a rule | those are left out (A142) | T-ROUTE-04 |
| S74 | RoutingJobs → CopperGeometry | call | copper of the reserved board, its nets | none | T-ROUTE-04 |
| S75 | AgentTools → PartMaker | call | make a part | INVALID_ARGS naming pin or pad | T-SEAM-49 |
| S76 | PartMaker → CopperGeometry | call | distance between two pads | none | T-MAKER-02 |
| S77 | McpServer → McpHandler | call | answers for the project of this server | protocol error | T-SEAM-50 |
| S78 | McpHandler → AgentTools | call | definitions, dispatch(tool, args, cancel) | structured tool error | T-SEAM-50 |
| S79 | AppShell → McpHandler | call | answers for the project that is open | NO_PROJECT while none is | T-SEAM-51 |
| S80 | AppShell → AgentPort | call | open(number, key, limits, server), close | the settings show the error | T-SEAM-51 |
| S81 | agent program → AgentPort | HTTP | MCP at `/mcp`, without sessions | 401, 403, 404, 413 | T-PORT-01, T-E2E-16 |
| S82 | AgentTools → AppShell | call through the ports `Host` and `ProjectDesk` | log, state, window, projects | NOT_IN_APP, USER_BUSY, WINDOW_SILENT, UNSAVED_WORK, typed errors | T-SEAM-69, T-SEAM-70 |
| S83 | AgentTools → McpServer | call through the port `Host` | log; nothing about a window or other projects | NOT_IN_APP | T-MCP-11 |

**Repository layout**, with what release 2 adds to that of release 1. The folders have levels: a crate uses its own folder and those of lower levels, never one beside it or above it. `tests/architecture` checks that, and each new edge gets a row there.

```
crates/
  1  shared/      ids  doc-checks  flat-scene  stroke-font   (plain data and pure helpers)
     storage/
  2  documents/   electronics-model  electronics-state
  3  circuits/    netlister  circuit-checker  circuit-drafter
     geometry/    sketch-outline
     rendering/   flat-view
  4  boards/      copper-geometry  copper-filler  board-checker  board-sync
                  track-tool  placer  board-solid  fabrication-writer
     drawings/
     modeling/
  5  library/     kicad-format  part-library  part-maker
  6  session/     electronics-builder
  7  routing/     specctra  router-client  routing-jobs
  8  agent/       mcp-handler  agent-port
apps/desktop/src/features/   circuit  board  library
scripts/           fetch-libraries.ps1  fetch-router.ps1   (fixed versions, checked by hash)
```

**Wired together in:** `apps/desktop/src-tauri/src/app.rs` for the app and `crates/agent/mcp-server/src/main.rs` without a window.

**Where a change goes:**
- A new board rule: `BoardRule` in `crates/documents/electronics-state`, the rule itself in `crates/boards/board-checker`.
- Another file for manufacturers: `crates/boards/fabrication-writer`. What JLCPCB expects stands only in its module `jlcpcb`.
- A newer version of KiCad: `crates/library/kicad-format` and nothing else.
- Another router: `crates/routing/specctra` and `crates/routing/router-client`.
- A new question about the project: `crates/session/session/src/project_view`. The tool that asks it is made with `Tool::reading`.
- Something that agents learn from or do with the program around the project: `Host` in `crates/agent/agent-tools`, answered in `apps/desktop/src-tauri/src/agent_access` and in `crates/agent/mcp-server`.
- Another way in for agents: a crate in `crates/agent` that hands its requests to `mcp-handler`, opened in `apps/desktop/src-tauri/src/agent_access`.

## 4. Components

The card of each component and the seams inside a subsystem: [pcb-foundation.components.md](pcb-foundation.components.md).

## 5. Key flows

In [pcb-foundation.components.md](pcb-foundation.components.md#key-flows): an agent changes a circuit that has a board, and the router works on a board.

## 6. Security and errors

- New untrusted inputs: KiCad files, the own library, STEP files of components, results of the router, prepared shapes. Each is validated by the component that receives it, with limits for size, depth and number.
- Paths in KiCad files are never followed outside KiCad's folder of 3D shapes and the project that is opened. Agents reach only the project folder; what a headless server reads beyond that is fixed by A149.
- The router gets neutral names, a temporary folder, no network, and ends with the program that started it.
- Besides ProjectStore, only PartLibrary (its three folders) and RouterClient (its temporary folder) touch files.
- Text from KiCad files and libraries reaches agents only in data fields, and factory files only escaped (A157).
- The agents' port is the only network listener. Who may enter is decided from the head of a request, before its body is read (A258, A259).
- Errors are typed codes with their causes, as in release 1.

## 7. Decisions

| ID | Decision | Consequence |
|---|---|---|
| D34 | Release 2 covers the way from schematic to factory files | Two new kinds of documents, two checks, one export for manufacturers |
| D35 | A board is a member of assemblies; its outline can come from a sketch, and its components take part in the interference check | The geometry kernel builds boards |
| D36 | KiCad's symbols and footprints ship with allsmith; 3D shapes are read from an installed KiCad | PartLibrary; about 22 MB more in the installer |
| D37 | KiCad projects can be opened and saved | KicadFormat, checked against KiCad's own program |
| D38 | Tracks are drawn by hand and by Freerouting, which ships as a separate program | A second supervised helper process |
| D39 | Boards with up to 4 copper layers and about 300 components must work well; length-matched tracks stay out | Q6 to Q8 are set for that size |
| D40 | A connection that an agent names appears as a short wire with the net's name at each pin, and allsmith finds free places for new symbols. Drawn wires can replace the names | The name belongs to the pin, so it moves and goes with the symbol |
| D41 | Pages stand side by side, and a name means the same net on every page. KiCad's nested sheets become plain pages; a sheet used three times becomes three pages | A net is known by its name |
| D42 | The board follows the schematic at once, in the same undo step: new components lie beside the board, deleted ones disappear, tracks that led there are marked | BoardSync runs within every change of a circuit |
| D43 | A new track or via that is too close to something is refused, naming what and by how much. Tracks that get too close later are kept and marked | The same split as D23 and D14 for parts |
| D44 | A hand-drawn track follows the mouse in 45° steps and is red where it would be too close. It pushes nothing aside and looks for no way around; for a single connection the router can do that | TrackTool needs no search |
| D45 | While the router works, its board and schematic are locked and everything else can be edited. Progress is shown; it can be stopped at any time keeping what is routed; the result is one undo step | RoutingJobs reserves the board in the session |
| D46 | Missing parts come from a KiCad file, or an agent describes them as a pin list with pad sizes. A preview and tables correct the numbers; there are no drawing editors | PartMaker makes symbol and footprint |
| D47 | A component without a 3D shape is a box over its outline. Until someone enters a height, the interference check lists it as "height unknown" instead of passing it | The interference reply has a third list |
| D48 | Opening a KiCad project leaves out what allsmith does not know and lists it. It is also missing when the project is saved again | Nothing is carried along unseen |
| D49 | Factory files are refused with the list of mistakes while the check finds any. An explicit "export anyway" by the user or an agent writes them | BOARD_HAS_PROBLEMS |
| D50 | The board follows the sketch of its outline at once. What then lies outside or too close to the edge is kept and marked | The outline is worked out with every change of the sketch |
| D51 | Own parts are stored in the project and, with one click, in the user's own library. Agents can read that library but not change it. D62 has changed this: they can add new parts | A folder of KiCad files outside the project (A148, A149) |
| D52 | allsmith suggests a placement: connected components near each other, inside the outline, none overlapping, locked ones where they are. User and agents move on from there | Placer |
| D53 | Only the user accepts a violation, with a note. It then no longer blocks the factory files, and counts again when something changes at that place | Accepted violations are stored in the document and can be undone |
| D54 | After a thin first slice, KiCad boards in the case come first | B13 and B14 come before the editors |
| D55 | "Part" alone means a 3D part. What stands for a component is an electronic part: a symbol, a footprint, or both | The agents' tools are called `define_electronic_part` and `edit_electronic_part`, next to `add_part` |
| D56 | Once release 2 is committed, the structure is made easier to keep up, in this order: a quick test run; folders in an order that a test checks; stand-ins apart from what they stand in for, and one rule for curves; reading apart from changing in Session; the documents | B25 to B29. None of them changes what the app does |
| D57 | Four gaps that were left after building are closed: updates that keep files of an older router, areas whose outline crosses itself, vias without rings, names and values that cannot be moved | B30 to B33 |
| D58 | Programs can also reach the running app at an address: MCP on a port of this computer. `cad-mcp` stays as it is, and it also works without the app | The one exception to "no network listener" (Q4, A1), built in B34 |
| D59 | Parts, assemblies, drawings, circuits and boards are modes with a tab each in the menu bar, like the workspaces of Blender. The left panel lists the documents of the open mode, and below them what the open document consists of. Symbols stand under the circuits, footprints under the boards | B35. The layers and components of a board and the components of a circuit move from the right panel to the left in B37, where drawings get a list of their views. The right panel keeps details and problems. Several views side by side are D60 |
| D60 | The view can be split, as in Blender, so that a part, its drawing and a board can be seen at the same time. Each pane has a document of its own. One pane is active: the tabs, the toolbar, both side panels, tools and selection belong to it. The others show their documents, move their own camera and follow every change | B36. The lists on the left are those of the active pane |
| D61 | Agents can see everything that the user can see and lead the window: the log, what is open and selected, pictures of drawings, symbols, footprints and the window itself; open a document there, select something and bring it into view. On a board they can move several things together and change what is laid or drawn | B38 to B40. Tools reach the program around the project through one port, `Host`; a server without a window offers the part of it that it can |
| D62 | Agents can also save, create, open, reload, close and restore projects and add new parts to the own library, each within a limit: they save only what they have read; they open only projects that were open before or lie in one folder that the user has chosen, and create new ones only there; never while work is unsaved; they restore work after a crash but never discard it; they never replace a part of the own library | B41. Changes D21 (agents had no save), D51 (they could only read that library) and, for the app's port, A2 and A19 (they stayed in one project) |
| D63 | Left with the user: accepting violations (D53), files outside the project folder (A19), the settings, agent access with its port and key, and closing the app | No tools for these, and refusals say so |
| D121 | A board can also be exported for JLCPCB, which makes it and solders the parts: as a folder with the three files that its order page asks for | One export for a certain manufacturer beside the factory files, which stay as they are. B81. allsmith uploads nothing (A10) |
| D122 | A board says how thick its copper is, with one value for both outer layers and one for all inner ones, as manufacturers sell it | B82. When the outer or the inner layers of a KiCad board differ among themselves, the thinnest counts, and the list of what was left out says so |
| D123 | A board that says nothing has the usual copper, 35 µm outside and 17.5 µm inside. The settings show it, and after every export of factory files the app says what to order | No question comes before the export. All boards from before B82 are such boards |
| D124 | After the export for JLCPCB the app says which tracks and gaps are too fine for copper as thick as the board's. The files are written anyway | These are JLCPCB's numbers and no rules of the board, so its check does not know them |
| D125 | Before every export of a board for JLCPCB the user ticks in a list which parts it solders, with one line for each kind. For several boards at once see D128. The choice is the tick "In the placement list" that every part has. After the export the app names the parts that the user buys and solders | B84. The choice stays in the project, Undo takes it back, and agents and KiCad see it. The placement list of the factory files leaves the same parts out. The folder still holds exactly the three files that JLCPCB asks for |
| D127 | Several boards can be exported at once, for JLCPCB and as factory files. Before that the user ticks in a list which ones, and the project keeps the ticks, as for parts ([D126](cad-foundation.md#7-decisions)) | B87. Two more entries in the File menu. The two for the open board stay as they are |
| D128 | In the list for JLCPCB each board says how many of its parts JLCPCB solders. "Parts…" beside it opens the list of D125 for that board | So the user sees that choice before every export, without a list for each board |

## 8. Assumptions

None is open. The owner has accepted A115 to A279, A531 to A535, A539 to A549 and A587 to A594; they stand in [pcb-foundation.components.md](pcb-foundation.components.md#accepted-defaults), and the brief names those that weigh most. A new default stands here, marked ASSUMED, until the owner has confirmed it.

## 9. Build plan

**Prototypes** (throwaway, each before the slice that needs it)

| Proto | Proves | Pass | If it fails |
|---|---|---|---|
| P4 | Freerouting without a window, offline, in rounds | **Done:** F18 and F22. Rounds go on from an earlier result, a partial result is written when the time is over, no connection left the computer | |
| P5 | Boards in the kernel | **Done**, at low priority: a plate with 500 holes built, checked and turned into triangles in 1.9 s; 60 of KiCad's shapes (27 MB of STEP, 20 s to read) load from their prepared form in 0.8 s with their colours; a case compared with 300 components: 0.7 s to find the 110 that meet it by their triangles, then 16 s for the exact volumes, no pair over 0.9 s | |
| P6 | Copper areas and check in time | **Done**, on one thread at low priority: KiCad's 4-layer demo board with 7,932 track pieces filled in 0.56 s (KiCad: 5.3 s) and all distances checked in 0.02 s; the board with 37 areas filled in 0.5 s. Surfaces within 0.3 % of KiCad's, except where a rule was still missing: an area keeps its distance to the filled copper of the one above it, not to its outline, and pieces can be connected through a neighbouring area. Few corners are needed when the area is shrunk and the foreign copper grown before the only subtraction, and the result is grown back | |
| P7 | Flat view | **Done:** a board of 100,000 lines and 200,000 triangles at 1600 × 900 on an RTX 4060 Laptop GPU, 95th percentile: 5.0 ms for panning and zooming and 8.1 ms for dragging with WebGPU, 2.7 and 8.2 ms with WebGL2 | |

| ID | Slice | Components | Depends on | Done when |
|---|---|---|---|---|
| B12 | Walking skeleton: without the app, an agent takes two resistors from the library, connects them, places them on a board, lays the tracks and exports factory files; the app shows both sheets | ElectronicsModel, DocModel, Netlister, CircuitDrafter (place, connect), ElectronicsBuilder (update), CopperGeometry (groups), KicadFormat (symbols, footprints), PartLibrary (search, item), FabricationWriter (copper, holes, outline), FlatView, Renderer (flat scenes), ProjectStore (new files), Session, AgentTools, McpServer (library), AppShell, PanelsUI (tree), CircuitUI (view), BoardUI (view) | P7 | T-DOC-09, T-DOC-10, T-ELEC-01, T-NET-02, T-DRAFT-01, T-DRAFT-03, T-COPPER-03, T-COPPER-04, T-LIB-01, T-LIB-02, T-FAB-01, T-FLAT-01, T-FLAT-02, T-SESSION-27, T-PANEL-05, T-SEAM-29, T-SEAM-30, T-SEAM-31, T-SEAM-32, T-SEAM-33, T-SEAM-34, T-E2E-08 |
| B13 | Open a KiCad project and look at it, also a large one | KicadFormat (read projects), Netlister, BoardSync (names), ElectronicsModel, DocModel, CopperGeometry, FlatView, Renderer, ProjectStore (KiCad folders, journal), Session (openKicad), AppShell, PanelsUI (open), AgentTools (import, read, pictures) | B12 | T-KICAD-01, T-KICAD-02, T-KICAD-03, T-KICAD-06, T-KICAD-07, T-KICAD-08, T-KICAD-09, T-KICAD-10, T-KICAD-11, T-KICAD-12, T-KICAD-13, T-SYNC-01, T-NET-01, T-NET-03, T-NET-04, T-NET-05, T-DOC-11, T-DOC-12, T-ELEC-03, T-ELEC-09, T-COPPER-02, T-FLAT-03, T-RENDER-07, T-RENDER-09, T-RENDER-10, T-STORE-12, T-SHELL-06, T-SESSION-26, T-SESSION-29, T-SESSION-32, T-PANEL-09, T-TOOLS-10, T-TOOLS-12, T-TOOLS-14, T-SEAM-35 |
| B14 | KiCad boards in the case: 3D, joints, interference, outline from a sketch | BoardSolid, SketchOutline, ElectronicsModel (height), KernelWorker, OcctBridge, ElectronicsBuilder (outline), AssemblySolver, DrawingEngine, Renderer (repeated bodies), PartLibrary (shapes), ProjectStore (prepared shapes), Session, AgentTools (boards in assemblies), PanelsUI, ViewportUI | B13, P5 | T-SOLID-*, T-OUTLINE-*, T-ELBUILD-02, T-ELBUILD-03, T-WORKER-09, T-WORKER-10, T-WORKER-11, T-OCCT-03, T-JOINT-05, T-DRAW-07, T-LIB-05, T-STORE-13, T-RENDER-08, T-SESSION-28, T-SESSION-30, T-SESSION-33, T-SESSION-34, T-TOOLS-15, T-PANEL-06, T-VIEW-04, T-SEAM-36, T-SEAM-37, T-E2E-09 |
| B15 | Copper areas | CopperFiller, CopperGeometry (distances), ElectronicsBuilder (settle), Session | B13, P6 | T-FILL-01, T-FILL-02, T-FILL-03, T-FILL-04, T-FILL-05, T-FILL-06, T-COPPER-01, T-ELBUILD-01, T-ELBUILD-06, T-SESSION-25 |
| B16 | Board check, rules, accepted violations, complete factory files behind the gate | BoardChecker, ElectronicsBuilder (check), FabricationWriter (all files), Session (gate), PanelsUI (problems), BoardUI (accept, export) | B15 | T-DRC-01, T-DRC-02, T-DRC-03, T-DRC-04, T-DRC-05, T-DRC-06, T-DRC-07, T-DRC-08, T-ELBUILD-05, T-FAB-02, T-FAB-03, T-FAB-04, T-FAB-05, T-FAB-06, T-SESSION-22, T-SESSION-23, T-SESSION-24, T-PANEL-07, T-PANEL-08, T-BOARDUI-05, T-BOARDUI-06, T-SEAM-38 |
| B17 | Whole circuits by agent; check of the schematic; the board follows | CircuitChecker, BoardSync, CircuitDrafter, ElectronicsModel, ElectronicsBuilder, Session, AgentTools | B14, B16 | T-ERC-*, T-SYNC-02, T-SYNC-03, T-SYNC-04, T-DRAFT-02, T-DRAFT-04, T-ELEC-02, T-ELEC-04, T-ELEC-05, T-ELEC-07, T-ELEC-08, T-ELEC-11, T-SESSION-20, T-SESSION-21, T-SESSION-31, T-TOOLS-08, T-TOOLS-09, T-TOOLS-13, T-SEAM-39, T-E2E-10 |
| B18 | Draw schematics by mouse, with the library window | CircuitUI, LibraryUI (search, place), AppShell, Renderer | B17 | T-CIRCUITUI-01, T-CIRCUITUI-02, T-CIRCUITUI-03, T-LIBRARYUI-01, T-SEAM-46, T-SEAM-47 |
| B19 | Place components and draw tracks by mouse | BoardUI, TrackTool, ElectronicsModel, Session (previewTrack) | B18 | T-TRACK-*, T-BOARDUI-01, T-BOARDUI-02, T-BOARDUI-04, T-ELEC-06, T-ELBUILD-04, T-SEAM-40, T-SEAM-48, T-E2E-12 |
| B20 | Save as KiCad project; schematic as PDF | KicadFormat (write), FlatView (PDF), ProjectStore (KiCad folders), Session, AgentTools, PanelsUI (save, export) | B17 | T-KICAD-04, T-KICAD-05, T-FLAT-04, T-STORE-11, T-PANEL-10 |
| B21 | Router | Specctra, RouterClient, RoutingJobs, Session (reserve), AgentTools, McpServer, AppShell, BoardUI | B19, B20 | T-DSN-*, T-ROUTER-*, T-ROUTE-*, T-BOARDUI-03, T-TOOLS-11, T-MCP-06, T-SHELL-07, T-SEAM-41, T-SEAM-42, T-SEAM-44, T-SEAM-45, T-E2E-13 |
| B22 | Suggested placement | Placer, Session (arrange), AgentTools, BoardUI | B21 | T-PLACE-*, T-SEAM-43, T-E2E-11 |
| B23 | Own parts: described, corrected in tables, kept in the own library | PartMaker, PartLibrary (own library), KicadFormat (write a part), ElectronicsModel, Session (importPart), LibraryUI, AgentTools | B18, B20 | T-MAKER-*, T-SEAM-49, T-ELEC-10, T-LIB-03, T-LIB-04, T-LIB-07, T-LIB-08, T-LIBRARYUI-02, T-LIBRARYUI-03 |
| B24 | Installer with library and router, their licences and sources; README and guide | AppShell, PartLibrary, RouterClient, McpServer | B22, B23 | T-LIB-06, T-E2E-14 |
| B25 | Quick test run: a second or so for each crate, and nothing else has to be installed | Tests of all crates | B24 | T-ARCH-03 |
| B26 | Folders in the order in which they build on each other | All crates (place only) | B25 | T-ARCH-01, T-ARCH-02 |
| B27 | Stand-ins apart from what they stand in for; one rule for curves; the real window tested with the real app | Session, Rebuilder, ElectronicsModel, SketchOutline, CopperFiller, FlatView, Specctra, AppShell | B26 | T-ARCH-04, T-CURVE-01, T-E2E-15 |
| B28 | Reading apart from changing | Session | B27 | T-SESSION-35 |
| B29 | Code map for release 1; cards, key flows and accepted defaults of both releases in files of their own | Documents | B28 | T-ARCH-05 |
| B30 | An update keeps nothing of an older router | AppShell (installer) | B29 | T-SHELL-08 |
| B31 | Areas whose outline crosses itself are filled | CopperGeometry, CopperFiller, BoardChecker, Specctra, BoardUI | B30 | T-FILL-07 |
| B32 | Vias without rings where nothing is joined to them | ElectronicsModel, CopperGeometry, BoardChecker, TrackTool, Specctra, ElectronicsBuilder, FabricationWriter, FlatView, KicadFormat, AgentTools, BoardUI | B31 | T-COPPER-05, T-DRC-09, T-FAB-07, T-KICAD-14 |
| B33 | Names and values of components are moved by hand | ElectronicsModel, CircuitDrafter, FlatView, Session, AgentTools, CircuitUI, BoardUI | B32 | T-ELEC-12, T-DRAFT-05, T-FLAT-05, T-SESSION-36, T-TOOLS-16, T-CIRCUITUI-04, T-BOARDUI-07, T-BOARDUI-08 |
| B34 | Programs reach the running app at an address | McpHandler, AgentPort, McpServer, AppShell, PanelsUI | B33 | T-HANDLER-*, T-PORT-*, T-SHELL-09, T-SHELL-10, T-SHELL-11, T-PANEL-11, T-SEAM-50, T-SEAM-51, T-E2E-16 |
| B35 | A tab for each mode, and only its documents on the left | PanelsUI, AppShell (window) | B33 | T-PANEL-05, T-PANEL-07, T-PANEL-12, T-E2E-15 |
| B36 | Several documents side by side | AppShell (window), CircuitUI, BoardUI, PanelsUI, ViewportUI | B35 | T-SHELL-12 |
| B37 | Layers, components and views in the left panel | CircuitUI, BoardUI, DrawingUI, AppShell (window) | B36 | T-PANEL-13, T-DRAWUI-02 |
| B38 | Agents read the log and see drawings, symbols, footprints and what goes on around the project | AgentTools, DrawingExporter (picture), Session (scenes of drawings), AppShell (log, host), McpServer (log, host) | B34 | T-DRAWEXP-04, T-TOOLS-27, T-TOOLS-28, T-TOOLS-29, T-TOOLS-30, T-SHELL-23, T-MCP-11, T-SEAM-69 |
| B39 | Agents move and change what lies on a board | ElectronicsModel (motion), Session (move), AgentTools | B38 | T-ELEC-27, T-SESSION-45, T-TOOLS-31, T-TOOLS-32 |
| B40 | Agents see the window and lead it | AgentTools, AppShell (questions to the window, picture), PanelsUI | B38 | T-TOOLS-33, T-SHELL-24, T-PANEL-21, T-E2E-28 |
| B41 | Agents save, open and restore projects and add own parts | Session (save, restore), PartLibrary (add), AgentTools, AppShell (projects), PanelsUI (settings), McpServer (host) | B40 | T-SESSION-46, T-SESSION-47, T-TOOLS-34, T-TOOLS-35, T-SHELL-25, T-PANEL-22, T-SEAM-70 |
| B42 | The board check finds holes under components | BoardChecker | B41 | T-DRC-10 |
| B43 | The circuit view and the library go on working in newer web views | CircuitUI (tabs of the pages), LibraryUI (results) | B42 | T-CIRCUITUI-05 |
| B81 | Files for JLCPCB | FabricationWriter (jlcpcb), Session (export), AgentTools (export_file), AppShell (choosing the folder), BoardUI (menu, messages) | B43 | T-FAB-08, T-FAB-09, T-FAB-10, T-FAB-11, T-SESSION-89, T-TOOLS-78, T-BOARDUI-09 |
| B82 | How thick the copper is, from the settings to whoever makes the board | ElectronicsModel (copper thickness), KicadFormat (stackup), FabricationWriter (job file, jlcpcb), BoardChecker (too fine), ElectronicsBuilder (too fine), Session (export), AgentTools (set_layers, get_board, export_file), BoardUI (settings, messages) | B81 | T-ELEC-30, T-DOC-26, T-KICAD-26, T-KICAD-27, T-FAB-12, T-FAB-13, T-FAB-14, T-DRC-11, T-SESSION-90, T-TOOLS-79, T-BOARDUI-17, T-BOARDUI-18 |
| B84 | Choosing which parts JLCPCB solders | FabricationWriter (jlcpcb, jlcpcbKinds), Session (jlcpcbKinds, export), AgentTools (export_file), AppShell (question for the list), BoardUI (list, messages) | B82 | T-FAB-15, T-SESSION-91, T-TOOLS-80, T-BOARDUI-19, T-BOARDUI-20 |
| B87 | Several boards at once, for JLCPCB and as factory files | ElectronicsModel (left out of the export), DocModel (choose_for_export), ProjectStore (checkExportFolder), Session (exportAll, checkExports), AgentTools (get_model, get_board, choose_for_export), AppShell (folder, names, question about existing ones), BoardUI (menu, list, questions, messages) | B84 | T-DOC-28, T-STORE-14, T-SESSION-94, T-TOOLS-82, T-SHELL-53, T-SHELL-54, T-BOARDUI-21, T-BOARDUI-22, T-BOARDUI-23, T-BOARDUI-24 |

After every slice there is a portable build to try (D33). It brings the library along from B12 and the router from B21, each with its notice.

## 10. Risks and rollout

| Risk | Mitigation | Test |
|---|---|---|
| Factory files with a mistake: layer mirrored, areas outdated, slot missing | Compared with KiCad's files by a reader that is not ours; areas are always worked out for the exported state; errors block the export | T-FAB-03, T-SESSION-23 |
| Parts turned wrongly in the placement list, above all on the back | Compared with KiCad's list | T-FAB-05 |
| JLCPCB solders a part turned, because its drawing of the part differs from ours | The usual turn of each kind of package, a field that corrects it, and the advice to check every part in JLCPCB's preview | T-FAB-11, T-BOARDUI-09 |
| A board is made with thinner copper than it was designed for, and gets hot | The app says after every export what to order; job file and KiCad project say it as well | T-FAB-12, T-KICAD-27, T-BOARDUI-18 |
| A part is missing on the finished boards, because its tick was off and nobody noticed | The list comes before every export of a board for JLCPCB, the list of several boards says how many parts are soldered on each, and the message afterwards names those that the user solders | T-BOARDUI-19, T-BOARDUI-20 |
| Boards of one product are ordered in versions that do not fit together | All of them are exported at the same revision, nothing is written when one cannot be made, and when the disk refuses one, the message says which ones are written already | T-SESSION-94, T-STORE-14, T-SHELL-54 |
| JLCPCB changes what it sells or how fine it can etch | Its numbers stand in one place, with the day on which they were read (F112) | T-FAB-14 |
| A net joined or lost without anyone noticing | Joining is refused; every pin of all demo projects is compared with KiCad's netlist | T-SESSION-21, T-KICAD-01 |
| Something of a KiCad project is lost | Everything left out is listed; saving never writes over the original | T-KICAD-03, T-STORE-11 |
| Large boards get slow | P6 and P7 first; only what changed is worked out, sent and stored | T-ELBUILD-05, T-RENDER-07 |
| The router fails, hangs or lays tracks too close | Separate process, rounds, check before anything is taken over; drawing by hand never depends on it | T-ROUTE-05, T-SEAM-42 |
| A web page or another program uses the agents' port | Closed by default, this computer only, a key, no requests from web pages | T-PORT-02, T-PORT-03, T-PORT-04 |
| An agent saves, closes or opens something that the user did not want | It saves only what it has read, never leaves unsaved work and reaches only known projects and one chosen folder; undo still works after saving | T-SESSION-46, T-SHELL-25 |
| A picture or the log gives something away | No picture while the settings are open, no paths outside the project, never the key | T-E2E-28, T-TOOLS-27 |
| KiCad 11 changes the formats | Versions are checked; only KicadFormat knows the format | T-KICAD-06 |
| Licences: libraries (CC-BY-SA), router (GPL-3) with the Java libraries inside it | Notices and sources as for OCCT (A97, D26); the packing stops when one is missing | T-E2E-14 |
| The scope outruns one developer | Every slice is usable by itself; own parts, saving as KiCad and the suggested placement come last and can move to a later release | |

**Rollout:** a portable build after each slice, release 0.2.0 after B24. Projects of 0.1.0 are upgraded when opened and rewritten with the next save. **Rollback:** the previous version, with projects it has saved itself (A162).

## 11. Test plan and verification

312 cases in [pcb-foundation.tests.md](pcb-foundation.tests.md): 214 unit, 74 integration, 14 contract, 10 end to end. All 177 of release 1 keep passing.

- `cargo test --tests -p <crate>` while working on one crate: nothing that depends on it is compiled.
- `cargo quick` when the crate is finished: it takes less than a minute, and nothing else has to be installed.
- `cargo full`, and `npm test` in `apps/desktop`, before a slice is done.
- `npm run test:window` in `apps/desktop` after a portable build: it drives the built app in its real window, out of sight. Before a release, run it with the current web view as well (F30): unpack Microsoft's [fixed version](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) into a folder and set `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` to the one with `msedgewebview2.exe` in it.

Highest-risk cases:
- T-FAB-03: every layer of our factory files shows the same picture as KiCad's.
- T-FAB-05: places and angles in the placement list are KiCad's.
- T-KICAD-01: every pin of KiCad's demo projects is on the right net.
- T-KICAD-04: KiCad reads the same board from our files.
- T-DRC-07: our check finds what KiCad's finds.
- T-SESSION-21: two named nets never become one by accident.
- T-SESSION-23: mistakes block the factory files.
- T-ROUTE-05: a failing router costs nothing.
- T-SEAM-42: what the router lays and we take over keeps all distances.
- T-ELBUILD-05: a board of D39's size stays fast.

Contract tests need KiCad 10 on the computer. Its demo projects are the test material and are not copied into the repository.

## 12. Open questions and next steps

The owner confirmed the design and A115 to A170 on 2026-12-23, A171 to A252 on 2026-12-25, among them the router with a small Java runtime (A243), A253 to A257 on 2026-12-26, A258 to A278 on 2026-12-27, A279 and A531 to A535 on 2026-12-28, and A539 to A549 and A587 to A594 on 2026-12-30. Until version 0.2.0 is out, fields are only added to the files, so projects saved by one portable build open in the next.

All slices are built, and every row of the test specification has a test. B42 came after the first large design had shown that a hole under a component on the other side was not found, one of three blockers for production use ([section 12 of release 3](circuit-simulation.md#12-open-questions-and-next-steps)). B43 keeps the window working in web views from version 150 on (F30). B81 writes the files for JLCPCB. They agree with KiCad's own export and, for one keyboard, with JLCPCB's drawings of its parts, but nothing has been uploaded there yet. B82 says how thick the copper of a board is, and what to order. B84 lets the user choose before the export for JLCPCB which parts it solders. B87 exports several boards at once. Whether a track is wide enough for its current is a step of its own, which comes later.
