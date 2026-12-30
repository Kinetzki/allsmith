# allsmith: AI-drivable CAD, release 1 (design)

**Status:** Agreed, built as version 0.1.0 · **Last updated:** 2026-12-30 · **Details:** [cad-foundation.components.md](cad-foundation.components.md) · **Test spec:** [cad-foundation.tests.md](cad-foundation.tests.md)

## Context

The goal is a production-grade desktop app that creates 3D models and KiCad-style PCB designs, usable by AI coding agents (Claude Code, Codex) over MCP. Release 1 is the 3D CAD half plus MCP. PCB design is release 2, built on the same core and designed in [pcb-foundation.md](pcb-foundation.md).

## Decision brief

**Release 1:** parametric parts, joint-based assemblies and 2D drawings, on Windows, open source (GPL-3). Agents work through typed MCP tools and sandboxed JavaScript, attached to the running app or with no window.

**Order:** 3 throwaway prototypes (P1–P3), then 11 slices (B1–B11), each usable. B86 came after release 3 and exports several parts as STL files at once (D126). B88 shows the 3D model beside the lists of what is exported (D129).

**Top risks**
- Face and edge references break across rebuilds, the classic parametric CAD problem.
- OCCT decides what can be built. A shape it cannot handle, or handles wrongly, can only be refused or worked around.
- Full CAD is a very large scope for one developer with agents; slices keep it shippable.

## 1. Requirements

| ID | Requirement |
|---|---|
| R1 | A user can create and edit 2D sketches with geometric constraints and dimensions |
| R2 | A user can build a part from an editable ordered feature list: extrude, revolve, sweep, loft, fillet, chamfer, shell, hole, pattern, mirror, boolean |
| R3 | When an edit breaks a later step, the edit is kept and the broken and dependent steps are marked with a reason |
| R4 | A user can view the model in 3D and select faces and edges |
| R5 | A user can assemble parts with rigid, revolute, slider, cylindrical and planar joints |
| R6 | A user can check an assembly for interference and list its bill of materials |
| R7 | A user can make dimensioned 2D drawings and export PDF or DXF |
| R8 | A user can import STEP and export STEP or STL, also an STL file for each of several parts at once |
| R9 | A user can save and reopen a project as a folder of text files |
| R10 | A user or agent can undo and redo every change, one action per step |
| R11 | An agent can read and change designs through typed MCP tools, attached or headless |
| R12 | An agent can run JavaScript against the design commands with no file, network or process access |
| R13 | An agent can get a rendered image of the model, with or without the app |
| R14 | An agent change based on an out-of-date revision is rejected |

| ID | Quality attribute |
|---|---|
| Q1 | A kernel crash or hang never loses the document or closes the app |
| Q2 | 60 fps orbit at 200 parts and 2 million triangles (A9) |
| Q3 | A typical edit rebuilds under 1 s; a kernel call is killed at 30 s (A9) |
| Q4 | Agent access is local and opt-in (A1). The only network listener is the agents' port of release 2 (D58), closed until the user opens it |
| Q5 | An interrupted or failed save never corrupts a project |

**Non-goals:** PCB and schematics (release 2, which brings geo/clipper2), sheet metal, surfacing, FEA, CAM, constraint mates, motion simulation, macOS and Linux, cloud or collaboration.

**Constraints:** Tauri 2, Rust, wgpu, OCCT, TypeScript/React, MCP; GPL-3; solo developer with AI agents; Windows first, portable code.

## 2. Verified facts and build vs. buy

| ID | Fact | Consequence |
|---|---|---|
| F1 | `opencascade-sys` has OCCT calls whose C++ exceptions abort the process. On OCCT 8 `Standard_Failure` derives from `std::exception` ([report](https://github.com/ferrocad/ferrocad/issues/2), the author's account) | Own `cxx` bridge on OCCT 8.0.x, every call returns `Result`; kernel in its own process |
| F2 | No official Tauri wgpu example; native wgpu under WebView2 has blending and flicker reports ([tauri#9220](https://github.com/tauri-apps/tauri/issues/9220)) | Render wgpu (WASM) inside the web view; prove it in P1 |
| F3 | `rmcp` 3.17 (official Rust MCP SDK) supports stdio | MCP server in Rust, sharing the core |
| F4 | `kcl-ezpz` 0.2.18 (MIT) solves the needed 2D constraints; no over-constraint report, only unsatisfied ones | Use it behind our own solver interface; contradictions surface as unsatisfied |
| F5 | `rquickjs` 0.15 has memory, stack and interrupt limits; QuickJS marks MSVC experimental ([docs](https://docs.rs/crate/rquickjs/latest)) | P3; fall back to Boa |
| F6 | Tauri can return raw bytes with `tauri::ipc::Response` ([docs](https://v2.tauri.app/reference/javascript/api/namespacecore/)) | Meshes cross to the web view as binary |
| F7 | OCCT 8.0.2 ships official MSVC binaries with SHA-256 checksums | `scripts/fetch-occt.ps1` installs them into `.deps/`; CMake is not needed |
| F8 | `kernel-worker`, `cad-mcp` and OCCT's libraries need Microsoft's Visual C++ runtime ([download](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist)), at least 14.44, the newest toolset that one of them was linked with | The installer checks for it (D25). Building the installer stops when a file needs a newer one |

**Build vs. buy (D2: build).** [SolidCraft](https://github.com/tangency-labs/solidcraft) (MIT/Apache, Rust, built-in MCP, created Oct 2026), FreeCAD with [freecad-mcp](https://github.com/neka-nat/freecad-mcp), KiCad with community MCP servers, and Fusion already cover parts of this. SolidCraft is worth reading for its MCP tool design and sketch crate.

## 3. Architecture

**Processes**

| Process | Contains |
|---|---|
| `desktop` (Tauri) | Core session, agent pipe listener; web view with React and the wgpu WASM renderer |
| `kernel-worker` | OCCT; spawned by whichever process hosts the core |
| `cad-mcp` | MCP over stdio; forwards to the app, or hosts the core itself |

The last two ship as Tauri sidecars.

| Subsystem | Component | Status | Tier | Responsibility | Serves | File | Tested alone with |
|---|---|---|---|---|---|---|---|
| Documents | DocModel | new | Pure | Defines documents and validates commands | R1, R2, R9 | `crates/documents/doc-model` | nothing, plain values |
| Session | Session | new | Full | Owns the open project and applies each change as one undoable transaction | R3, R10, R14 | `crates/session/session` | a kernel, a project folder and a library that live in memory |
| Modeling | Rebuilder | new | Full | Replays features and records each one's status | R2, R3 | `crates/modeling/rebuilder` | a kernel that is played |
| Modeling | SketchSolver | new | Pure | Solves sketch constraints | R1 | `crates/modeling/sketch-solver` | nothing, plain values |
| Modeling | AssemblySolver | new | Pure | Turns joints into part positions | R5 | `crates/modeling/assembly-solver` | nothing, plain values |
| Drawings | DrawingEngine | new | Full | Derives 2D views and dimension values from the model | R7 | `crates/drawings/drawing-engine` | a kernel that is played |
| Drawings | DrawingExporter | new | Pure | Encodes a sheet as PDF or DXF | R7 | `crates/drawings/drawing-exporter` | nothing, plain values, and a PDF reader that is not ours |
| Geometry | KernelClient | new | Full | Supervises the worker and types its failures | Q1, Q3 | `crates/geometry/kernel-client` | workers that are played and misbehave on demand; programs that do not start |
| Geometry | KernelWorker | new | Full | Executes geometry requests | R2, R6, R8 | `crates/geometry/kernel-worker` | the real OCCT |
| Geometry | ShapeRefs | new | Pure | Maps saved face and edge references to current shapes | R3, R4 | `crates/geometry/shape-refs` | nothing, plain values |
| Geometry | OcctBridge | new | Compact | Exposes OCCT calls that return errors | Q1 | `crates/geometry/occt-bridge` | the real OCCT |
| Storage | ProjectStore | new | Full | Reads and writes project folders safely | R9, Q5 | `crates/storage/project-store` | a temporary folder |
| Agent | McpServer | new | Compact | Speaks MCP and routes calls | R11 | `crates/agent/mcp-server` | a client over real pipes, a project in a temporary folder |
| Agent | AttachChannel | new | Compact | Carries calls to the running app | R11, Q4 | `crates/agent/attach-channel` | a client over a real pipe, and tools that are played |
| Agent | AgentTools | new | Full | Validates and runs the tool catalog | R11, R13 | `crates/agent/agent-tools` | a session in memory |
| Agent | ScriptSandbox | new | Full | Runs agent JavaScript | R12 | `crates/agent/script-sandbox` | tools that are played |
| Desktop | AppShell | new | Compact | Exposes the session to the web view | R4, R11 | `apps/desktop/src-tauri` | the app without its window |
| Rendering | Renderer | new | Full | Draws meshes and picks | R4, R13, Q2 | `crates/rendering/renderer` | scenes built in memory, drawn without a window |
| Desktop | ViewportUI | new | Compact | Shows and selects the model | R4 | `apps/desktop/src/features/viewport` | a backend (`src/dev`) and a renderer that are played |
| Desktop | SketchUI | new | Compact | Edits sketches by mouse | R1 | `apps/desktop/src/features/sketch` | a backend (`src/dev`) and a renderer that are played |
| Desktop | PanelsUI | new | Compact | Edits the project through lists and forms | R2, R3, R5, R6 | `apps/desktop/src/features/panels` | a backend that is played (`src/dev`) |
| Desktop | DrawingUI | new | Compact | Lays out drawings | R7 | `apps/desktop/src/features/drawing` | a backend that is played (`src/dev`) |

One component is one crate or one feature folder. Other folders use only what its `lib.rs` or `index.ts` gives away. "In memory" means without files, processes or network. Tests lie in the crate's `tests/<name>/`, or beside the code where they need something private; those of the window lie beside its code.

**Crates that are no component of their own**, because several components share what they hold:
- `crates/shared/mesh-data`: triangle meshes, and the scenes that travel to the window.
- `crates/geometry/kernel-proto`: the messages between the core and the geometry worker.
- `crates/drawings/sheet-model`: a sheet as it is laid out, for the exporter and the window.
- `crates/rendering/renderer-web`: opens the renderer to the web view.

```mermaid
flowchart LR
  subgraph Agent
    MCP[McpServer] --> AC[AttachChannel] --> AT[AgentTools]
    MCP --> AT
    AT --> SB[ScriptSandbox]
  end
  subgraph Desktop
    UI[Viewport / Sketch / Panels / Drawing UI] --> SH[AppShell]
  end
  subgraph Rendering
    R[Renderer]
  end
  subgraph Documents
    DM[DocModel]
  end
  subgraph Session
    S[Session]
  end
  subgraph Modeling
    RB[Rebuilder] --> SK[SketchSolver]
    AS[AssemblySolver]
  end
  subgraph Geometry
    KC[KernelClient] --> KW[KernelWorker] --> SR[ShapeRefs]
    KW --> OB[OcctBridge]
  end
  AT --> S
  AT --> R
  UI --> R
  SH --> S
  SH --> AC
  S --> DM
  S --> RB --> KC
  S --> AS
  S --> KC
  S --> PS[ProjectStore]
  S --> DE[DrawingEngine] --> KC
  S --> DX[DrawingExporter]
```

**Flows**
- R1, R2: UI or AgentTools → Session → DocModel → Rebuilder → SketchSolver, KernelClient → KernelWorker → OcctBridge
- R3: Session → Rebuilder (statuses) → AppShell event → PanelsUI
- R4: AppShell → ViewportUI → Renderer; pick → ShapeRefs reference
- R5, R6: PanelsUI → Session → AssemblySolver; interference → KernelClient
- R7: DrawingUI → Session → DrawingEngine → KernelClient; export → DrawingExporter → ProjectStore
- R8: Session → KernelClient (bytes) → ProjectStore; several parts: PanelsUI (list) → AppShell (folder) → Session
- R9: Session → ProjectStore
- R10, R14: Session
- R11: client → McpServer → AttachChannel (attached) → AgentTools → Session
- R12: AgentTools → ScriptSandbox → tool host → Session
- R13: AgentTools → Renderer (native, offscreen)

**Seams**

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S1 | Session → DocModel | call | validate, apply, serialize | typed error, no change | T-SEAM-01 |
| S2 | Session → Rebuilder | call | rebuild(part, changed) | refuse or flag (D14, D23) | T-SEAM-02 |
| S3 | Session → AssemblySolver | call | solve(assembly) | JOINT_CYCLE, no change | T-SEAM-03 |
| S4 | Session → DrawingEngine | call | render(drawing) | failed view marked | T-SEAM-04 |
| S5 | Session → DrawingExporter | call | sheet to bytes | error, nothing written | T-SEAM-05 |
| S6 | Session → KernelClient | call | export, import, interference | typed KERNEL error | T-SEAM-06 |
| S7 | Session → ProjectStore | call | load, save, journal, export | previous files intact | T-SEAM-07 |
| S9 | Rebuilder → KernelClient | call | buildFeature, tessellate | feature refused or flagged | T-SEAM-09 |
| S10 | DrawingEngine → KernelClient | call | projectView | view marked failed | T-SEAM-10 |
| S14 | AssemblySolver → ShapeRefs | call | resolve joint frames | joint marked broken | T-SEAM-14 |
| S15 | AgentTools → Session | call | apply, undo, query with baseRevision | structured tool error | T-SEAM-15 |
| S17 | AgentTools → Renderer | call | renderPng | RENDER_UNAVAILABLE | T-SEAM-17 |
| S21 | AppShell → Session | call | same operations as user actor | typed error to UI | T-SEAM-21 |
| S22 | AppShell → AttachChannel | call | start, stop listener | setting shows the error | T-SEAM-22 |
| S24 | ViewportUI → Renderer | WASM call | setScene, camera, pick | fallback or message | T-SEAM-24 |
| S28 | DrawingEngine → ShapeRefs | call | resolve dimension targets | dimension marked dangling | T-SEAM-28 |

**Repository layout**

One folder per subsystem and one crate per component. A crate can use only what its `Cargo.toml` names, and `tests/architecture` fails when an edge is not in the Seams table. The folders stand in the order in which they build on each other; that of release 2 has all levels.

```
crates/
  shared/      mesh-data                      plain data used by several subsystems
  storage/     project-store
  documents/   doc-model
  geometry/    kernel-proto  shape-refs  occt-bridge  kernel-worker  kernel-client
  rendering/   renderer  renderer-web
  modeling/    sketch-solver  assembly-solver  rebuilder
  drawings/    sheet-model  drawing-engine  drawing-exporter
  session/     session
  agent/       agent-tools  script-sandbox  attach-channel  mcp-server
apps/desktop/
  src-tauri/   AppShell, installer settings
  src/app/                 window layout and wiring
  src/features/<name>/     viewport, sketch, panels, drawing: components, state and tests together
  src/shared/              IPC client, units, common controls
  src/generated/           TypeScript types exported from Rust, never edited by hand
tests/         architecture  mcp-client  e2e
scripts/       fetch-occt.ps1  fetch-sources.ps1  build-renderer-web.ps1
```

## 4. Components

The card of each component and the seams inside a subsystem: [cad-foundation.components.md](cad-foundation.components.md).

## 5. Key flows

In [cad-foundation.components.md](cad-foundation.components.md#key-flows).

## 6. Security and errors

- Untrusted inputs: MCP arguments, scripts, STEP files, project files, pipe messages, kernel responses. Each is validated at the component that receives it.
- Errors are typed codes with preserved causes; no silent catch.

## 7. Decisions

| ID | Decision |
|---|---|
| D1 | Release 1 is 3D modeling plus MCP |
| D2 | Own app and data model; KiCad and STEP file exchange |
| D3 | Open source, GPL-3 |
| D4 | MCP attaches to the live app or runs headless |
| D5 | Parts are an editable feature tree |
| D6 | "Full feature for CAD" (narrowed by D9) |
| D7 | Agent edits apply live, one undo step each |
| D8 | Kernel runs in a separate process |
| D9 | Core CAD: parts, assemblies, drawings |
| D10 | Windows first |
| D11 | Solo developer with AI agents |
| D12 | Primary user: engineers using agents; every operation still clickable |
| D13 | wgpu in the web view, native for headless |
| D14 | Broken later steps are kept and flagged |
| D15 | Typed tools plus sandboxed scripting |
| D16 | Joints, not constraint mates |
| D17 | Scripts are JavaScript (QuickJS) |
| D18 | Assemblies up to about 200 parts |
| D19 | Project is a folder of JSON text files |
| D20 | Stale agent edits are rejected |
| D21 | Agent changes save like the user's; headless saves after each success |
| D22 | Agents may undo anything, including the user's latest change (redo restores it) |
| D23 | A new or edited step that cannot itself be built is refused |
| D24 | One folder per subsystem, one crate per component, dependency direction checked by a test |
| D25 | The installer checks for Microsoft's Visual C++ runtime and links to Microsoft's download. The runtime is never packed, because its terms do not go together with the GPL |
| D26 | The sources of OCCT, FFmpeg and FreeImage are attached to every release |
| D27 | Notices that the package of a library leaves out are kept in this repository and shipped with the others |
| D28 | Unsaved work can be restored over project files that changed since, after a second question that names them |
| D29 | Opening a project on a drive with FAT32 or exFAT shows a notice |
| D30 | A view shows the cutting lines of its sections, and projected views move along with their parent |
| D31 | PDFs show Hebrew, Arabic, Chinese, Japanese and Korean text properly only once someone asks for it (A74) |
| D32 | A reference does not break when only the surroundings of its face or edge changed (A98) |
| D33 | Besides the installer there is a portable version, a folder with the same files that runs without being installed |
| D126 | The app writes an STL file for each of several parts at once. Before that the user ticks in a list which ones, and the project keeps the ticks |
| D129 | The windows in which parts or boards are ticked for an export show the 3D model on their right side: the one for STL files, both for boards ([D127](pcb-foundation.md#7-decisions)), and the one for the parts that JLCPCB solders |

## 8. Assumptions

The owner has accepted A1 to A114, A554 to A560 and A595 to A599; they stand in [cad-foundation.components.md](cad-foundation.components.md#accepted-defaults). A new default stands here, marked ASSUMED, until the owner has confirmed it.

## 9. Build plan

**Prototypes first (throwaway, no production code depends on them until they pass)**

| Proto | Proves | Pass | If it fails |
|---|---|---|---|
| P1 | wgpu WASM canvas in Tauri on Windows | 2M triangles at 60 fps, HTML menu overlays it, binary mesh load measured | WebGL2, then native child window (revisit D13) |
| P2 | OCCT 8 with our own `cxx` bridge on MSVC | Box, fillet, STEP export; an oversize fillet returns `Err` | Build OCCT from source |
| P3 | QuickJS limits on MSVC | Loop and memory bomb are stopped | Boa |

**P1 result (2026-12-23):** 200 bodies with 2M triangles at 1600×900 on an RTX 4060 Laptop, in headless Edge with other builds running. WebGPU took 7.2 ms per frame at the 95th percentile, WebGL2 10.7 ms with one slow frame of 190 ms. HTML overlays work. In the finished app, on the same computer with WebGPU and a 144 Hz screen, 200 bodies with 3.2M triangles turned at 131 to 141 frames per second, as fast as the screen shows them standing still, with 0.9 ms of script per frame and 14 ms per frame at the 95th percentile.

**P2 result (2026-12-23):** passed with the official OCCT 8.0.2 binaries. Every feature kind builds, STEP and STL work, and an oversize fillet is an error instead of a crash. A 1000-hole pattern takes about 3.5 s to cut and 6 s to mesh, the slowest case found.

**P3 result (2026-12-23):** passed. Endless loops, promise chains, regex backtracking, memory bombs and deep recursion all end with an error, and the process lives on.

| ID | Slice | Components | Depends on | Done when |
|---|---|---|---|---|
| B1 | Walking skeleton: headless agent sketches and extrudes a box; app shows it | DocModel, SketchSolver, Rebuilder, Session, KernelClient, KernelWorker, OcctBridge, ProjectStore, AgentTools, McpServer, AppShell, Renderer, ViewportUI | none | T-DOC-01, T-SKETCH-01, T-SESSION-01, T-SESSION-11, T-KCLIENT-01, T-WORKER-01, T-WORKER-04, T-STORE-01, T-MCP-02, T-SEAM-01, T-SEAM-07, T-SEAM-09, T-SEAM-11, T-SEAM-13, T-SEAM-20, T-SEAM-23, T-SEAM-24, T-E2E-01 |
| B2 | Live attach, undo, stale edits | AttachChannel, Session, McpServer, AppShell, AgentTools, ViewportUI, ProjectStore | B1 | T-SESSION-03, T-SESSION-05, T-SESSION-06, T-SESSION-07, T-SESSION-08, T-SESSION-10, T-SESSION-14, T-SESSION-19, T-STORE-05, T-MCP-01, T-MCP-03, T-MCP-04, T-MCP-05, T-ATTACH-*, T-SHELL-01, T-SHELL-02, T-SHELL-03, T-VIEW-02, T-SEAM-15, T-SEAM-18, T-SEAM-19, T-SEAM-21, T-SEAM-22, T-E2E-02, T-E2E-03 |
| B3 | Draw and constrain sketches by mouse | SketchSolver, SketchUI, Session, DocModel | B1 | T-SKETCH-02, T-SKETCH-03, T-SKETCH-04, T-SKETCH-05, T-SKETCH-06, T-SKETCHUI-*, T-SESSION-15, T-DOC-06, T-SEAM-08, T-SEAM-25 |
| B4 | All part features, broken-step marking, stable references | Rebuilder, KernelWorker, ShapeRefs, OcctBridge, PanelsUI, AgentTools, Renderer, ViewportUI, Session | B2, B3 | T-DOC-04, T-DOC-05, T-SESSION-02, T-SESSION-04, T-SESSION-16, T-REBUILD-01, T-REBUILD-02, T-REBUILD-03, T-REBUILD-04, T-WORKER-02, T-WORKER-03, T-REF-01, T-REF-02, T-REF-03, T-REF-04, T-OCCT-*, T-PANEL-01, T-PANEL-02, T-PANEL-03, T-TOOLS-01, T-TOOLS-02, T-TOOLS-03, T-TOOLS-04, T-RENDER-02, T-RENDER-04, T-VIEW-01, T-SEAM-02, T-SEAM-12, T-SEAM-26 |
| B5 | Survive kernel crashes and hangs | KernelClient, Rebuilder | B4 | T-KCLIENT-02, T-KCLIENT-03, T-KCLIENT-04, T-KCLIENT-05, T-KCLIENT-06, T-REBUILD-05, T-REBUILD-06, T-REF-05, T-E2E-04 |
| B6 | Durable saving and recovery | ProjectStore, Session, AppShell, DocModel | B2 | T-STORE-02, T-STORE-03, T-STORE-04, T-STORE-08, T-STORE-09, T-STORE-10, T-SESSION-12, T-SESSION-13, T-SHELL-04, T-SHELL-05, T-DOC-02, T-DOC-03, T-DOC-08 |
| B7 | STEP and STL in and out | KernelWorker, Session, ProjectStore, Rebuilder, AgentTools, PanelsUI | B5, B6 | T-WORKER-06, T-WORKER-07, T-REBUILD-07, T-STORE-06, T-STORE-07, T-SEAM-06, T-E2E-06 |
| B8 | Agent screenshots and viewport performance | Renderer, AgentTools, ViewportUI | B2 | T-RENDER-01, T-RENDER-03, T-RENDER-05, T-RENDER-06, T-TOOLS-05, T-VIEW-03, T-SEAM-17, T-E2E-07 |
| B9 | Agent scripting | ScriptSandbox, Session, AgentTools | B4 | T-SCRIPT-*, T-SESSION-09, T-SEAM-16 |
| B10 | Assemblies, interference, BOM | AssemblySolver, Session, KernelWorker, PanelsUI, AgentTools | B4 | T-JOINT-*, T-WORKER-05, T-SESSION-17, T-PANEL-04, T-TOOLS-06, T-SEAM-03, T-SEAM-14 |
| B11 | Drawings with PDF and DXF export | DrawingEngine, DrawingExporter, DrawingUI, DocModel, Session, KernelWorker, AgentTools | B7, B10 | T-DOC-07, T-DRAW-*, T-DRAWEXP-*, T-DRAWUI-01, T-WORKER-08, T-SESSION-18, T-TOOLS-07, T-SEAM-04, T-SEAM-05, T-SEAM-10, T-SEAM-27, T-SEAM-28, T-E2E-05 |
| B86 | Several parts as STL files at once | DocModel (choose_for_export), Session (exportAll), AgentTools (get_model, choose_for_export), AppShell (folder, names of the files, question about existing ones), PanelsUI (menu, list, messages) | B7 | T-DOC-27, T-SESSION-92, T-SESSION-93, T-TOOLS-81, T-SHELL-49, T-SHELL-50, T-PANEL-45, T-PANEL-46 |
| B88 | The 3D model beside the lists of what is exported | ViewportUI (preview), PanelsUI (lists of parts, of boards and of the parts that JLCPCB solders) | B86 | T-VIEW-31, T-PANEL-47, T-PANEL-48 |

The slices between B11 and B86 stand in the designs that came later.

## 10. Risks and rollout

| Risk | Mitigation | Test |
|---|---|---|
| References rebind to the wrong face | Names from the modelling history plus the names of the neighbouring faces; ambiguous means broken | T-REF-03 |
| OCCT aborts or hangs | Result bridge, separate process, timeout | T-E2E-04 |
| Web view cannot keep up with meshes | P1; resend only changed bodies | T-RENDER-03 |
| Script escapes or runs away | No host APIs, limits | T-SCRIPT-03 |
| Agent writes outside the project | Path confinement | T-STORE-06 |
| Agent overwrites your work | Revision check | T-E2E-03 |
| A part is missing at the printer, or was printed without one of its steps, and nobody noticed | The list comes before every export of several parts, says how many files there will be and marks parts with a step that failed. The message counts the files | T-PANEL-45, T-PANEL-46 |
| An export of several parts replaces a file that somebody still needs | The app names the files and asks first. Everything else in the folder stays | T-SHELL-50 |
| Scope outruns one developer | Every slice is releasable; drawings are last | |

Rollout: tagged GitHub releases with the unsigned installer (`npm run bundle` in `apps/desktop`) and the three archives that `scripts/fetch-sources.ps1` downloads (D26). For use without installing, `npm run portable` makes the folder `target/release/bundle/portable/allsmith` (D33). Rollback: install the previous release; A24 covers newer project files. No data migration yet.

## 11. Test plan and verification

177 cases in [cad-foundation.tests.md](cad-foundation.tests.md): 98 unit, 69 integration, 2 contract, 8 end to end.

Highest-risk cases:
- T-REF-03: a split face is reported as ambiguous, never guessed.
- T-SESSION-02: a failed command changes nothing.
- T-SESSION-03: a stale agent change is rejected.
- T-STORE-02: a killed save leaves a complete old or new project.
- T-STORE-06: agent paths cannot leave the project.
- T-SCRIPT-03: a script cannot reach the host.
- T-E2E-04: losing the kernel leaves the app and document intact.

- `cargo full`; `npm test` in `apps/desktop` (Vitest); kernel tests run against real OCCT.
- End to end: register the built server (`claude mcp add allsmith -- cad-mcp --project <folder>`, or Codex's MCP config), ask the agent to build a part, open it in the app, check one undo step per action.
- Installer: install it silently into an empty folder, start the app and `cad-mcp` from there, uninstall. The question about the runtime (D25) appears when the hook is built with a `VC_RUNTIME_MINOR` that no computer has.
- Portable version: copy its folder to another place and start the app and `cad-mcp` from there. Then start the app with `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` set to an empty folder: it must say that WebView2 is missing.
- A slice is done when its listed tests pass.

## 12. Open questions and next steps

No question is open. The owner has accepted A1 to A114, A554 to A560 and A595 to A599.

**Not done yet**

1. Try the installer on a computer without development tools.
2. Open exported STEP, STL and DXF files in other CAD programs.
3. Set up a build server that runs the tests.
