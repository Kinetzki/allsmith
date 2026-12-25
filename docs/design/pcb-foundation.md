# allsmith: circuit boards, release 2 (design)

**Status:** Agreed, built as version 0.2.0 · **Last updated:** 2026-12-26 · **Builds on:** [release 1](cad-foundation.md) · **Test spec:** [pcb-foundation.tests.md](pcb-foundation.tests.md)

Numbers continue those of release 1 (R15, Q6, D34, A115, F9, S29, B12, P4), so every ID means one thing across both documents. What release 1 says still holds unless this document changes it.

## Decision brief

**What was built:** schematics and circuit boards in the same project, the same app and the same agent access as parts, from the circuit idea to the files a manufacturer needs. The board can be put into its case, and KiCad projects can be opened and saved.

**Order:** four throwaway prototypes (P4 to P7), then 13 slices (B12 to B24). After a thin first slice come KiCad boards in the case (D54).

**Decided:** D34 to D55, all but the last in three rounds of questions (section 7).

**Accepted defaults:** A115 to A170 in section 8, confirmed on 2026-12-23. These weigh most:

- A118: a change that would join two named nets is refused until it says which name stays.
- A125: new boards have 2 or 4 copper layers. KiCad boards with up to 32 layers open, too.
- A131: open connections, components without a place and errors in the schematic all block the factory files.
- A138: the 3D shapes of used components are copied into the project.
- A141: stopping the router keeps everything up to its last finished round.
- A149: a headless server also reads three folders outside the project. This widens A2.
- A155: where a KiCad schematic and its board differ, connections come from the schematic and footprints from the board.
- A163: what release 2 leaves out.

**Defaults from review and building:** A171 to A252 in section 8, confirmed on 2026-12-25. A171 to A186 come from an independent review after the confirmation, whose other findings are corrected in place; the rest from building: KiCad's projects (A187 to A199), schematics and checks (A200 to A209), agents and window (A210 to A213, A219), boards in cases (A214 to A218, A227 to A231), tracks, rules and areas (A220 to A223, A240, A242), saving as KiCad (A224 to A226), drawing schematics (A232 to A236, A239), nets (A237, A238), placement (A241), the router program (A243), own parts (A244 to A246, A248), the tools for tracks and drawings (A247, A249).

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
| R27 | An agent can do all of this through typed tools and scripts, attached or headless, except what D51 and D53 reserve for the user |
| R28 | An agent can get a picture of a schematic or a board |
| R29 | A user can export a schematic as PDF |
| R30 | A user can have a placement of the components suggested |

Rules of release 1 that hold for the new documents too, and that the tests cite: broken items are kept and marked (R3, D14), projects are text files (R9, D19), every change can be undone (R10), stale agent edits are refused (R14, D20), a crash never loses work (Q1, A5), a failed save never damages a project (Q5), everything can be done by mouse (D12), scripts reach only their tools (D15), nothing goes to the network (A10), nothing is overwritten without asking (A13), agents stay in the project folder (A19).

| ID | Quality attribute |
|---|---|
| Q6 | On a board of D39's size with 5,000 track pieces, a change shows within 0.1 s; copper areas and check are up to date within 1 s |
| Q7 | Panning, zooming and dragging on such a board run at 60 fps |
| Q8 | A project with such a board in an assembly can be used within 5 s after opening; 3D shapes may follow |
| Q9 | The router stops within 2 s, never costs work when it fails, and makes no connection to the network |
| Q10 | KiCad reads the same nets, copper and holes from our files, and our factory files show the same picture as KiCad's |

**Non-goals (A163):** circuit simulation, impedance calculation, length-matched tracks and differential pairs (D39), several boards in one panel, IPC-2581 and ODB++, buses and nested sheets as such (D41), drawing editors for symbols and footprints (D46), tracks on the 3D plate, flexible boards, own check rules as text, macOS and Linux.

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

**Build vs. buy:** D2 settled this for the product: own app and data model, exchange with KiCad. Bought in are KiCad's libraries, Freerouting as router, and polygon operations.

**Findings in existing code**

| Finding | Consequence |
|---|---|
| Project files get no upgrade, although A24 promises it ([files.rs](../../crates/modeling/doc-model/src/files.rs)) | Upgrade in B12, before the first new kind of document |
| Every change copies the whole project, every undo step keeps a copy, and the journal repeats the full text of every changed file up to 1 GiB ([apply.rs](../../crates/modeling/doc-model/src/apply.rs), [history.rs](../../crates/modeling/session/src/history.rs)) | Unchanged documents and unchanged parts of a board are shared (A160), the journal starts again when it is large (A161) |
| After every change the window fetches the whole project ([session.ts](../../apps/desktop/src/shared/state/session.ts)) | It gets only what changed (B13) |
| A new kind of document or command silently counts as a drawing, or as nothing to rebuild ([ProjectBrowser.tsx](../../apps/desktop/src/features/panels/project/ProjectBrowser.tsx), [workshop.rs](../../crates/modeling/session/src/workshop.rs)) | Made to fail when the program is compiled, in B12 |
| Nothing runs in the background with progress and a way to stop it ([background.rs](../../apps/desktop/src-tauri/src/background.rs)) | RoutingJobs |
| The renderer knows no flat view, no repeated shapes and one colour per body ([renderer](../../crates/rendering/renderer/src)); STEP is read without colours ([exchange.cxx](../../crates/geometry/occt-bridge/cpp/exchange.cxx)) | Extended in B12 and B14 |

## 3. Architecture

**Processes:** those of release 1, plus `freerouting-cli`. The process that hosts the session starts it for one round at a time.

| Subsystem | Component | Status | Tier | Responsibility | Serves |
|---|---|---|---|---|---|
| Modeling | ElectronicsModel | new | Pure | Defines circuits, boards and their parts as documents with validated edits | R15, R17, R18, R21 |
| Modeling | ElectronicsBuilder | new | Full | Derives everything circuits and boards show from their documents | R16, R17, R19, R22, Q6 |
| Modeling | SketchOutline | new | Pure | Finds the closed outline in a sketch | R17, R26 |
| Modeling | DocModel | modified | Pure | Carries the new documents in a project | R9, R15 |
| Modeling | Session | modified | Full | Applies changes to circuits and boards like those to parts | R10, R14, R15, R23, R25 |
| Modeling | AssemblySolver | modified | Pure | Places boards by their joints | R26 |
| Circuits | Netlister | new | Pure | Works out which pins are connected | R15, R17 |
| Circuits | CircuitChecker | new | Pure | Finds electrical mistakes | R16 |
| Circuits | CircuitDrafter | new | Pure | Turns names of parts and pins into edits of a schematic | R15, R24, R27 |
| Boards | CopperGeometry | new | Pure | Answers where copper lies | R17, R19, R22 |
| Boards | CopperFiller | new | Pure | Fills areas with copper | R21 |
| Boards | BoardChecker | new | Pure | Finds broken board rules | R19, R22 |
| Boards | BoardSync | new | Pure | Carries changes of a circuit over to its board | R17 |
| Boards | TrackTool | new | Pure | Leads a track to the pointer | R19 |
| Boards | Placer | new | Pure | Suggests places for components | R30 |
| Boards | BoardSolid | new | Full | Gives a board its 3D bodies | R26, Q8 |
| Boards | FabricationWriter | new | Pure | Writes the files for manufacturers | R23, Q10 |
| Routing | Specctra | new | Pure | Translates between boards and the router's files | R20 |
| Routing | RouterClient | new | Full | Supervises the router program | R20, Q9 |
| Routing | RoutingJobs | new | Full | Leads one routing job from start to result | R20, Q9 |
| Library | KicadFormat | new | Pure | Translates between KiCad's files and our documents | R25, Q10 |
| Library | PartLibrary | new | Full | Finds symbols, footprints and 3D shapes | R24 |
| Library | PartMaker | new | Pure | Makes symbols and footprints from the lists of a data sheet | R24 |
| Rendering | FlatView | new | Pure | Draws pages and boards as flat scenes | R15, R28, R29, Q7 |
| Rendering | Renderer | modified | Full | Shows flat scenes and repeated bodies | R26, R28, Q7 |
| Geometry | KernelWorker | modified | Full | Prepares component shapes for fast loading | R26, Q8 |
| Geometry | OcctBridge | modified | Compact | Exposes the OCCT calls for that | R26 |
| Drawings | DrawingEngine | modified | Full | Draws assemblies that contain boards | R26 |
| Storage | ProjectStore | modified | Full | Keeps the new files safely | R9, R25, Q5 |
| Agent | AgentTools | modified | Full | Offers circuits and boards to agents | R27, R28 |
| Agent | McpServer | modified | Compact | Ends a routing job when its client goes away | R27, Q9 |
| Desktop | AppShell | modified | Compact | Sends the window what changed | Q6, Q7 |
| Desktop | CircuitUI | new | Compact | Edits schematics by mouse | R15, R16 |
| Desktop | BoardUI | new | Compact | Edits boards by mouse | R18, R19, R20, R21, R22 |
| Desktop | LibraryUI | new | Compact | Shows and corrects symbols and footprints | R24 |
| Desktop | PanelsUI | modified | Compact | Lists circuits, boards and their problems | R16, R22, R26 |
| Desktop | ViewportUI | modified | Compact | Names the component that was clicked | R26 |

Used unchanged: Rebuilder, SketchSolver, KernelClient, ShapeRefs, DrawingExporter, AttachChannel, ScriptSandbox, SketchUI, DrawingUI.

```mermaid
flowchart LR
  subgraph Desktop
    UI[CircuitUI / BoardUI / LibraryUI] --> SH[AppShell]
    UI --> R[Renderer]
  end
  subgraph Agent
    M[McpServer] --> AT[AgentTools]
  end
  subgraph Modeling
    S[Session] --> DM[DocModel] --> EM[ElectronicsModel]
    S --> EB[ElectronicsBuilder] --> SO[SketchOutline]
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
    SB[BoardSolid] --> SR[ShapeRefs]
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
  S --> SB --> K[KernelClient]
  S --> FW
  S --> KF
  S --> LIB
  S --> FV[FlatView]
  SH --> RJ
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

**Seams**

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S29 | DocModel → ElectronicsModel | call | validate, apply, read, write | typed error, no change | T-SEAM-29 |
| S30 | Session → ElectronicsBuilder | call | update, settle | refused or listed as a problem | T-SEAM-30 |
| S31 | ElectronicsBuilder → Netlister | call | nets(circuit) | joined names reported | T-SEAM-30 |
| S32 | ElectronicsBuilder → CopperGeometry | call | shapes, groups, open connections | none, checked input | T-SEAM-30 |
| S33 | ElectronicsBuilder → CircuitChecker | call | check(circuit, nets) | none | T-SEAM-39 |
| S34 | ElectronicsBuilder → BoardSync | call | follow(board, nets before, after) | none | T-SEAM-39 |
| S35 | BoardSync → CopperGeometry | call | groups | none | T-SEAM-39 |
| S36 | ElectronicsBuilder → CopperFiller | call | fill(area) | area empty, listed as a problem | T-SEAM-38 |
| S37 | CopperFiller → CopperGeometry | call | near, distance | none | T-SEAM-38 |
| S38 | ElectronicsBuilder → BoardChecker | call | check, checkNew | none | T-SEAM-38 |
| S39 | BoardChecker → CopperGeometry | call | near, distance | none | T-SEAM-38 |
| S40 | ElectronicsBuilder → SketchOutline | call | outline(sketch) | no outline, with the reason (A128) | T-SEAM-36 |
| S41 | KernelWorker → SketchOutline | call | outlines for extruding | step refused as today | T-SEAM-36 |
| S42 | Session → CircuitDrafter | call | names to commands | typed error, nothing drafted | T-SEAM-31 |
| S43 | Session → PartLibrary | call | item, shape, add | NOT_FOUND, LIBRARY_UNAVAILABLE | T-SEAM-31 |
| S44 | PartLibrary → KicadFormat | call | read or write a symbol or footprint | item skipped and listed | T-SEAM-31 |
| S45 | Session → KicadFormat | call | read or write a project | KICAD_UNREADABLE, no change | T-SEAM-35 |
| S46 | KicadFormat → KiCad | files | KiCad 10's formats | KiCad reports a broken file | T-KICAD-01, T-KICAD-04 |
| S47 | Session → TrackTool | call | lay(state, start, pointer) | pieces marked, nothing stored | T-SEAM-40 |
| S48 | TrackTool → BoardChecker | call | checkNew(pieces) | none | T-SEAM-40 |
| S49 | Session → Placer | call | suggest(state, components) | those without room are named | T-SEAM-43 |
| S51 | Session → BoardSolid | call | bodies(board), loadNext | box with the reason | T-SEAM-37 |
| S52 | BoardSolid → KernelClient | call | build, prepare, load | KERNEL error becomes a box or a broken board | T-SEAM-37 |
| S53 | Session → FabricationWriter | call | package(state) to bytes | error, nothing written | T-SEAM-34 |
| S54 | FabricationWriter → manufacturer | files | Gerber X2, Excellon, CSV | file refused by the factory | T-FAB-03, T-FAB-05 |
| S55 | Session → FlatView | call | page, board, pdf | none | T-SEAM-32 |
| S56 | RoutingJobs → Session | call | reserve, change, release | ROUTER_BUSY; a refused result ends the job | T-SEAM-41 |
| S57 | RoutingJobs → Specctra | call | write, read | ROUTER_BAD_RESULT | T-SEAM-42 |
| S58 | RoutingJobs → RouterClient | call | round(file, last result, seconds) | ROUTER_FAILED, last result kept | T-SEAM-42 |
| S59 | RouterClient → Freerouting | child process, files | DSN in, SES out | ended after its time, typed error | T-SEAM-42 |
| S60 | AgentTools → RoutingJobs | call | start with a revision, wait, stop | structured tool error | T-SEAM-44 |
| S61 | AgentTools → PartLibrary | call | search, item | structured tool error | T-E2E-08 |
| S62 | AppShell → RoutingJobs | call, events | start, stop, progress | error shown at the board | T-SEAM-45 |
| S63 | AppShell → PartLibrary | call | search, item, add | error shown in the window | T-SEAM-46 |
| S64 | McpServer → RoutingJobs | call | finish when the client is gone | last round kept | T-MCP-06 |
| S65 | CircuitUI → AppShell | Tauri IPC | change, scene, problems | page as the session reports it | T-SEAM-47 |
| S66 | CircuitUI → Renderer | WASM call | flat scene, camera, pick | fallback or message | T-SEAM-33 |
| S67 | BoardUI → AppShell | Tauri IPC | change, preview, scene, job | board as the session reports it | T-SEAM-48 |
| S68 | BoardUI → Renderer | WASM call | flat scene, camera, pick | fallback or message | T-SEAM-33 |
| S69 | LibraryUI → AppShell | Tauri IPC | search, item, add | error shown inline | T-SEAM-46 |
| S70 | LibraryUI → Renderer | WASM call | preview | preview empty, table works | T-SEAM-46 |
| S71 | TrackTool → CopperGeometry | call | near, distance, area at a point | none | T-SEAM-40 |
| S72 | BoardSolid → ShapeRefs | call | names of the plate's faces and edges | none | T-SEAM-37 |
| S73 | RoutingJobs → BoardChecker | call | which of the new pieces break a rule | those are left out (A142) | T-ROUTE-04 |
| S74 | RoutingJobs → CopperGeometry | call | copper of the reserved board, its nets | none | T-ROUTE-04 |
| S75 | AgentTools → PartMaker | call | make a part | INVALID_ARGS naming pin or pad | T-SEAM-49 |
| S76 | PartMaker → CopperGeometry | call | distance between two pads | none | T-MAKER-02 |

**Repository layout**, added to that of release 1. Each new edge gets a row in `tests/architecture`.

```
crates/modeling/   electronics-model  electronics-builder  sketch-outline
crates/circuits/   netlister  circuit-checker  circuit-drafter
crates/boards/     copper-geometry  copper-filler  board-checker  board-sync
                   track-tool  placer  board-solid  fabrication-writer
crates/routing/    specctra  router-client  routing-jobs
crates/library/    kicad-format  part-library  part-maker
crates/rendering/  flat-view
crates/shared/     ids  doc-checks  electronics-state  flat-scene  stroke-font   (plain data and pure helpers)
apps/desktop/src/features/   circuit  board  library
scripts/           fetch-libraries.ps1  fetch-router.ps1   (fixed versions, checked by hash)
```

### Code map

One component, one crate or one feature folder. Other folders only use what its `lib.rs` or `index.ts` gives away. "In memory" means without files, processes or network.

| Component | File | Tested alone with | Tests |
|---|---|---|---|
| ElectronicsModel | `crates/modeling/electronics-model/src/lib.rs` | nothing, plain values | `tests`, `src` |
| ElectronicsBuilder | `crates/modeling/electronics-builder/src/lib.rs` | documents built in memory, no files | `tests` |
| SketchOutline | `crates/modeling/sketch-outline/src/lib.rs` | nothing, plain values | `src` |
| DocModel | `crates/modeling/doc-model/src/lib.rs` | nothing, plain values | `tests` |
| Session | `crates/modeling/session/src/lib.rs` | a kernel, a project folder and a library that live in memory | `tests` |
| AssemblySolver | `crates/modeling/assembly-solver/src/lib.rs` | nothing, plain values | `tests` |
| Netlister | `crates/circuits/netlister/src/lib.rs` | nothing, plain values | `tests` |
| CircuitChecker | `crates/circuits/circuit-checker/src/lib.rs` | a net list from the Netlister | `tests` |
| CircuitDrafter | `crates/circuits/circuit-drafter/src/lib.rs` | the Netlister, to see that the nets stay the same | `tests` |
| CopperGeometry | `crates/boards/copper-geometry/src/lib.rs` | nothing, plain values | `tests/copper` |
| CopperFiller | `crates/boards/copper-filler/src/lib.rs` | a small board built in memory | `tests/filling` |
| BoardChecker | `crates/boards/board-checker/src/lib.rs` | a small board built in memory, its areas filled by hand | `tests/checking` |
| BoardSync | `crates/boards/board-sync/src/lib.rs` | a circuit built in memory | `tests` |
| TrackTool | `crates/boards/track-tool/src/lib.rs` | a small board built in memory | `tests` |
| Placer | `crates/boards/placer/src/lib.rs` | boards built in memory; KiCad's demo boards for the quality | `tests/suggestions` |
| BoardSolid | `crates/boards/board-solid/src/lib.rs` | a kernel that notes what it is asked; the real one for STEP files | `tests/solid` |
| FabricationWriter | `crates/boards/fabrication-writer/src/lib.rs` | a small board built in memory, and a Gerber reader that is not ours | `tests/package` |
| Specctra | `crates/routing/specctra/src/lib.rs` | a small board built in memory | `tests/exchange` |
| RouterClient | `crates/routing/router-client/src/lib.rs` | a program that plays the router; the real one for one board | `src/tests`, `tests` |
| RoutingJobs | `crates/routing/routing-jobs/src/lib.rs` | a router that is played, and a session in memory | `src/tests` |
| KicadFormat | `crates/library/kicad-format/src/lib.rs` | text of KiCad files; KiCad itself for the comparison | `tests` |
| PartLibrary | `crates/library/part-library/src/lib.rs` | a small library in a temporary folder; the shipped one for the order of what is found | `tests/library` |
| PartMaker | `crates/library/part-maker/src/lib.rs` | nothing, plain values | `tests` |
| FlatView | `crates/rendering/flat-view/src/lib.rs` | a small page or board built in memory | `tests/scenes` |
| Renderer | `crates/rendering/renderer/src/lib.rs` | scenes built in memory, drawn without a window | `tests` |
| KernelWorker | `crates/geometry/kernel-worker/src/main.rs` | the real OCCT | `tests/worker` |
| OcctBridge | `crates/geometry/occt-bridge/src/lib.rs` | the real OCCT | `tests` |
| DrawingEngine | `crates/drawings/drawing-engine/src/lib.rs` | a kernel that is played | `tests/engine` |
| ProjectStore | `crates/storage/project-store/src/lib.rs` | a temporary folder | `tests/store` |
| AgentTools | `crates/agent/agent-tools/src/lib.rs` | a session in memory and a router that is played | `tests/tools` |
| McpServer | `crates/agent/mcp-server/src/main.rs` | a client over real pipes, a project in a temporary folder | `tests/stdio` |
| AppShell | `apps/desktop/src-tauri/src/lib.rs` | the app without its window | `tests/app` |
| CircuitUI | `apps/desktop/src/features/circuit/index.ts` | a backend that is played (`src/dev`) | beside the code |
| BoardUI | `apps/desktop/src/features/board/index.ts` | a backend that is played (`src/dev`) | beside the code |
| LibraryUI | `apps/desktop/src/features/library/index.ts` | a backend that is played (`src/dev`) | beside the code |
| PanelsUI | `apps/desktop/src/features/panels/index.ts` | a backend that is played (`src/dev`) | beside the code |
| ViewportUI | `apps/desktop/src/features/viewport/index.ts` | a backend and a renderer that are played | beside the code |

**Wired together in:** `apps/desktop/src-tauri/src/app.rs` for the app and `crates/agent/mcp-server/src/main.rs` without a window.

**Where a change goes:**
- A new board rule: `BoardRule` in `crates/shared/electronics-state`, the rule itself in `crates/boards/board-checker`.
- Another file for manufacturers: `crates/boards/fabrication-writer`.
- A newer version of KiCad: `crates/library/kicad-format` and nothing else.
- Another router: `crates/routing/specctra` and `crates/routing/router-client`.

## 4. Components

For modified components only what is added.

### ElectronicsModel (new) · Pure
- **Interface:** `validate`, `apply(command)` → changed documents, INVALID_ARGS, NOT_FOUND, REFERENCE_TAKEN, LOCKED, IN_USE, LIMIT_REACHED; `read(text)` → document, CORRUPT_FILE; `write`.
- **Data:**
  - Circuit{pages, components, accepted problems}. Page{name, size, wires, labels, supply symbols, texts}. Component{reference, value, symbol, footprint, page and place of each unit, net names at pins (D40), pins marked as unused, fitted or not, on the board, in the bill of materials and in the placement list or not (A176), further fields}.
  - Board{its circuit or none, outline (own or a sketch of a part), thickness, copper layers, rules with net classes and their nets (A181), openings in solder mask and paste (A178), placement of each component with lock and moved texts, footprints without a component and the nets of their pads, tracks, vias with the layers they join, areas, texts, accepted violations}.
  - Symbol{pins with number, name, kind and place; graphics}. Footprint{pads, pads joined on purpose, graphics by layer, courtyard, height, 3D shape}. Both are the project's copies (A147). They are corrected by small edits, not replaced: one pin, the texts of a symbol, one pad, height or description of a footprint. Everything that uses the copy follows.
- Lengths are whole nanometres and y points up; tools and fields speak mm.
- Pure: no I/O.

### ElectronicsBuilder (new) · Full
- **Interface:** `update(project, changes, sketches, previous)` → state of each circuit and board with the edits that follow from the change, or NETS_WOULD_JOIN(names), RULE_BROKEN(rule, item, measured, needed); `settle(state)` → copper areas and problems.
- **State of a board:** fresh (nets, tracks, open connections) → settled (areas and problems too). A new change makes it fresh and drops a `settle` that still runs.
- **Invariants:** a state belongs to exactly one version of its documents; what a change does not touch is not worked out again; nothing is dropped because it broke (D14).
- **Failure behavior:** Pure: no I/O. An area that cannot be filled is empty and listed.
- **Concurrency:** `update` runs in the session's queue, `settle` on a second thread with data that no longer changes. **Security:** gets only validated documents within the limits of A159. **Observability:** duration of each step.
- Depends on: Netlister, CircuitChecker, BoardSync, CopperGeometry, CopperFiller, BoardChecker, SketchOutline

### SketchOutline (new) · Pure
- **Interface:** `outline(sketch, positions)` → outline and cut-outs, or why there is none (open, several, crossing). KernelWorker uses it too, so a board and an extruded part never disagree. Most of this code is part of KernelWorker today. The check for crossings is new, because there OCCT finds them. Lines and loops become types of this crate, and the worker translates them for OCCT.
- Pure: no I/O.

### DocModel (modified) · Pure
- A project also lists circuits, boards, symbols and footprints; an instance in an assembly is a part or a board. Files get schema version 2, and version 1 is upgraded when read (A24).
- Every kind of document and command has to be handled wherever kinds are told apart, or the program does not compile.
- Depends on: ElectronicsModel

### Session (modified) · Full
- **New operations** (all errors leave the state unchanged):

| Operation | Errors |
|---|---|
| change, now also with names to resolve (a library part, pins to connect, a part description) | those of ElectronicsModel, ElectronicsBuilder and CircuitDrafter; BOARD_BUSY; NOT_ALLOWED for an agent that accepts a violation |
| previewTrack(board, start, pointer, width, layer) | NOT_FOUND; changes nothing |
| lift(board, items), which gives what the window shows while they move; moveOnBoard(items, how) | LOCKED with the reference, NOT_FOUND, INVALID_ARGS for tracks, vias and pads (A221) |
| arrange(board, components) | as change |
| scene(page, board or library part), problems(document), netOf(item) | NOT_FOUND |
| openKicad(folder), importPart(KiCad file with one symbol or footprint) | KICAD_UNREADABLE, KICAD_VERSION, LIMIT_REACHED |
| export, now also KiCad folder, factory package, PDF | BOARD_HAS_PROBLEMS with the list, FILE_EXISTS, PATH_OUTSIDE_PROJECT |
| reserve(board) with the agent's revision, release, for RoutingJobs | ROUTER_BUSY, STALE_REVISION |

- **Invariants:** a circuit's change and what follows on its board are one undo step (D42); only the user accepts violations (D53); factory files always contain areas worked out for the exported state. An agent's repeated call is refused by its revision, as in release 1. The result of a routing job is the one exception: its board has been reserved since the start (A172).
- More than 7 operations is accepted: Session stays the one place that changes documents, and the components below do the work.
- **Concurrency:** areas, checks and 3D shapes are worked out beside the queue; their result counts only if the board has not changed since. A long interference check is split into requests that each stay short (A179).
- **Failure behavior:** as in release 1. **Observability:** the log also names the document kind, never contents.
- Depends on: ElectronicsBuilder, CircuitDrafter, PartLibrary, KicadFormat, TrackTool, Placer, BoardSolid, FabricationWriter, FlatView

### AssemblySolver (modified) · Pure
- Joints can sit on a board's plate. Its edges and holes are named after the outline's lines and the footprints' holes, so references survive changes as they do on parts.

### Netlister (new) · Pure
- **Interface:** `nets(circuit, symbols)` → nets with name, pins and places, and the places where two names meet.
- Pure: no I/O.

### CircuitChecker (new) · Pure
- **Interface:** `check(circuit, nets)` → problems{kind, severity, items, place, accepted}.
- Pure: no I/O.

### CircuitDrafter (new) · Pure
- **Interface:** `place(components)`, `connect(net, pins)`, `disconnect(pins)` → commands, or NOT_FOUND, AMBIGUOUS_PIN(numbers), INVALID_ARGS.
- Pure: no I/O.

### CopperGeometry (new) · Pure
- **Interface:** `shapes(board)`, `near(place, radius)`, `distance(a, b)`, `groups(net)`, `openConnections(net)`. Works on whole numbers; polygons with `i_overlay`, search with `rstar` (MIT or Apache-2.0).
- Pure: no I/O.

### CopperFiller (new) · Pure
- **Interface:** `fill(area, layer)` → polygons.
- Pure: no I/O.
- Depends on: CopperGeometry

### BoardChecker (new) · Pure
- **Interface:** `check(state)` → problems; `checkNew(pieces, state)` → the first rule each piece breaks. The refusal of a change, the red preview and the list of problems all come from here.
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
- **Interface:** `package(state, circuit)` → one zip file as bytes (A156). All text is escaped for its format.
- Pure: no I/O.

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

### KicadFormat (new) · Pure
- **Interface:** `readProject(files)` → documents, what was left out, where schematic and board differ; `writeProject(circuit, board)` → files; `readSymbols`, `readFootprint`, `writeSymbol`, `writeFootprint`; KICAD_UNREADABLE(file, line), KICAD_VERSION(found).
- Own reader for S-expressions with limits for depth, length and number. It accepts only what it knows and reports the rest (D48).
- Pure: no I/O.

### PartLibrary (new) · Full
- **Interface:** `search(text, kind, page)`, `item(kind, library, name)` → symbol or footprint, `shape(name)` → STEP bytes; for the own library `add(part, replace)`, its folder with the files that cannot be read, and `look_in(folders)`; NOT_FOUND, LIBRARY_UNAVAILABLE, FILE_EXISTS, SAVE_FAILED. Session refuses `add` for agents with NOT_ALLOWED.
- **Data:** the shipped library: one file with an index and packed blocks of about 256 KB of text, made by `scripts/fetch-libraries.ps1` from a fixed KiCad release. The own library: a folder of KiCad files (A148). KiCad's folder of 3D shapes, read only.
- **Invariants:** the shipped library and KiCad's folder are never written; an agent never changes the own library (D51).
- **Failure behavior:** shipped library missing or damaged → LIBRARY_UNAVAILABLE, everything else works; a bad file in the own library is skipped and listed.
- **Security:** names of 3D shapes are looked up inside KiCad's folder only; names of new files contain nothing that Windows forbids or treats specially. **Concurrency:** read by several threads, written by one. **Observability:** duration of searches and skipped files, not the search text.
- Depends on: KicadFormat

### PartMaker (new) · Pure
- **Interface:** `make(described part)` → symbol and footprint, or INVALID_ARGS naming the pin or pad.
- Pure: no I/O.
- Depends on: CopperGeometry

### FlatView (new) · Pure
- **Interface:** `page(circuit, page)`, `board(state, layers)` → a scene in pieces, one per layer and kind, each with a mark of its content, so that only changed pieces are sent on; `pdf(circuit)`.
- Pure: no I/O.

### Renderer (modified) · Full
- Flat scenes with lines of a width, filled polygons, layers and picking by id. Bodies that share one mesh, and a colour for each face. A scene with an index out of range or a value that is no number is rejected.

### KernelWorker (modified) · Full
- New requests: read STEP with colours and return a prepared form; load a prepared form; interference between groups instead of all bodies. A prepared form from another version is refused, and the caller sends the STEP file instead.
- Depends on: SketchOutline

### OcctBridge (modified) · Compact
- New calls: STEP with colours, writing and reading a prepared shape. Each returns `Result`. **Failure behavior:** C++ exception → `Err(message)`.

### DrawingEngine (modified) · Full
- A view of an assembly shows boards as plate and boxes (A140).

### ProjectStore (modified) · Full
- Folders `circuits/`, `boards/`, `symbols/`, `footprints/`; 3D shapes in `imports/`, their prepared forms in `.allsmith/shapes/`, which do not count as part of the project. Reading a KiCad folder; writing one with all files or none, together with a list of what was written (A224). A journal over 64 MB starts again with the current state, by writing a new file and renaming it.

### AgentTools (modified) · Full
- **New tools:** search_library, get_library_item, define_electronic_part, edit_electronic_part, add_circuit, add_board, get_circuit, edit_circuit, get_board, edit_board, arrange_board, route_board, get_problems, import_kicad, render_sheet. Extended: export_file, edit_assembly, get_model, rename_item, delete_item.
- `edit_circuit` and `edit_board` take a list of edits that apply together or not at all. Every reply to a change lists the new problems of the circuit and its board.
- `edit_electronic_part` corrects the project's copy of a symbol or footprint, with its height. `get_topology` also names the holes and edges of a board, for joints. `import_kicad` takes a project or a single part.
- `route_board` starts a job and names it, or waits for or stops the one it is given. Long replies come in pages (A166). There is no tool to accept a violation or to write the own library, and refusals say so.
- Depends on: RoutingJobs, PartLibrary, PartMaker

### McpServer (modified) · Compact
- Uses library and router when it hosts the session itself, and reads the two folders of A149 from the app's settings. **Failure behavior:** when its client goes away during a job, the last finished round is applied and saved before it ends (A145).
- Depends on: RoutingJobs

### AppShell (modified) · Compact
- Sends changed documents and changed pieces of a scene instead of the whole project; the event `job` carries progress; settings for the own library and KiCad's folder. **Failure behavior:** as in release 1.
- Depends on: RoutingJobs, PartLibrary

### CircuitUI (new) · Compact
- **Interface:** place, move, turn, mirror, delete; wires, names, supply symbols, unused pins; pages; values and footprints; export as PDF.
- **Failure behavior:** a refused change leaves the page as the session reports it, with the reason; for NETS_WOULD_JOIN it asks which name stays.
- **Security:** names are shown as text, never as HTML.
- Depends on: AppShell, Renderer

### BoardUI (new) · Compact
- **Interface:** move, turn, flip, lock; tracks and vias; areas; outline, layers, rules, texts; router, suggested placement, factory export. One folder with a group of files for each tool.
- **Failure behavior:** as CircuitUI. While the router works, editing is off and Stop is shown.
- **Security:** input is validated again by ElectronicsModel; export paths come from the system's file dialog.
- Depends on: AppShell, Renderer

### LibraryUI (new) · Compact
- **Interface:** search with preview, place, table of pins and pads, own library, import of a KiCad part.
- **Failure behavior:** errors inline; without a preview the table still works.
- **Security:** texts from libraries are shown as text, never as HTML.
- Depends on: AppShell, Renderer

### PanelsUI (modified) · Compact
- The tree shows circuits, boards, symbols and footprints. One list shows the problems of the open circuit or board; a click leads to the place, and the user can accept one with a note. Assemblies take boards, and the interference list has a third part, "height unknown".
- Opening a KiCad project, from the menu and the start page, with the list of what was left out; saving as KiCad; the schematic as PDF; the two folders of A149 in the settings.

### ViewportUI (modified) · Compact
- A click on a component shows its reference and value. Stand-in boxes look different from real shapes.

## 5. Key flows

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

## 6. Security and errors

- New untrusted inputs: KiCad files, the own library, STEP files of components, results of the router, prepared shapes. Each is validated by the component that receives it, with limits for size, depth and number.
- Paths in KiCad files are never followed outside KiCad's folder of 3D shapes and the project that is opened. Agents reach only the project folder; what a headless server reads beyond that is fixed by A149.
- The router gets neutral names, a temporary folder, no network, and ends with the program that started it.
- Besides ProjectStore, only PartLibrary (its three folders) and RouterClient (its temporary folder) touch files.
- Text from KiCad files and libraries reaches agents only in data fields, and factory files only escaped (A157).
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
| D46 | Missing parts come from a KiCad file, or an agent describes them as a pin list with pad sizes. A preview and tables correct the numbers; there are no drawing editors | CircuitDrafter builds symbol and footprint |
| D47 | A component without a 3D shape is a box over its outline. Until someone enters a height, the interference check lists it as "height unknown" instead of passing it | The interference reply has a third list |
| D48 | Opening a KiCad project leaves out what allsmith does not know and lists it. It is also missing when the project is saved again | Nothing is carried along unseen |
| D49 | Factory files are refused with the list of mistakes while the check finds any. An explicit "export anyway" by the user or an agent writes them | BOARD_HAS_PROBLEMS |
| D50 | The board follows the sketch of its outline at once. What then lies outside or too close to the edge is kept and marked | The outline is worked out with every change of the sketch |
| D51 | Own parts are stored in the project and, with one click, in the user's own library. Agents can read that library but not change it | A folder of KiCad files outside the project (A148, A149) |
| D52 | allsmith suggests a placement: connected components near each other, inside the outline, none overlapping, locked ones where they are. User and agents move on from there | Placer |
| D53 | Only the user accepts a violation, with a note. It then no longer blocks the factory files, and counts again when something changes at that place | Accepted violations are stored in the document and can be undone |
| D54 | After a thin first slice, KiCad boards in the case come first | B13 and B14 come before the editors |
| D55 | "Part" alone means a 3D part. What stands for a component is an electronic part: a symbol, a footprint, or both | The agents' tools are called `define_electronic_part` and `edit_electronic_part`, next to `add_part` |

## 8. Assumptions

| ID | Default | State |
|---|---|---|
| A115 | A project holds any number of circuits and boards; a circuit has at most one board. Deleting a circuit deletes its board in the same undo step, and assemblies that use the board are marked | accepted |
| A116 | Wires connect as in KiCad: an end on a pin or anywhere on another wire connects, a mere crossing does not. Symbols and wires lie on KiCad's 1.27 mm grid | accepted |
| A117 | References such as R1 are unique in a circuit, whether written large or small. A new component gets the first free number of its kind; one that is taken is refused | accepted |
| A118 | A net has one name. A change that would join two named nets is refused unless it says which name stays; the window asks for it | accepted |
| A119 | A net without a name gets KiCad's name after its first pin, such as `Net-(U1-PB0)` | accepted |
| A120 | Wires at the pins of a moved symbol follow at right angles. Deleting a symbol removes the short name wires at its pins; drawn wires stay | accepted |
| A121 | Hidden supply pins belong to the net of their name, as in KiCad | accepted |
| A122 | Both checks use KiCad's checks, pin table and severities, as far as they concern what allsmith knows. A supply net needs a power output or KiCad's mark PWR_FLAG. One check is added: once the circuit has a board, a component without a footprint, or with a pin that has no pad, is an error | accepted |
| A123 | Pages are A4 landscape at first. When a new symbol finds no room, a page is added | accepted |
| A124 | An agent names a pin by its number, or by its name if only one pin has it. Otherwise the refusal lists the numbers | accepted |
| A125 | New boards have 2 or 4 copper layers, and new vias go through all of them. KiCad boards with up to 32 layers and with buried vias open, too, but speed is promised only for D39's size | accepted |
| A126 | Curves are worked with as straight pieces that deviate by at most 5 µm, KiCad's value. A distance that is short by less than 1 µm is no mistake | accepted |
| A127 | Curved tracks of KiCad boards become short straight pieces. Teardrops are left out and listed | accepted |
| A128 | The sketch of a board's outline has exactly one closed outline; closed loops in it are cut-outs. While that is not so, the board has no outline and says why, and everything on it stays | accepted |
| A129 | Components without a place lie beside the board until they get one. When a component is moved, its tracks stay where they are. A locked component is moved by nobody before it is unlocked, which user and agents can do | accepted |
| A130 | Rules start with KiCad's values in mm: tracks 0.2, distance 0.2, vias 0.6 with a 0.3 hole, copper to edge 0.5, copper to hole 0.25, hole to hole 0.25, smallest hole 0.3, ring 0.1. The narrowest track is 0.1; KiCad sets no limit there. Boards are 1.6 mm thick. Where two net classes meet, the larger distance counts | accepted |
| A131 | Errors in the check of the board and of its schematic block the factory files. Open connections and components without a place are errors. Warnings block nothing | accepted |
| A132 | An accepted violation is known by its kind and the items at it. When one of them moves or changes, it counts again | accepted |
| A133 | Copper areas follow KiCad's defaults: four spokes to a pad, vias joined fully, pieces without a connection removed, the higher priority wins. Hatched areas from KiCad become solid and are listed. An area that cannot be filled is empty and listed as a problem | accepted |
| A134 | The window shows a user's change at once. Copper areas and check follow within a second and are marked as outdated until then. Agents' replies and exports wait for them, a script only at its end | accepted |
| A135 | What D43 says about distances holds for every rule that a new track or via can break: width, ring, hole, edge, keep-out area | accepted |
| A136 | The suggested placement gives the same result for the same board and takes at most 10 seconds. New components go on the front, placed ones keep their side. What finds no room stays beside the board and is named; without an outline the components form one compact block | accepted |
| A137 | A height is entered for a footprint and holds for all components with it. The box covers the body that KiCad draws on its F.Fab layer, otherwise the courtyard, otherwise the pads; without a height it is 1 mm high. A 3D shape that cannot be read also gives a box, until the project is opened again | accepted |
| A138 | 3D shapes of used components are copied into the project like imported STEP files, so it looks the same on a computer without KiCad. A form that loads faster lies in the project's private folder and can be deleted | accepted |
| A139 | The interference check compares a board with everything around it, but not its components with each other. The 3D plate has holes for pins and mounting, and shows no vias and tracks | accepted |
| A140 | The bill of materials of a device lists a board as one row. Drawings show a board as a plate with boxes | accepted |
| A141 | The router works in rounds of 20 seconds, each going on from the last. Stopping keeps everything up to the last finished round. It ends by itself when nothing is left to do, after three rounds in a row without progress, or after 10 minutes. A round that runs 10 seconds over is ended and counts as failed. If allsmith itself crashes, the job's result is lost, but no other work | accepted |
| A142 | Tracks from the router that break a rule are left out, and their connections stay open | accepted |
| A143 | The router runs with low priority on at most half of the processor cores | accepted |
| A144 | The router gets no way to the network and writes only into a temporary folder, which is removed afterwards | accepted |
| A145 | One routing job runs at a time per project. Besides board and schematic (D45), whatever else would alter the board is refused meanwhile: a change to its outline sketch, or an undo that reaches it. Closing the window asks as for unsaved work. When the client of a headless server goes away, the last finished round is kept and saved | accepted |
| A146 | An agent's call to the router returns after at most 45 seconds with the state. The router goes on, and the next call waits again | accepted |
| A147 | Used symbols and footprints are copied into the project and do not change with the library. A copy in use cannot be deleted; an unused one stays until it is deleted | accepted |
| A148 | The own library is the folder `allsmith\library` in the user's documents, unless another is chosen. Adding writes a new file and replaces one only when asked. Files that cannot be read are skipped and listed | accepted |
| A149 | A2 becomes wider: a headless server also reads the shipped library, the own library and KiCad's folder of 3D shapes, where the app's settings say they are. It still writes only inside the project | accepted |
| A150 | KiCad's folder is found where its installer puts it, the newest version first, or set in the settings | accepted |
| A151 | Files of KiCad 8, 9 and 10 can be opened; saving writes files for KiCad 10. Others are refused, naming the version they have | accepted |
| A152 | Opening a KiCad project adds its circuit, board and parts to the open project; on the start page it makes a new project first. A board without a schematic opens, too: its components then belong to the board alone | accepted |
| A153 | When several KiCad sheets use the same local name for different nets, the page's name is put in front. When one net has several names, KiCad's order decides. Buses are resolved into their nets | accepted |
| A154 | Saving as KiCad writes a new folder with project, schematic, board and parts | accepted |
| A155 | Where a KiCad board differs from its schematic, connections come from the schematic and footprints from the board, and every difference is listed | accepted |
| A156 | The factory package is one zip file: Gerber X2 for every layer, drill files for plated and other holes, placement list and bill of materials with KiCad's columns. Components marked as not fitted are missing in the last two | accepted |
| A157 | Text in CSV files that a spreadsheet would run as a formula gets an apostrophe in front | accepted |
| A158 | Schematics can be exported as PDF, one sheet for each page (R29) | accepted |
| A159 | Limits for each circuit or board: 5,000 components, 200 pages, 100,000 track pieces, 20,000 vias, 2,000 areas, everything within 1 m of the origin | accepted |
| A160 | All undo steps are kept (A5). 1,000 of them on a board of D39's size need less than 500 MB of memory | accepted |
| A161 | A journal over 64 MB starts again with the current state, so it no longer fills up. When that state alone is large, it starts again at twice its size | accepted |
| A162 | The release gets the number 0.2.0. A project it has saved cannot be opened by 0.1.0 (A24) | accepted |
| A163 | The non-goals in section 1 | accepted |
| A164 | Text on pages and boards uses KiCad's stroke font. Text in other fonts is changed to it and listed; a character it lacks appears as a box | accepted |
| A165 | Lengths on boards can be typed in mm, mil or inches and are shown in the project's unit | accepted |
| A166 | Replies to agents stay below 25,000 tokens; longer lists come in pages | accepted |
| A167 | A part described by an agent gets a box as symbol, with inputs left, outputs right, supply on top and ground below, and a footprint with a courtyard 0.25 mm around body and pads. A list that contradicts itself is refused, naming the pin | accepted |
| A168 | A reference between documents that leads nowhere, for example after files were merged by hand, is kept and listed as a problem | accepted |
| A169 | The numbers in Q6 to Q9 and in P5 to P7, and 0.2 seconds for a library search | accepted |
| A170 | The grid on boards is 0.1 mm at first and can be changed. A track ends exactly on a pad, via or track of its net that lies under the pointer, also off the grid | accepted |
| A171 | Saving as KiCad replaces a folder only when asked, and only when allsmith wrote every KiCad file in it. A folder with files from KiCad itself is always refused, so an original is never overwritten | accepted |
| A172 | Starting the router carries the agent's revision and is checked like any change. From then on the reservation of board and schematic takes the place of that check, so other edits do not make the result stale. `route_board` names the job; waiting and stopping use that name, and the result can be read until the next job starts | accepted |
| A173 | A running job counts as unsaved work whenever a project is left: closing the window, opening another project, reloading. When the call or connection of an attached agent ends, the job goes on. Switching agent access off works like Stop | accepted |
| A174 | A symbol or footprint counts as already copied into the project only when its content is the same. Another content under the same name becomes a second copy with a number | accepted |
| A175 | The router works on whole nets: all with open connections, or the chosen ones. A net with a copper area is handed over as a plane on that layer, as KiCad does. Components without a place are left out and named | accepted |
| A176 | A component also says whether it belongs on the board, in the bill of materials and in the placement list, and a footprint which of its pads are joined on purpose. Violations that were accepted in KiCad are listed when a project is opened, but not taken over: the user accepts them again (D53) | accepted |
| A177 | When a KiCad board is read, ends of its edge up to 0.01 mm apart are joined. Edge lines inside a footprint belong to the board's outline, on new boards too | accepted |
| A178 | On new boards the openings in solder mask and solder paste have the pad's size, and vias are covered by solder mask, as in KiCad. The board and each pad can set other margins. Further fields of the components become columns of the bill of materials | accepted |
| A179 | The interference check runs in portions, so that no request comes near the kernel's 30 seconds. An edit waits at most for the portion or the one 3D shape that is being worked on | accepted |
| A180 | An interference check and an export to STEP or STL wait up to 45 seconds for 3D shapes that are still loading, then go on with boxes and name those components. STEP and STL contain the plate, the shapes and the boxes whose height is known; the others are left out and named | accepted |
| A181 | The board keeps the net class for each net by name, and it goes along when the net is renamed. KiCad's name patterns become the nets they match when a project is opened | accepted |
| A182 | In a KiCad schematic, a single straight wire from a pin to a name is read as a name at the pin (D40) and keeps its length | accepted |
| A183 | Changing a name at one pin or wire changes only that one; renaming a net is an action of its own. Making a laid track or via wider counts as laying it (D43). Laid tracks and vias are not dragged, but deleted and laid again. While a component is dragged, it and its connection lines follow as a picture, everything else at the drop | accepted |
| A184 | 3D shapes show the colours of their STEP file | accepted |
| A185 | A single KiCad file with a symbol or a footprint can be taken into the project, by an agent only from inside the project folder. In a described part, one number can stand on several pads, and those may lie on top of each other | accepted |
| A186 | Agents may also export factory files as .zip and KiCad projects as a new folder. This widens A62 | accepted |
| A187 | Pages may be up to 2 m wide and high, because KiCad's A0 has 1,189 mm. Boards keep the 1 m of A159 | accepted |
| A188 | An opened KiCad board gets its origin where KiCad puts that of the factory files, if one is set there, otherwise at the lower left corner of its edge | accepted |
| A189 | A footprint on a KiCad board belongs to the component it names by KiCad's id, otherwise to the one with its reference. Every other footprint belongs to the board alone and is listed, unless KiCad marks it as existing only on the board | accepted |
| A190 | An opened schematic stays on the 1.27 mm grid: a page's lower edge is taken at the last grid line of KiCad's page, and saving as KiCad turns that around. Schematics from the preview of KiCad 8 (format 20230819) are read too, because one of KiCad's own demo projects has one | accepted |
| A191 | Several numbers that KiCad writes for one pin, such as `[1,15,38]`, become several pins at the same place, which are drawn as one | accepted |
| A192 | A click on a page or board chooses what lies on top under the pointer and is at least 24 pixels wide, then the nearest thin line within 4 pixels, then larger things below | accepted |
| A193 | A text on a layer of the back reads right from the back. Texts of a footprint never stand on their head, as in KiCad | accepted |
| A194 | A net of KiCad's top sheet loses the slash in front of its name, unless another net already has the name without it | accepted |
| A195 | On an opened KiCad board, a filled zone on a layer without copper becomes a filled drawing, a track's own opening in the solder mask a drawing on that mask, a via with several sizes gets the largest, and copper islands below a chosen size count as always removed. Each of these is listed | accepted |
| A196 | An area that is connected to nothing at all stays filled, as in KiCad, so that a new area can be seen. Otherwise its pieces without a connection are removed | accepted |
| A197 | A KiCad file that goes on after its last closing bracket is refused with the line, because everything after it would be lost. Boards from the previews of KiCad 9 (format 20231007) are refused as well. What only goes beyond allsmith's own limits costs just that item, which is listed; a text of more than 1,000 characters costs its whole footprint | accepted |
| A198 | In an opened schematic, wires that lie on each other are connected, as in KiCad's editor. A net with several names keeps one of them by KiCad's rules, and the others are listed. If it has different global names on different pages, the first page wins. A hidden supply pin that meets another supply through a sheet joins both nets and is listed (A121). With several top-level sheets, pages and nets whose names clash get the name of their top-level sheet in front | accepted |
| A199 | On an opened KiCad board, pads without a number keep a net only if all of them in the footprint share it, and copper areas inside a footprint become areas of the board. Both are listed. Only 3D shapes from KiCad's own folder are taken; hidden ones and those from elsewhere are listed | accepted |
| A200 | A pin number that a symbol shows in several places, and that is wired to different nets there, belongs to the first of them and is an error | accepted |
| A201 | When an agent connects a pin, the net's name is put at the end of a short straight wire. If the usual 2.54 mm would touch something, other lengths are tried, and if none fits, it is refused. So are pins that must stay unconnected. Disconnecting takes back only such names: a pin held by a drawn wire, a supply symbol or another pin is refused with the reason | accepted |
| A202 | Giving a net the name of another one needs the explicit wish to join both. A net whose name comes from hidden supply pins cannot be renamed. When a net is split, the new part starts with the net class of the old one, and footprints without a component go along with the copper they touch | accepted |
| A203 | Deleting a page also deletes its components, unless a further unit of the component stands on another page. The only page of a schematic cannot be deleted | accepted |
| A204 | The checks list a mistake once: an open pin is not also "not driven", and two items that are too close in several places are listed where it is worst. At most 500 of a kind are listed, and the last entry says how many more there are | accepted |
| A205 | Which findings are only warnings follows KiCad; an area that stays empty is one, too. A component sticks out of the board only when copper of its pads does, so a connector's body may reach over the edge. Drawings on KiCad's layer Margin are only drawn, and print over pads and thin bridges of solder mask are not checked | accepted |
| A206 | Agents can neither accept a violation nor take one back, nor bring accepted ones along with a new schematic or board. A refused export names the first 20 violations and their number. A board without an outline gives no factory files, whatever was accepted | accepted |
| A207 | Only a change that lays a track or via is refused for breaking a rule (D43). A track that only gets another net's name because the schematic changed is not laid. Opening, undoing and bringing in a KiCad project are never refused for that reason, and names that already met at one net in an opened project may go on meeting | accepted |
| A208 | An outline, area or keep-out whose line crosses itself more than 1,000 times is refused as too tangled to work out its inside | accepted |
| A209 | In the factory files, components that are not fitted keep their pads and print, as in KiCad, and are only missing in the placement list. An unplated hole keeps a ring of copper when its pad is wider than the hole | accepted |
| A210 | For an agent, a copper area without an outline of its own covers the rectangle around the whole board. A new net class starts with the values of `Default`, and a net that is given to a class leaves its former one. New texts lie on the front print and are 1 mm high | accepted |
| A211 | A reply to an agent's change names up to 10 new problems and counts them all; the whole list is a question of its own. Pictures of a board for agents wait until its copper areas are current | accepted |
| A212 | The window shows the first 50 problems of each rule and a button for the rest, and accepted ones in a closed section. That areas and checks are being updated is only said after 0.3 seconds. When the factory files are kept back, the window offers to show the problems, to export anyway or to cancel | accepted |
| A213 | Opening a KiCad project from the start page asks first for the folder of the new allsmith project, then for KiCad's file. The list of what was left out or did not fit appears only when there is something in it, and the schematic is shown first | accepted |
| A214 | A sketch that a board follows has the board's coordinates and may reach 1 m from its origin. Choosing a sketch that gives no outline is refused. One that stops giving it later leaves the board without an outline, with the reason in the list of problems, and everything on the board stays (A128) | accepted |
| A215 | A joint finds the side of a board by its place: a side stays the same while it does not move, also when it is drawn in other pieces. Sides and holes that belong to a footprint move with it. A side or hole that was changed counts as gone, and its joints are marked | accepted |
| A216 | The plate of a board begins at z = 0 and is as thick as the board. Components stand 0.05 mm off its surface, as in KiCad's STEP export. Components that are not fitted or have no place yet get no body. A footprint without a 3D shape gets a box only when it is in the bill of materials or the placement list or has a height, so mounting holes and logos get none | accepted |
| A217 | When one of several 3D shapes of a component is missing, the whole component is a box. A hole that touches the board's edge, a cut-out or another hole is left out of the 3D plate and counted | accepted |
| A218 | Deleting a board or its schematic leaves its places in assemblies, marked as missing, as with a deleted part. An instance without a name of its own takes the board's name | accepted |
| A219 | A search in the library finds the parts in which every word occurs, in the name, the description or the keywords. A name that fits exactly comes first, then names that begin like the search, then the others: the more of the words their name has, the earlier. A whole word counts more than the beginning of one, and that more than a part inside one, so `resistor 0603` finds `R_0603_1608Metric` first | accepted |
| A220 | A hand-drawn track belongs to the net of what it begins at: a pad, via, track, copper area or drawing. If it begins at nothing, it gets the net of what it ends at. Things on the chosen layer come first, then those on the other layers that are shown. A new via goes through the whole board. What only breaks a rule that counts as a warning, such as two holes too near to each other, is refused as well | accepted |
| A221 | Several things on a board that are moved, turned or flipped together keep their places to each other: they turn around the middle of them, one thing alone around its own place. If one of them is locked, none of them moves, and the locked one is named | accepted |
| A222 | The rules of a board also hold how many spokes must at least join a pad to its copper area: 2 at first, KiCad's value. A pad that fewer of them reach is listed as a problem. Tracks and vias that lead from the pad into the area count too, on whatever layer they lie, as in KiCad | accepted |
| A223 | Curved tracks from KiCad are split into pieces that stay within 0.9 µm of the curve, closer than other curves (A126). A track that just keeps its distance in KiCad would otherwise count as too near here | accepted |
| A224 | A folder saved as KiCad also holds `allsmith-export.json`, which names its files and their content. The folder can be replaced (A171) as long as everything in it is as that list says, so not once KiCad has opened it and written files of its own. An empty folder counts as new | accepted |
| A225 | A project saved for KiCad has its further schematic pages as sheets inside the first page. Every symbol and footprint goes into the project's own KiCad library; where it was copied from stays in its keywords as `copied from Device:R`, and is taken from there when the project is opened here again. The files name `allsmith` as the program that wrote them. What no file or net of KiCad can be called gets another name there: brackets and signs that Windows forbids are replaced, and a number keeps two of them apart. Everything that KiCad has no place for is listed after saving, such as changed names, references without a number at the end and accepted problems | accepted |
| A226 | KiCad's schematics count in steps of 100 nm. Things on a finer grid move by up to 50 nm when saved as KiCad, and are listed | accepted |
| A227 | What only the project knows about a footprint, its height (A137) and its copies of the 3D shapes (A138), does not make it another footprint: adding the same one from the library again takes the project's copy. A height that is entered holds for all components with that footprint and is one undo step | accepted |
| A228 | In an interference check, components without a 3D shape and without a height are not compared but listed by their reference, and so are boards without a usable outline. A change waits at most 5 s for such a check, which then goes on. Drawings and pictures of assemblies for agents wait up to 45 s for 3D shapes, like exports (A180) | accepted |
| A229 | A board has faces and edges to join to only while it stands in an assembly. A joint keeps to its hole or side while the component, hole or sketch line it belongs to exists. A side of an outline that was drawn on the board or came from KiCad loses its name when it changes; the joint is marked then. A sketch line that is drawn anew is another line | accepted |
| A230 | Boards are shown with a green plate, blue-grey boxes for components of known height and orange boxes for those of unknown height. In STEP and STL files a component is called `<board>/<reference>` | accepted |
| A231 | A 3D shape from a STEP file is refused with a scale outside 0.000001 to 1,000,000 or with more than 10,000 solids. Other files that it names are never opened, only counted. Slightly invalid solids are repaired. Faces that cannot be shown are still compared. A shape that takes longer than 30 s to read is a box until the project is opened again | accepted |
| A232 | Selecting on a schematic: a rectangle replaces the selection, and also takes what it only touches when drawn to the left. Clicking a pin selects its component. One thing turns around its own place, several around the grid point nearest their middle. A drop where nothing changed is no undo step, and nothing can be moved while a change is still under way | accepted |
| A233 | Drawing wires: a wire bends horizontally first, `/` turns that around and stays chosen, Enter ends it at the pointer, a second click on its start abandons it. Names and supply symbols go to the pin or wire under the pointer, also off the grid. Another page keeps the new thing in the hand but drops a wire that was begun | accepted |
| A234 | When a wire would join two named nets, the window asks which name stays, and Cancel is chosen first. Marks such as PWR_FLAG are not offered as names | accepted |
| A235 | A new circuit is called "Circuit N" and has one page of 297 x 210 mm. A new page is as large as the last one and opens at once. Deleting a page asks only when components stand on it, and says how many stand on no other page | accepted |
| A236 | Pages and boards show at most 50 selected things in the details, and the first 100 pins of a component with a button for the rest. Every dialog gives the focus back when it closes | accepted |
| A237 | A pin that is drawn in several places is one pad. When these places lie on different nets, the pad gets the first, and each further one is an error | accepted |
| A238 | When a net is split, each group of copper goes to the net of most of its pads. Copper without a pad stays with the part that keeps the name. A new part gets the net class of the old net | accepted |
| A239 | A single symbol in the library is shown with `U?` and a footprint with `REF**`, as in KiCad. Pad numbers are white and lie above all layers | accepted |
| A240 | Copper areas stay out of the whole box around a text, and the spokes of a pad end at its hole, as in KiCad. The corners of that box are rounded by the distance | accepted |
| A241 | A suggested placement puts a component near those it is drawn next to on the page, such as a capacitor beside its chip | accepted |
| A242 | A distance or width that a rule, a net class, a pad or a copper area asks for is at most 100 mm | accepted |
| A243 | The router ships as Freerouting's Java archive with a cut-down OpenJDK (GPL-2 with Classpath exception), not as its ready-made program, whose terms do not fit GPL-3 (F14). `scripts/fetch-router.ps1` builds both parts from fixed versions. That takes about 27 MB of the installer instead of 17 MB, and each round starts about 2 s later. It runs with the priority "below normal". Java does not start from a folder whose path has characters outside the system's code page, such as `Łukasz` on a Western Windows; the user is then asked to move allsmith | accepted |
| A244 | In the folder of the own library, parts that were added lie in `Own.kicad_symdir` and `Own.pretty`, one file each, so KiCad can use the folder, too. Libraries that the user puts there are found as well. One that is called like a shipped library is skipped and listed, so that a name never means two parts | accepted |
| A245 | A part that was described or taken from a file is called `Own:` and its name, in the project as well as in the own library. A KiCad file with several symbols gives all of them in one step, at most 100. A name that the project has already is refused | accepted |
| A246 | In a described part, pins and pads belong together by their numbers, and each pin needs a pad. Pins that are neither input, output nor supply stand on the shorter side. The outline of the body is printed where no pad is in the way, with a dot at the first pin. A hole as large as its pad has no copper and belongs to no pin | accepted |
| A247 | While a track is drawn, V and the keys for layers put a via where it changes sides. Backspace takes back the last pieces only when they are the user's latest step, otherwise it says so. A width that is typed stays for this board until the project is closed. What a rule forbids is bright red with a white cross | accepted |
| A248 | A symbol that is added to the own library takes the footprint that it proposes along, if that is an own part which the library lacks. The library notices by itself when files in its folder change, and reads at most 5,000 of them. A server without a window learns at its start which folders the user has chosen | accepted |
| A249 | A new text, drawing or footprint without a component goes on the layer on top. When that is the edge, or none is, it goes on the front print. Texts stand centred at the pointer, 1 mm high with a 0.15 mm pen, and on the back they are read from behind. New footprints have no reference and no value until someone types them. By hand, copper can only get a net that the board has, and pads only at footprints without a component | accepted |
| A250 | A height typed at a component in an assembly belongs to its footprint, so the field says how many components it changes, in all circuits and also those without a component. A height of 0 means that nothing stands there, so the component gets no box and is not listed. A selected component is let go when it loses its place or is no longer fitted. "Stop following and keep the edge" turns the edge from a sketch into the board's own shapes. An edge drawn in place of one from a sketch keeps its cut-outs. An export names what is missing in the file, such as components without a known height | accepted |
| A251 | "Suggest places" places all components without a place when none is selected, otherwise the selected ones, also those that have a place already. What finds no better room stays where it was. Its note offers Undo until something else changes. While the router works, things can still be selected and looked at, but board, schematic and edge are read only and say why. Its result is told until the user closes it, also when an agent started it. A failed router also warns when another document is open | accepted |
| A252 | "Save as KiCad project" saves a circuit together with its board, whichever of the two is open, also when the board check finds errors. When a folder is refused, the question stays open until another one is taken or the user cancels. What KiCad has no place for is listed afterwards. The settings show the folder of the own library and that of KiCad's 3D shapes, and each can be set back to the usual one. A symbol or footprint that nothing in the project uses can be deleted | accepted |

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
| B15 | Copper areas | CopperFiller, CopperGeometry (distances), ElectronicsBuilder (settle), Session | B13, P6 | T-FILL-*, T-COPPER-01, T-ELBUILD-01, T-ELBUILD-06, T-SESSION-25 |
| B16 | Board check, rules, accepted violations, complete factory files behind the gate | BoardChecker, ElectronicsBuilder (check), FabricationWriter (all files), Session (gate), PanelsUI (problems), BoardUI (accept, export) | B15 | T-DRC-*, T-ELBUILD-05, T-FAB-02, T-FAB-03, T-FAB-04, T-FAB-05, T-FAB-06, T-SESSION-22, T-SESSION-23, T-SESSION-24, T-PANEL-07, T-PANEL-08, T-BOARDUI-05, T-BOARDUI-06, T-SEAM-38 |
| B17 | Whole circuits by agent; check of the schematic; the board follows | CircuitChecker, BoardSync, CircuitDrafter, ElectronicsModel, ElectronicsBuilder, Session, AgentTools | B14, B16 | T-ERC-*, T-SYNC-02, T-SYNC-03, T-SYNC-04, T-DRAFT-02, T-DRAFT-04, T-ELEC-02, T-ELEC-04, T-ELEC-05, T-ELEC-07, T-ELEC-08, T-ELEC-11, T-SESSION-20, T-SESSION-21, T-SESSION-31, T-TOOLS-08, T-TOOLS-09, T-TOOLS-13, T-SEAM-39, T-E2E-10 |
| B18 | Draw schematics by mouse, with the library window | CircuitUI, LibraryUI (search, place), AppShell, Renderer | B17 | T-CIRCUITUI-*, T-LIBRARYUI-01, T-SEAM-46, T-SEAM-47 |
| B19 | Place components and draw tracks by mouse | BoardUI, TrackTool, ElectronicsModel, Session (previewTrack) | B18 | T-TRACK-*, T-BOARDUI-01, T-BOARDUI-02, T-BOARDUI-04, T-ELEC-06, T-ELBUILD-04, T-SEAM-40, T-SEAM-48, T-E2E-12 |
| B20 | Save as KiCad project; schematic as PDF | KicadFormat (write), FlatView (PDF), ProjectStore (KiCad folders), Session, AgentTools, PanelsUI (save, export) | B17 | T-KICAD-04, T-KICAD-05, T-FLAT-04, T-STORE-11, T-PANEL-10 |
| B21 | Router | Specctra, RouterClient, RoutingJobs, Session (reserve), AgentTools, McpServer, AppShell, BoardUI | B19, B20 | T-DSN-*, T-ROUTER-*, T-ROUTE-*, T-BOARDUI-03, T-TOOLS-11, T-MCP-06, T-SHELL-07, T-SEAM-41, T-SEAM-42, T-SEAM-44, T-SEAM-45, T-E2E-13 |
| B22 | Suggested placement | Placer, Session (arrange), AgentTools, BoardUI | B21 | T-PLACE-*, T-SEAM-43, T-E2E-11 |
| B23 | Own parts: described, corrected in tables, kept in the own library | PartMaker, PartLibrary (own library), KicadFormat (write a part), ElectronicsModel, Session (importPart), LibraryUI, AgentTools | B18, B20 | T-MAKER-*, T-SEAM-49, T-ELEC-10, T-LIB-03, T-LIB-04, T-LIB-07, T-LIB-08, T-LIBRARYUI-02, T-LIBRARYUI-03 |
| B24 | Installer with library and router, their licences and sources; README and guide | AppShell, PartLibrary, RouterClient, McpServer | B22, B23 | T-LIB-06, T-E2E-14 |

After every slice there is a portable build to try (D33). It brings the library along from B12 and the router from B21, each with its notice.

## 10. Risks and rollout

| Risk | Mitigation | Test |
|---|---|---|
| Factory files with a mistake: layer mirrored, areas outdated, slot missing | Compared with KiCad's files by a reader that is not ours; areas are always worked out for the exported state; errors block the export | T-FAB-03, T-SESSION-23 |
| Parts turned wrongly in the placement list, above all on the back | Compared with KiCad's list | T-FAB-05 |
| A net joined or lost without anyone noticing | Joining is refused; every pin of all demo projects is compared with KiCad's netlist | T-SESSION-21, T-KICAD-01 |
| Something of a KiCad project is lost | Everything left out is listed; saving never writes over the original | T-KICAD-03, T-STORE-11 |
| Large boards get slow | P6 and P7 first; only what changed is worked out, sent and stored | T-ELBUILD-05, T-RENDER-07 |
| The router fails, hangs or lays tracks too close | Separate process, rounds, check before anything is taken over; drawing by hand never depends on it | T-ROUTE-05, T-SEAM-42 |
| KiCad 11 changes the formats | Versions are checked; only KicadFormat knows the format | T-KICAD-06 |
| Licences: libraries (CC-BY-SA), router (GPL-3) with the Java libraries inside it | Notices and sources as for OCCT (A97, D26); the packing stops when one is missing | T-E2E-14 |
| The scope outruns one developer | Every slice is usable by itself; own parts, saving as KiCad and the suggested placement come last and can move to a later release | |

**Rollout:** a portable build after each slice, release 0.2.0 after B24. Projects of 0.1.0 are upgraded when opened and rewritten with the next save. **Rollback:** the previous version, with projects it has saved itself (A162).

## 11. Test plan and verification

209 cases in [pcb-foundation.tests.md](pcb-foundation.tests.md): 140 unit, 52 integration, 10 contract, 7 end to end. All 166 of release 1 keep passing.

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

The owner confirmed the design and A115 to A170 on 2026-12-23, and A171 to A252 on 2026-12-25, among them the router with a small Java runtime (A243). Until version 0.2.0 is out, fields are only added to the files, so projects saved by one portable build open in the next.

All slices are built, and every row of the test specification has a test.
