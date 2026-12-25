# allsmith: AI-drivable CAD, release 1 (design)

**Status:** Agreed, built as version 0.1.0 · **Last updated:** 2026-12-23 · **Test spec:** [cad-foundation.tests.md](cad-foundation.tests.md)

## Context

The goal is a production-grade desktop app that creates 3D models and KiCad-style PCB designs, usable by AI coding agents (Claude Code, Codex) over MCP. Release 1 is the 3D CAD half plus MCP. PCB design is release 2, built on the same core and designed in [pcb-foundation.md](pcb-foundation.md).

## Decision brief

**Release 1:** parametric parts, joint-based assemblies and 2D drawings, on Windows, open source (GPL-3). Agents work through typed MCP tools and sandboxed JavaScript, attached to the running app or with no window.

**Order:** 3 throwaway prototypes (P1–P3), then 11 slices (B1–B11), each usable.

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
| R8 | A user can import STEP and export STEP or STL |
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
| Q4 | No network listener; agent access is local and opt-in (A1) |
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

| Subsystem | Component | Status | Tier | Responsibility | Serves |
|---|---|---|---|---|---|
| Modeling | DocModel | new | Pure | Defines documents and validates commands | R1, R2, R9 |
| Modeling | Session | new | Full | Owns the open project and applies each change as one undoable transaction | R3, R10, R14 |
| Modeling | Rebuilder | new | Full | Replays features and records each one's status | R2, R3 |
| Modeling | SketchSolver | new | Pure | Solves sketch constraints | R1 |
| Modeling | AssemblySolver | new | Pure | Turns joints into part positions | R5 |
| Drawings | DrawingEngine | new | Full | Derives 2D views and dimension values from the model | R7 |
| Drawings | DrawingExporter | new | Pure | Encodes a sheet as PDF or DXF | R7 |
| Geometry | KernelClient | new | Full | Supervises the worker and types its failures | Q1, Q3 |
| Geometry | KernelWorker | new | Full | Executes geometry requests | R2, R6, R8 |
| Geometry | ShapeRefs | new | Pure | Maps saved face and edge references to current shapes | R3, R4 |
| Geometry | OcctBridge | new | Compact | Exposes OCCT calls that return errors | Q1 |
| Storage | ProjectStore | new | Full | Reads and writes project folders safely | R9, Q5 |
| Agent | McpServer | new | Compact | Speaks MCP and routes calls | R11 |
| Agent | AttachChannel | new | Compact | Carries calls to the running app | R11, Q4 |
| Agent | AgentTools | new | Full | Validates and runs the tool catalog | R11, R13 |
| Agent | ScriptSandbox | new | Full | Runs agent JavaScript | R12 |
| Desktop | AppShell | new | Compact | Exposes the session to the web view | R4, R11 |
| Desktop | Renderer | new | Full | Draws meshes and picks | R4, R13, Q2 |
| Desktop | ViewportUI | new | Compact | Shows and selects the model | R4 |
| Desktop | SketchUI | new | Compact | Edits sketches by mouse | R1 |
| Desktop | PanelsUI | new | Compact | Edits the project through lists and forms | R2, R3, R5, R6 |
| Desktop | DrawingUI | new | Compact | Lays out drawings | R7 |

```mermaid
flowchart LR
  subgraph Agent
    MCP[McpServer] --> AC[AttachChannel] --> AT[AgentTools]
    MCP --> AT
    AT --> SB[ScriptSandbox]
  end
  subgraph Desktop
    UI[Viewport / Sketch / Panels / Drawing UI] --> SH[AppShell]
    UI --> R[Renderer]
  end
  subgraph Modeling
    S[Session] --> DM[DocModel]
    S --> RB[Rebuilder] --> SK[SketchSolver]
    S --> AS[AssemblySolver]
  end
  subgraph Geometry
    KC[KernelClient] --> KW[KernelWorker] --> SR[ShapeRefs]
    KW --> OB[OcctBridge]
  end
  AT --> S
  AT --> R
  SH --> S
  SH --> AC
  RB --> KC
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
- R8: Session → KernelClient (bytes) → ProjectStore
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
| S8 | Rebuilder → SketchSolver | call | solve(sketch) | SKETCH_CONFLICT | T-SEAM-08 |
| S9 | Rebuilder → KernelClient | call | buildFeature, tessellate | feature refused or flagged | T-SEAM-09 |
| S10 | DrawingEngine → KernelClient | call | projectView | view marked failed | T-SEAM-10 |
| S11 | KernelClient → KernelWorker | child-process pipes, framed binary | request and response with ids | kill, restart, typed error | T-SEAM-11 |
| S12 | KernelWorker → ShapeRefs | call | name, resolve | REF_LOST, REF_AMBIGUOUS | T-SEAM-12 |
| S13 | KernelWorker → OcctBridge | FFI | Result on every call | error response | T-SEAM-13 |
| S14 | AssemblySolver → ShapeRefs | call | resolve joint frames | joint marked broken | T-SEAM-14 |
| S15 | AgentTools → Session | call | apply, undo, query with baseRevision | structured tool error | T-SEAM-15 |
| S16 | AgentTools → ScriptSandbox | call with injected tool host | run(code, host) | whole script rolled back | T-SEAM-16 |
| S17 | AgentTools → Renderer | call | renderPng | RENDER_UNAVAILABLE | T-SEAM-17 |
| S18 | AttachChannel → AgentTools | call | dispatch(tool, args, cancel) | structured tool error | T-SEAM-18 |
| S19 | McpServer → AttachChannel | named pipe | call(tool, args), cancel; the app and `cad-mcp` compare their protocol version first | APP_DISCONNECTED | T-SEAM-19 |
| S20 | McpServer → AgentTools | call (headless) | dispatch(tool, args, cancel) | structured tool error | T-SEAM-20 |
| S21 | AppShell → Session | call | same operations as user actor | typed error to UI | T-SEAM-21 |
| S22 | AppShell → AttachChannel | call | start, stop listener | setting shows the error | T-SEAM-22 |
| S23 | ViewportUI → AppShell | Tauri IPC and events | meshes as binary | keeps last frame, shows error | T-SEAM-23 |
| S24 | ViewportUI → Renderer | WASM call | setScene, camera, pick | fallback or message | T-SEAM-24 |
| S25 | SketchUI → AppShell | Tauri IPC | preview, apply | error shown, no local state | T-SEAM-25 |
| S26 | PanelsUI → AppShell | Tauri IPC | apply, query | error shown inline | T-SEAM-26 |
| S27 | DrawingUI → AppShell | Tauri IPC | apply, render, export | error shown inline | T-SEAM-27 |
| S28 | DrawingEngine → ShapeRefs | call | resolve dimension targets | dimension marked dangling | T-SEAM-28 |

**Repository layout**

One folder per subsystem and one crate per component. A crate can use only what its `Cargo.toml` names, and `tests/architecture` fails when an edge is not in the Seams table.

```
crates/
  shared/      mesh-data                      plain data used by several subsystems
  modeling/    doc-model  sketch-solver  assembly-solver  rebuilder  session
  drawings/    sheet-model  drawing-engine  drawing-exporter
  geometry/    kernel-proto  shape-refs  occt-bridge  kernel-worker  kernel-client
  storage/     project-store
  agent/       agent-tools  script-sandbox  attach-channel  mcp-server
  rendering/   renderer  renderer-web
apps/desktop/
  src-tauri/   AppShell, installer settings
  src/app/                 window layout and wiring
  src/features/<name>/     viewport, sketch, panels, drawing: components, state and tests together
  src/shared/              IPC client, units, common controls
  src/generated/           TypeScript types exported from Rust, never edited by hand
tests/         architecture  mcp-client  e2e
scripts/       fetch-occt.ps1  fetch-sources.ps1  build-renderer-web.ps1
```

`mesh-data`, `kernel-proto` and `sheet-model` hold only types and encoding. They let two components share a contract without depending on each other.

## 4. Components

Operation names are this design's own. External APIs are checked against installed sources at implementation.

### DocModel (new) · Pure
- **Interface:** `parse(json)` → document, CORRUPT_FILE, UNSUPPORTED_SCHEMA_VERSION; `validate(doc, command)` → ok, INVALID_ARGS, NOT_FOUND; `apply`; `serialize` (stable order).
- **Data:** Project{schemaVersion, units, parts, assemblies, drawings}; Part{id, name, features}; Feature{id, kind, params}; sketch{plane, entities, constraints}; Assembly{instances, joints}; Drawing{sheet, title block, views, dimensions}, one sheet each. Ids are UUIDs; a feature references only earlier features. Stored in mm.
- Pure: no I/O.

### Session (new) · Full
- **Interface** (all errors leave state unchanged):

| Operation | Errors | Repeat safety |
|---|---|---|
| open(folder, hostMode) | PROJECT_LOCKED, CORRUPT_FILE, UNSUPPORTED_SCHEMA_VERSION | yes |
| apply(commands, actor, baseRevision), also as a held transaction | INVALID_ARGS, NOT_FOUND, STALE_REVISION, BUILD_FAILED, SKETCH_CONFLICT, JOINT_CYCLE, KERNEL_*, SAVE_FAILED | revision check blocks replays |
| undo / redo(actor, baseRevision) | NOTHING_TO_UNDO, NOTHING_TO_REDO, STALE_REVISION | revision check |
| previewSketches(part, edits), while the user drags | INVALID_ARGS, SKETCH_CONFLICT | changes nothing; solves only the sketch, without the kernel |
| save() | SAVE_FAILED, EXTERNAL_CHANGE_CONFLICT, RECOVERY_PENDING | yes |
| recover(discard, restore, or restore over changed files), for work a crash left behind | CORRUPT_FILE, EXTERNAL_CHANGE_CONFLICT, SAVE_FAILED, KERNEL_* | yes |
| admitAgents(yes or no) | none | yes |
| close(discard) | SAVE_FAILED | yes |
| query(what) | NOT_FOUND | yes |
| export(target, format) | FILE_EXISTS, PATH_OUTSIDE_PROJECT, KERNEL_* | yes with overwrite |

- **State:** Clean → Dirty on apply, undo or redo → Clean on save; closed for good after close. Revision only rises, also from one session to the next. Undo stack lasts the session.
- **Invariants:** a failed apply changes nothing; one successful apply is one undo step; agents must send baseRevision.
- **Failure behavior:** journal unwritable → continue with RECOVERY_UNAVAILABLE warning; headless save failure → roll back and report; kernel error → no change.
- **Speed:** projected views are kept by the state ids of what they show (up to 64 views and 2 million points), so a change projects only the views whose model changed.
- **Concurrency:** one command queue per session. Closing and locking agents out do not wait in it: a change that is still being built is then refused at the moment it would become current.
- **Observability:** structured log per command (actor, kind, revision, duration, error code), never model contents.
- **Security:** commands validated by DocModel before use.
- Depends on: DocModel, Rebuilder, AssemblySolver, DrawingEngine, DrawingExporter, KernelClient, ProjectStore

### Rebuilder (new) · Full
- **Interface:** `rebuild(part, changedFeature)` → statuses, bodies and where each sketch lies, or BUILD_FAILED / SKETCH_CONFLICT / KERNEL_* when the changed feature itself fails; `rebuildAll(parts)` when a project is opened.
- **Status:** ok, failed(reason), skipped(blockedBy), recomputed on every rebuild.
- **Invariants:** a downstream failure never drops a feature definition; features before the change are reused.
- **Failure behavior:** kernel crash or timeout on a later feature marks it failed; after a worker restart it replays from the first feature, and a step that fails then is the one that is flagged (A108); a worker that does not start is not tried twice (A109).
- **Concurrency:** called only from the Session queue. **Security:** no external input beyond validated documents. **Observability:** duration per feature.
- Depends on: SketchSolver, KernelClient

### SketchSolver (new) · Pure
- **Interface:** `solve(sketch, placed)` → positions and under-constrained entities, or SKETCH_CONFLICT(constraint ids). `placed` are the entities the user just moved, which stay where they are as far as the constraints allow. Wraps `kcl-ezpz`.
- Pure: no I/O.

### AssemblySolver (new) · Pure
- **Interface:** `solve(assembly, topology)` → placements and broken joints, or JOINT_CYCLE(ids).
- Pure: no I/O.
- Depends on: ShapeRefs

### DrawingEngine (new) · Full
- **Interface:** `render(drawing, units)` → views with visible and hidden edges, and for each dimension its value or the reason why there is none, and the cutting lines of the sections made from the view (A110). Each view also says how the model lies on the paper (its right and up directions and its origin), so that nothing else repeats the view rules.
- **Data:** none stored; all derived.
- **Invariant:** never show a number for a lost reference.
- **Failure behavior:** a kernel error fails that view only.
- **Security:** no paths or file access. **Concurrency:** read-only on a snapshot. **Observability:** duration and failure per view.
- Depends on: KernelClient, ShapeRefs

### DrawingExporter (new) · Pure
- **Interface:** `toPdf(sheet)`, `toDxf(sheet)` → bytes; all text escaped.
- Pure: no I/O.

### KernelClient (new) · Full
- **Interface:** `call(request)` → response, KERNEL_CRASH, KERNEL_TIMEOUT, KERNEL_UNAVAILABLE.
- **State:** stopped → starting → ready ⇄ busy; busy → dead on crash or timeout → starting. A fresh worker answers requests about shapes it does not hold with "unknown state", and the caller rebuilds them.
- **Failure behavior:** 30 s timeout kills the worker; the failing request is not retried; three failed starts → unavailable with the reason, while viewing and saving still work.
- **Concurrency:** one request in flight. **Security:** worker path fixed next to the executable, never read from config or a project. **Observability:** log restarts with the request kind.
- Depends on: KernelWorker

### KernelWorker (new) · Full
- **Interface:** buildFeature, tessellate, queryTopology, interference, projectView, importStep, exportShape (returns bytes; the worker writes no files). More than 7 operations is accepted: each is a thin dispatch.
- **Data:** in-memory cache of built parts under a hash of everything that led to them: up to 1000 finished parts, and up to 1000 intermediate steps with at most 100,000 faces together, so the steps of one part never push out another part. Each kind drops the one unused for longest.
- **Failure behavior:** OCCT error → error response and keep running; memory fault or malformed frame → exit.
- **Security:** STEP bytes are untrusted and capped. Process isolation protects against crashes only; it is not a security sandbox.
- **Concurrency:** single-threaded requests. **Observability:** stderr log per failed request.
- Depends on: ShapeRefs, OcctBridge

### ShapeRefs (new) · Pure
- **Interface:** `resolve(ref, candidates)` → shape, REF_LOST, REF_AMBIGUOUS.
- **Data:** ref = the name given by the creating operation plus the names of adjacent faces. The worker assigns names from OCCT's modification history.
- **Invariant:** never silently bind to a different face or edge.
- Pure: no I/O, so joints and dimensions resolve references without calling the worker.

### OcctBridge (new) · Compact
- **Interface:** only the OCCT calls the worker needs; every one returns `Result`; results are checked for shape validity.
- **Failure behavior:** C++ exception → `Err(message)`.
- **Security:** takes byte buffers, not paths.

### ProjectStore (new) · Full
- **Interface:** load, peek, save, writeExport(path, bytes, overwrite), store and remove imports, journal append, read (also over changed files) and clear, lock, whether the drive is fragile.
- **Data:** `project.json`, `parts/`, `assemblies/`, `drawings/` (one JSON file per id), `imports/` (STEP), journal, lock.
- **Invariant:** on disk there is always a complete old or new version (temp files, commit marker, rename). This relies on renames that survive a power loss, as on NTFS. FAT32 and exFAT, common on memory sticks, do not promise that, so the user is told (D29).
- **Failure behavior:** I/O error → SAVE_FAILED; files changed outside → EXTERNAL_CHANGE_CONFLICT.
- **Security:** file names come from ids, never user text; agent paths are canonicalized and must stay inside the project.
- **Concurrency:** one writer via lock; stale locks are taken over. **Observability:** log save and recovery outcomes.

### McpServer (new) · Compact
- **Interface:** `cad-mcp --project <folder>`; attaches if the app has that project open with access on, else headless. stdout carries protocol only.
- **Failure behavior:** app gone → APP_DISCONNECTED, no switch to headless; app of another version → APP_UNREACHABLE; headless and the files changed outside → refused once, then the project is read again (A91); bad message → protocol error, also for a line that is not JSON.
- **Concurrency:** one call at a time (A92); a cancel reaches a running script (A89).
- **Security:** arguments are validated by AgentTools.
- Depends on: AttachChannel, AgentTools

### AttachChannel (new) · Compact
- **Interface:** listen, stop, connect, call, cancel.
- **Failure behavior:** pipe cannot be created → shown in settings; broken connection → APP_DISCONNECTED.
- **Security:** off by default; current Windows user only, checked by both sides (A88); remote clients rejected; message cap.
- Depends on: AgentTools

### AgentTools (new) · Full
- **Interface:** project_info, get_model, get_topology, add_part, add_assembly, add_drawing, rename_item, delete_item, set_units, add / edit / delete_feature, add_sketch, edit_sketch, edit_assembly, edit_drawing, get_drawing, undo, redo, check_interference, get_bom, render_view, import_step, export_file, run_script. A catalog of thin mappings, so more than 7 is accepted. No save tool (D21).
- **Errors:** `{code, message, details}`; no stack traces or outside paths.
- **Security:** strict schemas, unknown fields rejected, finite numbers, bounded strings. Names from projects and imports are returned only as data fields.
- **Failure behavior:** passes through session errors. **Concurrency:** Session queue. **Observability:** log tool name, duration, code.
- Depends on: Session, ScriptSandbox, Renderer

### ScriptSandbox (new) · Full
- **Interface:** `run(code, host)` → result and logs, SCRIPT_ERROR(line), SCRIPT_TIMEOUT, SCRIPT_MEMORY.
- **Security:** only the injected tool host; no modules, files, network or processes; fresh context per run. Scripts get every tool that reads or changes the design, but not run_script, render_view, undo, redo, import_step or export_file.
- **Invariant:** all-or-nothing, one undo step.
- **Failure behavior:** 30 s and 256 MB limits; user can cancel. A script stuck in a built-in operation that ignores the stop is left behind on its own thread; while 4 of those still run, new scripts are refused.
- **Concurrency:** holds the session transaction; user edits wait (A22). **Observability:** log duration and outcome, not source.

### AppShell (new) · Compact
- **Interface:** Tauri commands mirroring Session; settings; the events `session` (an agent's transaction started or ended, something changed at a revision, saved), `close-requested` and `close-cancelled`.
- **Failure behavior:** errors returned typed; after a panic the journal recovers work; a web view that does not react is stood in for by a system dialog when the window closes (A94).
- **Security:** minimal Tauri capability list, strict CSP, no remote content.
- Depends on: Session, AttachChannel

### Renderer (new) · Full
- **Interface:** setScene, updateBodies, camera, pick → body and reference, renderPng(view, size).
- **Data:** GPU buffers only.
- **Failure behavior:** WebGPU → WebGL2 → message; no adapter headless → RENDER_UNAVAILABLE; lost device recreated within 5 s, otherwise a message and "Try again" (A85).
- **Security:** mesh bounds checked. **Concurrency:** one scene per surface. **Observability:** adapter and frame-time log.

### ViewportUI (new) · Compact
- **Interface:** orbit, pan, zoom, standard views, select face or edge.
- **Failure behavior:** keeps the last frame and shows the error.
- **Security:** renders only session data.
- Depends on: AppShell, Renderer

### SketchUI (new) · Compact
- **Interface:** draw line, arc, circle, rectangle; constrain; dimension; drag.
- **Failure behavior:** rejected command leaves the sketch as the session reports it.
- **Security:** numeric input validated again by DocModel.
- Depends on: AppShell

### PanelsUI (new) · Compact
- **Interface:** feature tree, property forms, assembly list, settings.
- **Failure behavior:** errors inline; no optimistic state.
- **Security:** names rendered as text, never HTML.
- Depends on: AppShell

### DrawingUI (new) · Compact
- **Interface:** place views and dimensions, export.
- **Failure behavior:** failed views and dangling dimensions shown distinctly.
- **Security:** export path comes from the system file dialog.
- Depends on: AppShell

## 5. Key flows

```mermaid
sequenceDiagram
  participant A as Agent
  participant M as McpServer
  participant T as AgentTools (app)
  participant S as Session
  participant K as Kernel
  A->>M: add_feature(fillet, baseRevision 12)
  M->>T: over named pipe
  T->>S: apply(agent, 12)
  alt revision moved
    S-->>A: STALE_REVISION (13)
  else fillet cannot be built
    S->>K: build
    K-->>S: error
    S-->>A: BUILD_FAILED, nothing changed
  else kernel crashes
    K-->>S: KERNEL_CRASH, worker restarts
    S-->>A: error, document intact
  else ok
    S-->>A: revision 13 + broken later steps, if any
  end
```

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

## 8. Assumptions

| ID | Default | State |
|---|---|---|
| A1 | Agent access off until enabled; local pipe, current user, no port | accepted |
| A2 | Headless server touches only the project folder. From release 2 it also reads three other folders (A149) | accepted |
| A3 | Scripts all-or-nothing, one undo step, 30 s and 256 MB | accepted |
| A4 | Imported STEP is a fixed base step | accepted |
| A5 | Undo lasts the session; journal recovers unsaved work | accepted |
| A6 | Millimetres and degrees by default | accepted |
| A7 | Drawings: base, projected, section views; linear, radial, diameter, angle dimensions; title block; PDF, DXF | accepted |
| A8 | Closed joint loops rejected; no motion simulation | accepted |
| A9 | 60 fps at 200 parts / 2M triangles; rebuild under 1 s; 30 s kernel limit | accepted |
| A10 | Offline; no accounts, telemetry, auto-update or code signing | accepted |
| A11 | Sketch solver is ezpz, swappable | accepted |
| A12 | Holes simple, counterbore, countersink; threads annotated; assemblies have a BOM | accepted |
| A13 | Export never overwrites unless asked | accepted |
| A14 | Lengths finite, above 0, at most 1,000,000 mm; pattern count 1–1000 | accepted |
| A15 | Unwritable journal warns but does not block editing | accepted |
| A16 | Headless save failure rolls the change back | accepted |
| A17 | Joints have no motion limits | accepted |
| A18 | STEP and project files capped at 200 MB | accepted |
| A19 | Agent paths confined to the project in attached mode too | accepted |
| A20 | Message caps: 32 MB agent pipe, 256 MB kernel | accepted |
| A21 | Script source at most 256 KB | accepted |
| A22 | User edits wait while a script runs; the user can cancel it | accepted |
| A23 | Screenshots at most 4096×4096 | accepted |
| A24 | Newer project versions refused; older upgraded on open | accepted |
| A25 | Kernel declared unavailable after 3 failed starts | accepted |
| A26 | Touching faces are not interference | accepted |
| A27 | A reference matching two faces counts as broken | accepted |
| A28 | Outside file changes block saving until reload | accepted |
| A29 | One writer per project (lock) | accepted |
| A30 | An attached server never falls back to headless | accepted |
| A31 | Closing with unsaved work asks to save, discard or cancel | accepted |
| A32 | Drawings use first-angle projection (ISO), switchable per sheet | accepted |
| A33 | A headless server refuses a project that has unrecovered work from the app | accepted |
| A34 | Holes are placed at the free-standing points of a sketch | accepted |
| A35 | A project folder must exist before it is opened; the headless server refuses a missing one instead of creating it | accepted |
| A36 | Files in the project folder that the app did not create are ignored and never deleted; imports no longer used stay on disk | accepted |
| A37 | A failed save is undone at once; a save cut off by a crash after its commit marker is finished on the next open; read-only project files make a save fail. When another program changed a file that the interrupted save had not replaced yet, that save is undone instead: the other version stays, and so does the unsaved work in the journal (A64) | accepted |
| A38 | Agents may not export onto the project's own files, nor use a network share other than the one holding the project. Links that lead to another computer are refused without contacting it | accepted |
| A39 | The recovery journal is capped at 1 GiB; a damaged one is reported and kept until the user discards it; until then editing continues with the A15 warning, but saving is refused. A journal that disappears while the project is open is started anew with all unsaved work | accepted |
| A40 | Drawing dimensions use the project's display units, named in the title block: up to 2 decimals in millimetres, 3 in inches, 2 for angles | accepted |
| A41 | A section plane that misses the model, or an empty model, marks that view failed; a view projected from a section shows the uncut model | accepted |
| A42 | Distances to round shapes use the axis or centre; a cone or torus has no single radius, so a radius on it is refused; an angle between faces runs through the material at an outer corner and through the gap at an inner one | accepted |
| A43 | Title block text that is too long shrinks to 60 %, then is cut with "…", on the screen and in the exported file alike; PDF pages are at most 5080 mm a side | accepted |
| A44 | Choosing a standard view also fits the whole model in the window | accepted |
| A45 | Unsaved work found after a crash has to be restored or discarded before anything else changes; restoring it is one undoable step | accepted |
| A46 | A step that crashed or timed out is tried again only when it or an earlier step is edited, or the user presses "Try again" on it (one undoable step), or the project is reopened, not after edits elsewhere | accepted |
| A47 | A step that depends on a broken step cannot be added or edited until that one is repaired | accepted |
| A48 | A project whose file list and files disagree is refused as damaged, naming the file; joint loops found in a file are flagged instead | accepted |
| A49 | A sketch on a face starts at the middle of the face's outer outline as it is at that step. It moves when an earlier step changes that outline's size, but not when holes are cut into the face or when later steps change or cover it | accepted |
| A50 | Edges that differ only in their position, such as the rims where two holes cross or the mitres of a round sweep, count as ambiguous (A27) and cannot be filleted one by one | accepted |
| A51 | Flush faces made by different steps stay separate faces | accepted |
| A52 | A cut that does not touch the body, or only touches its surface, is refused; a partial circular pattern puts its last copy at the given angle | accepted |
| A53 | The XZ plane faces the viewer of the front view (−Y), so a positive offset moves a sketch towards that viewer | accepted |
| A54 | Turning agent access off takes effect even if the setting cannot be saved; a project folder whose name a terminal could run as a command gets no ready-made setup command | accepted |
| A55 | Questions about unsaved work appear inside the window; a new project is placed with the system's save dialog | accepted |
| A56 | While sketching, snapping to a point shares that point and other snaps add a constraint; a line within 3° of level or upright is made exactly so. A circle drawn through a midpoint, a curve or the origin keeps a construction point there, which is no place to drill | accepted |
| A57 | Dragging with the left or middle button turns the model; with the right button or Shift it moves the view | accepted |
| A58 | The window makes only vertical and horizontal section cuts; slanted ones can be made by agents | accepted |
| A59 | Sketches that no step uses stay visible in the 3D view | accepted |
| A60 | Joining two faces that look at each other never leaves a part lying on its side or upside down: a joint's flip turns the child about the upright direction of the two faces, and for faces that look straight up or down about X | accepted |
| A61 | Revision numbers start at the time the project is opened, so what an agent read in an earlier run always counts as out of date (D20) | accepted |
| A62 | A file that an agent exports has to end in .step, .stp, .stl, .pdf or .dxf, whichever fits its format; the user may pick any name. Release 2 adds .zip and KiCad folders (A186) | accepted |
| A63 | A drawing is not exported when the geometry worker crashed or timed out while drawing it. A view that fails for another reason, such as a section beside the model, is exported with the reason in its place | accepted |
| A64 | "Restore" reads the project files again when they changed since the unsaved work was recorded, in case the user has put them back. If they still differ, the user decides (D28) | accepted |
| A65 | The documents of a project may take up 1 GiB together, besides the limit per file (A18) | accepted |
| A66 | In every view but an isometric one, a linear dimension leaves out what lies along the viewing direction; an isometric view shows the true distance. Distances to a flat face keep their true value and need a view that shows the face from the side or from straight ahead. A distance that would read 0, or a flat face seen at an angle, gets no number and says why. Radii, diameters and angles are always true | accepted |
| A67 | Every edit of a sketch stores the solved positions, so the next one starts from what the user sees. Points the user drags stay where they were dropped, or end as near to it as the constraints allow | accepted |
| A68 | While something is dragged in a sketch only the sketch follows; the part is rebuilt when it is dropped | accepted |
| A69 | A change that is still being built counts as unsaved work when the project is closed (A31) | accepted |
| A70 | Dimensions and views whose target is lost can still be moved, renamed and deleted | accepted |
| A71 | The path of a sweep has to start on the plane of its profile and lead out of it. An open path needs an end there; a closed one has to cross the plane and starts at the crossing nearest to the middle of the profile. Otherwise the step is refused, with the distance if the path does not reach the plane | accepted |
| A72 | A STEP file with more in it than solid bodies is imported without the rest, and the step says how many shapes were left out. Solids that cannot be read or repaired count as left out. A file without a usable solid is refused | accepted |
| A73 | A projected view stays in line with its parent and moves along with it (D30), as do the views projected from it. Dragging it stops at the parent, and changing its side puts it 90 mm away on that side. Sections stay where they are | accepted |
| A74 | PDF shows Latin, Greek and Cyrillic text. Hebrew comes out in reversed order, Arabic reversed and unjoined, and characters missing in the built-in font (Chinese, Japanese, Korean, Thai, Hindi, most emoji) as empty boxes; the text stays searchable. DXF carries every text unchanged | accepted |
| A75 | On a drawing sheet, clicks that add or delete something are ignored while the answer to an earlier change is still out | accepted |
| A76 | A change that leaves everything as it was, such as dragging geometry that cannot move, succeeds without a new revision or undo step | accepted |
| A77 | Deleting a curve in the window also deletes its end and centre points unless another curve uses them. Agents remove points themselves | accepted |
| A78 | An open form keeps only what the user entered. The rest follows the model, and Apply writes the entered fields over the current values | accepted |
| A79 | Changes, undo, redo and save from the window take effect in the order they were asked for. In a sketch, constraints and deletions are ignored while an earlier change is unanswered; drawing and dragging go on. "Finish sketch" waits for the last answer and stays in the sketch if that is a refusal | accepted |
| A80 | A new revolve starts with the model axis that lies in the sketch's plane (Z, or Y for a level sketch), and with none if no model axis does | accepted |
| A81 | A joint needs two different parts. Its form takes the first selected shape and the first one on another part | accepted |
| A82 | The form of a step that failed because a face or edge is gone marks those of its shapes that the finished part no longer has | accepted |
| A83 | A project lock (A29) that a network share dropped is taken again at the next access. While another program holds it, saving and journaling are refused | accepted |
| A84 | After a change, a click in the 3D view selects nothing until the picture and the list of faces show the same state. The old highlight stays until then | accepted |
| A85 | A lost graphics device is replaced within 5 seconds. If that fails, or the device reports an error, the 3D view stops, says why and offers "Try again", which starts a new renderer and fits the model in the isometric view | accepted |
| A86 | An edge is hidden by every wall that is at least about 1.4 pixels thick in the picture, and by a quarter of a pixel when the wall is seen straight on. Behind thinner slanted walls, and at the ends of lines, traces can show | accepted |
| A87 | 60 fps (A9) means that 95 % of the frames are finished within 16.7 ms, in the browser as well as without a window | accepted |
| A88 | The app's pipe belongs to the Windows user who runs the app. An MCP server that finds another user's pipe under that name behaves as if no app were running | accepted |
| A89 | When an agent cancels a script, the script ends and leaves nothing behind, also in the middle of a long rebuild. A single change that has begun is finished. When the agent's client goes away, a running script has up to 5 more seconds | accepted |
| A90 | A script that is over its 30 seconds (A3) fails, even when it caught the error and returned something. A rebuild that still runs then stops between two steps | accepted |
| A91 | When another program changed the project files or took the project over, a headless server refuses the change and opens the project again with the next call. The agent has to read the model first | accepted |
| A92 | The calls of one agent run one after the other, so a long script keeps its next call waiting | accepted |
| A93 | MCP clients are told that every tool is destructive that does more than read or add, although undo brings everything back. Some clients therefore ask the user before such a call | accepted |
| A94 | When the window does not show its question about unsaved work (A31) within 3 seconds, because it hangs or has crashed, the app asks in a system dialog, and asks again with the reason when saving fails. After Cancel there, a window that responds again does not ask the same once more | accepted |
| A95 | Every window of the app keeps its own agent access switch while it runs, and the settings file decides at the next start. A window that saves a setting changes only that one | accepted |
| A96 | An import that finishes after the user has gone on to something else does not open the new part | accepted |
| A97 | The installer brings the licenses of everything it contains. Building it stops for a library whose license is not listed | accepted |
| A98 | A face or edge that was the only one of its name when it was picked is found by that name alone, however its surroundings change. If it was one piece of a face and edits replace it by another piece of the same face, the reference follows without a report | accepted |
| A99 | The path of a sweep may not turn more tightly than the profile reaches towards the centre of the turn. The refusal names both sizes | accepted |
| A100 | A body of separate pieces cannot be shelled, and the refusal says so | accepted |
| A101 | A side of a loft is named after its curve in the first profile it touches. Where one curve leads to several sides, as from a circle to a square, each is named after all its curves | accepted |
| A102 | A sketch has at most 4000 points and curves and 2000 constraints, in project files too. The solver cannot be interrupted, and up to that size it needs about a second at most | accepted |
| A103 | A constraint that can hold on two sides (parallel, perpendicular, tangent, distance to a line) keeps the side on which the sketch is drawn. The other side is tried before a contradiction is reported, so an outline can turn over | accepted |
| A104 | A contradiction names just the constraints it needs. When it needs 12 or more, or lies among more than about 80 connected constraints, others can be named with them | accepted |
| A105 | What can still move is worked out for up to 500 connected points. In a larger group every point and circle counts as movable that has no fixed or radius constraint of its own | accepted |
| A106 | A step that names no body works on the latest one. When a broken step leaves open which body that is, the step is skipped instead of changing another body | accepted |
| A107 | When a part can be built but not shown, the step to blame is found by trying the part up to some of its steps. If it is the edited step, the edit is refused; otherwise the step is flagged and the rest is built without it | accepted |
| A108 | When a restarted geometry worker cannot build an earlier step again, that step is flagged. An edit that depends on it is refused and names it | accepted |
| A109 | When the geometry worker does not start (A25), the message says why and what the user can do. It is not tried again for the rest of the same change, or while the same project is being opened; the next change tries once more | accepted |
| A110 | A cutting line is shown only in the view that the section was made from, when that view sees the plane edge-on and both views can be drawn. It reaches 8 mm past the view, its arrows point the way the section looks, and both ends carry the letter from the section's name ("Section A-A" gives A), or the whole name if there is none | accepted |
| A111 | Restored over changed files (D28), every file that the unsaved work touched takes the work's version, and all others stay as they are on disk. The project then has every document that is there. The disk changes only at the next save, and one undo goes back to the files as they are | accepted |
| A112 | The notice about the drive (D29) comes each time the project is opened. A headless server writes it to its log. A drive whose file system Windows does not name gets no notice | accepted |
| A113 | The installer works for the current Windows user without administrator rights. It installs allsmith whether or not the runtime (D25) is there, and asks nothing when it runs silently. If the computer lacks Microsoft's WebView2, it downloads that | accepted |
| A114 | The portable version (D33) keeps its settings in the Windows profile and shares them with an installed one. A new build updates its folder in place, so shortcuts and agents that point to it keep working. Other files in the folder stay. While the app or an agent's server runs from it, nothing is updated. It brings neither the runtime (D25) nor WebView2. Without WebView2 the app shows where to get it and ends | accepted |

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

## 10. Risks and rollout

| Risk | Mitigation | Test |
|---|---|---|
| References rebind to the wrong face | Names from the modelling history plus the names of the neighbouring faces; ambiguous means broken | T-REF-03 |
| OCCT aborts or hangs | Result bridge, separate process, timeout | T-E2E-04 |
| Web view cannot keep up with meshes | P1; resend only changed bodies | T-RENDER-03 |
| Script escapes or runs away | No host APIs, limits | T-SCRIPT-03 |
| Agent writes outside the project | Path confinement | T-STORE-06 |
| Agent overwrites your work | Revision check | T-E2E-03 |
| Scope outruns one developer | Every slice is releasable; drawings are last | |

Rollout: tagged GitHub releases with the unsigned installer (`npm run bundle` in `apps/desktop`) and the three archives that `scripts/fetch-sources.ps1` downloads (D26). For use without installing, `npm run portable` makes the folder `target/release/bundle/portable/allsmith` (D33). Rollback: install the previous release; A24 covers newer project files. No data migration yet.

## 11. Test plan and verification

166 cases in [cad-foundation.tests.md](cad-foundation.tests.md): 88 unit, 68 integration, 2 contract, 8 end to end.

Highest-risk cases:
- T-REF-03: a split face is reported as ambiguous, never guessed.
- T-SESSION-02: a failed command changes nothing.
- T-SESSION-03: a stale agent change is rejected.
- T-STORE-02: a killed save leaves a complete old or new project.
- T-STORE-06: agent paths cannot leave the project.
- T-SCRIPT-03: a script cannot reach the host.
- T-E2E-04: losing the kernel leaves the app and document intact.

- `cargo test --workspace`; `npm test` in `apps/desktop` (Vitest); kernel tests run against real OCCT.
- End to end: register the built server (`claude mcp add allsmith -- cad-mcp --project <folder>`, or Codex's MCP config), ask the agent to build a part, open it in the app, check one undo step per action.
- Installer: install it silently into an empty folder, start the app and `cad-mcp` from there, uninstall. The question about the runtime (D25) appears when the hook is built with a `VC_RUNTIME_MINOR` that no computer has.
- Portable version: copy its folder to another place and start the app and `cad-mcp` from there. Then start the app with `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` set to an empty folder: it must say that WebView2 is missing.
- A slice is done when its listed tests pass.

## 12. Open questions and next steps

No question is open, and the owner has accepted all assumptions.

**Not done yet**

1. Try the installer on a computer without development tools.
2. Open exported STEP, STL and DXF files in other CAD programs.
3. Set up a build server that runs the tests.
