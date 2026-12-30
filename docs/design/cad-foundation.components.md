# allsmith: AI-drivable CAD, release 1 (components)

Design: [cad-foundation.md](cad-foundation.md) · Tests: [cad-foundation.tests.md](cad-foundation.tests.md)

For whoever works on a component: its card, the seams inside its subsystem, the key flows, and the defaults that the owner has accepted. Release 2 adds to several of these cards in [pcb-foundation.components.md](pcb-foundation.components.md).

Operation names are this design's own. External APIs are checked against installed sources at implementation.

## Documents

### DocModel (new) · Pure
- **Interface:** `parse(json)` → document, CORRUPT_FILE, UNSUPPORTED_SCHEMA_VERSION; `validate(doc, command)` → ok, INVALID_ARGS, NOT_FOUND; `apply`; `serialize` (stable order).
- **Data:** Project{schemaVersion, units, parts, assemblies, drawings}; Part{id, name, features, whether it is left out when several are exported at once (D126)}; Feature{id, kind, params}; sketch{plane, entities, constraints}; Assembly{instances, joints}; Drawing{sheet, title block, views, dimensions}, one sheet each. Ids are UUIDs; a feature references only earlier features. Stored in mm.
- Pure: no I/O.

## Session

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
| exportAll(exports), all of one revision; every file is made before the first one is written (D126, A558) | those of export, with the name of what could not be exported or written | yes with overwrite |

- **State:** Clean → Dirty on apply, undo or redo → Clean on save; closed for good after close. Revision only rises, also from one session to the next. Undo stack lasts the session.
- **Invariants:** a failed apply changes nothing; one successful apply is one undo step; agents must send baseRevision.
- **Failure behavior:** journal unwritable → continue with RECOVERY_UNAVAILABLE warning; headless save failure → roll back and report; kernel error → no change.
- **Speed:** projected views are kept by the state ids of what they show (up to 64 views and 2 million points), so a change projects only the views whose model changed.
- **Concurrency:** one command queue per session. Closing and locking agents out do not wait in it: a change that is still being built is then refused at the moment it would become current.
- **Observability:** structured log per command (actor, kind, revision, duration, error code), never model contents.
- **Security:** commands validated by DocModel before use.
- Depends on: DocModel, Rebuilder, AssemblySolver, DrawingEngine, DrawingExporter, KernelClient, ProjectStore

## Modeling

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

### Seams inside Modeling

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S8 | Rebuilder → SketchSolver | call | solve(sketch) | SKETCH_CONFLICT | T-SEAM-08 |

## Rendering

### Renderer (new) · Full
- **Interface:** setScene, updateBodies, camera, pick → body and reference, renderPng(view, size).
- **Data:** GPU buffers only.
- **Failure behavior:** WebGPU → WebGL2 → message; no adapter headless → RENDER_UNAVAILABLE; lost device recreated within 5 s, otherwise a message and "Try again" (A85). A browser allows a page 16 WebGL2 contexts and takes the oldest away for one more, so a view that is gone gives its own back at once.
- **Security:** mesh bounds checked. **Concurrency:** one scene per surface. **Observability:** adapter and frame-time log.

## Drawings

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

## Geometry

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
- **Concurrency:** the worker calls it on one thread. Tests use it on several, so STEP files are read and written one at a time: OCCT's tables for them have no lock.

### Seams inside Geometry

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S11 | KernelClient → KernelWorker | child-process pipes, framed binary | request and response with ids | kill, restart, typed error | T-SEAM-11 |
| S12 | KernelWorker → ShapeRefs | call | name, resolve | REF_LOST, REF_AMBIGUOUS | T-SEAM-12 |
| S13 | KernelWorker → OcctBridge | FFI | Result on every call | error response | T-SEAM-13 |

## Storage

### ProjectStore (new) · Full
- **Interface:** load, peek, save, writeExport(path, bytes, overwrite), store and remove imports, journal append, read (also over changed files) and clear, lock, whether the drive is fragile.
- **Data:** `project.json`, `parts/`, `assemblies/`, `drawings/` (one JSON file per id), `imports/` (STEP), journal, lock.
- **Invariant:** on disk there is always a complete old or new version (temp files, commit marker, rename). This relies on renames that survive a power loss, as on NTFS. FAT32 and exFAT, common on memory sticks, do not promise that, so the user is told (D29).
- **Failure behavior:** I/O error → SAVE_FAILED; files changed outside → EXTERNAL_CHANGE_CONFLICT.
- **Security:** file names come from ids, never user text; agent paths are canonicalized and must stay inside the project.
- **Concurrency:** one writer via lock; stale locks are taken over. **Observability:** log save and recovery outcomes.

## Agent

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
- **Interface:** project_info, get_model, get_topology, add_part, add_assembly, add_drawing, rename_item, delete_item, set_units, choose_for_export, add / edit / delete_feature, add_sketch, edit_sketch, edit_assembly, edit_drawing, get_drawing, undo, redo, check_interference, get_bom, render_view, import_step, export_file, run_script. A catalog of thin mappings, so more than 7 is accepted. No save tool (D21).
- **Errors:** `{code, message, details}`; no stack traces or outside paths.
- **Security:** strict schemas, unknown fields rejected, finite numbers, bounded strings. Names from projects and imports are returned only as data fields.
- **Failure behavior:** passes through session errors. **Concurrency:** Session queue. **Observability:** log tool name, duration, code.
- Depends on: Session, ScriptSandbox, Renderer

### ScriptSandbox (new) · Full
- **Interface:** `run(code, host)` → result and logs, SCRIPT_ERROR(line), SCRIPT_TIMEOUT, SCRIPT_MEMORY.
- **Security:** only the injected tool host; no modules, files, network or processes; fresh context per run. Scripts get every tool that reads or changes the design, but not run_script, render_view, undo, redo, import_step or export_file. A call of one of these is refused, saying what to do instead.
- **Invariant:** all-or-nothing, one undo step.
- **Failure behavior:** 30 s and 256 MB limits; user can cancel. A script stuck in a built-in operation that ignores the stop is left behind on its own thread; while 4 of those still run, new scripts are refused.
- **Concurrency:** holds the session transaction; user edits wait (A22). **Observability:** log duration and outcome, not source.

### Seams inside Agent

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S16 | AgentTools → ScriptSandbox | call with injected tool host | run(code, host) | whole script rolled back | T-SEAM-16 |
| S18 | AttachChannel → AgentTools | call | dispatch(tool, args, cancel) | structured tool error | T-SEAM-18 |
| S19 | McpServer → AttachChannel | named pipe | call(tool, args), cancel; the app and `cad-mcp` compare their protocol version first | APP_DISCONNECTED | T-SEAM-19 |
| S20 | McpServer → AgentTools | call (headless) | dispatch(tool, args, cancel) | structured tool error | T-SEAM-20 |

## Desktop

### AppShell (new) · Compact
- **Interface:** Tauri commands mirroring Session; the system's dialogs for files, among them the folder for several STL files with the question about files that are there already (A556, A557); settings; the events `session` (an agent's transaction started or ended, something changed at a revision, saved), `close-requested` and `close-cancelled`.
- **Failure behavior:** errors returned typed; after a panic the journal recovers work; a web view that does not react is stood in for by a system dialog when the window closes (A94).
- **Security:** minimal Tauri capability list, strict CSP, no remote content.
- Depends on: Session, AttachChannel

### ViewportUI (new) · Compact
- **Interface:** orbit, pan, zoom, standard views, select face or edge; a preview of one part or board, which only turns, moves and zooms (A596).
- **Failure behavior:** keeps the last frame and shows the error.
- **Security:** renders only session data.
- Depends on: AppShell, Renderer

### SketchUI (new) · Compact
- **Interface:** draw line, arc, circle, rectangle; constrain; dimension; drag.
- **Failure behavior:** rejected command leaves the sketch as the session reports it.
- **Security:** numeric input validated again by DocModel.
- Depends on: AppShell

### PanelsUI (new) · Compact
- **Interface:** feature tree, property forms, assembly list, settings, the list of parts to export as STL files (A554, A555), with the preview beside it and beside the lists for boards (A595, A597).
- **Failure behavior:** errors inline; no optimistic state.
- **Security:** names rendered as text, never HTML.
- Depends on: AppShell

### DrawingUI (new) · Compact
- **Interface:** place views and dimensions, export.
- **Failure behavior:** failed views and dangling dimensions shown distinctly.
- **Security:** export path comes from the system file dialog.
- Depends on: AppShell

### Seams inside Desktop

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S23 | ViewportUI → AppShell | Tauri IPC and events | meshes as binary | keeps last frame, shows error | T-SEAM-23 |
| S25 | SketchUI → AppShell | Tauri IPC | preview, apply | error shown, no local state | T-SEAM-25 |
| S26 | PanelsUI → AppShell | Tauri IPC | apply, query | error shown inline | T-SEAM-26 |
| S27 | DrawingUI → AppShell | Tauri IPC | apply, render, export | error shown inline | T-SEAM-27 |

## Key flows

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

## Accepted defaults

The owner has confirmed all of them.

| ID | Default |
|---|---|
| A1 | Agent access off until enabled; local pipe, current user. Besides it a port of this computer, if the user opens it (D58) |
| A2 | Headless server touches only the project folder. From release 2 it also reads three other folders (A149) |
| A3 | Scripts all-or-nothing, one undo step, 30 s and 256 MB |
| A4 | Imported STEP is a fixed base step |
| A5 | Undo lasts the session; journal recovers unsaved work |
| A6 | Millimetres and degrees by default |
| A7 | Drawings: base, projected, section views; linear, radial, diameter, angle dimensions; title block; PDF, DXF |
| A8 | Closed joint loops rejected; no motion simulation |
| A9 | 60 fps at 200 parts / 2M triangles; rebuild under 1 s; 30 s kernel limit |
| A10 | Offline; no accounts, telemetry, auto-update or code signing |
| A11 | Sketch solver is ezpz, swappable |
| A12 | Holes simple, counterbore, countersink; threads annotated; assemblies have a BOM |
| A13 | Export never overwrites unless asked |
| A14 | Lengths finite, above 0, at most 1,000,000 mm; pattern count 1–1000 |
| A15 | Unwritable journal warns but does not block editing |
| A16 | Headless save failure rolls the change back |
| A17 | Joints have no motion limits |
| A18 | STEP and project files capped at 200 MB |
| A19 | Agent paths confined to the project in attached mode too |
| A20 | Message caps: 32 MB agent pipe, 256 MB kernel |
| A21 | Script source at most 256 KB |
| A22 | User edits wait while a script runs; the user can cancel it |
| A23 | Screenshots at most 4096×4096 |
| A24 | Newer project versions refused; older upgraded on open |
| A25 | Kernel declared unavailable after 3 failed starts |
| A26 | Touching faces are not interference |
| A27 | A reference matching two faces counts as broken |
| A28 | Outside file changes block saving until reload |
| A29 | One writer per project (lock) |
| A30 | An attached server never falls back to headless |
| A31 | Closing with unsaved work asks to save, discard or cancel |
| A32 | Drawings use first-angle projection (ISO), switchable per sheet |
| A33 | A headless server refuses a project that has unrecovered work from the app |
| A34 | Holes are placed at the free-standing points of a sketch |
| A35 | A project folder must exist before it is opened; the headless server refuses a missing one instead of creating it |
| A36 | Files in the project folder that the app did not create are ignored and never deleted; imports no longer used stay on disk |
| A37 | A failed save is undone at once; a save cut off by a crash after its commit marker is finished on the next open; read-only project files make a save fail. When another program changed a file that the interrupted save had not replaced yet, that save is undone instead: the other version stays, and so does the unsaved work in the journal (A64) |
| A38 | Agents may not export onto the project's own files, nor use a network share other than the one holding the project. Links that lead to another computer are refused without contacting it |
| A39 | The recovery journal is capped at 1 GiB; a damaged one is reported and kept until the user discards it; until then editing continues with the A15 warning, but saving is refused. A journal that disappears while the project is open is started anew with all unsaved work |
| A40 | Drawing dimensions use the project's display units, named in the title block: up to 2 decimals in millimetres, 3 in inches, 2 for angles |
| A41 | A section plane that misses the model, or an empty model, marks that view failed; a view projected from a section shows the uncut model |
| A42 | Distances to round shapes use the axis or centre; a cone or torus has no single radius, so a radius on it is refused; an angle between faces runs through the material at an outer corner and through the gap at an inner one |
| A43 | Title block text that is too long shrinks to 60 %, then is cut with "…", on the screen and in the exported file alike; PDF pages are at most 5080 mm a side |
| A44 | Choosing a standard view also fits the whole model in the window |
| A45 | Unsaved work found after a crash has to be restored or discarded before anything else changes; restoring it is one undoable step |
| A46 | A step that crashed or timed out is tried again only when it or an earlier step is edited, or the user presses "Try again" on it (one undoable step), or the project is reopened, not after edits elsewhere |
| A47 | A step that depends on a broken step cannot be added or edited until that one is repaired |
| A48 | A project whose file list and files disagree is refused as damaged, naming the file; joint loops found in a file are flagged instead |
| A49 | A sketch on a face starts at the middle of the face's outer outline as it is at that step. It moves when an earlier step changes that outline's size, but not when holes are cut into the face or when later steps change or cover it |
| A50 | Edges that differ only in their position, such as the rims where two holes cross or the mitres of a round sweep, count as ambiguous (A27) and cannot be filleted one by one |
| A51 | Flush faces made by different steps stay separate faces |
| A52 | A cut that does not touch the body, or only touches its surface, is refused; a partial circular pattern puts its last copy at the given angle |
| A53 | The XZ plane faces the viewer of the front view (−Y), so a positive offset moves a sketch towards that viewer |
| A54 | Turning agent access off takes effect even if the setting cannot be saved; a project folder whose name a terminal could run as a command gets no ready-made setup command |
| A55 | Questions about unsaved work appear inside the window; a new project is placed with the system's save dialog |
| A56 | While sketching, snapping to a point shares that point and other snaps add a constraint; a line within 3° of level or upright is made exactly so. A circle drawn through a midpoint, a curve or the origin keeps a construction point there, which is no place to drill |
| A57 | Dragging with the left or middle button turns the model; with the right button or Shift it moves the view |
| A58 | The window makes only vertical and horizontal section cuts; slanted ones can be made by agents |
| A59 | Sketches that no step uses stay visible in the 3D view |
| A60 | Joining two faces that look at each other never leaves a part lying on its side or upside down: a joint's flip turns the child about the upright direction of the two faces, and for faces that look straight up or down about X |
| A61 | Revision numbers start at the time the project is opened, so what an agent read in an earlier run always counts as out of date (D20) |
| A62 | A file that an agent exports has to end in .step, .stp, .stl, .pdf or .dxf, whichever fits its format; the user may pick any name. Release 2 adds .zip and KiCad folders (A186) |
| A63 | A drawing is not exported when the geometry worker crashed or timed out while drawing it. A view that fails for another reason, such as a section beside the model, is exported with the reason in its place |
| A64 | "Restore" reads the project files again when they changed since the unsaved work was recorded, in case the user has put them back. If they still differ, the user decides (D28) |
| A65 | The documents of a project may take up 1 GiB together, besides the limit per file (A18) |
| A66 | In every view but an isometric one, a linear dimension leaves out what lies along the viewing direction; an isometric view shows the true distance. Distances to a flat face keep their true value and need a view that shows the face from the side or from straight ahead. A distance that would read 0, or a flat face seen at an angle, gets no number and says why. Radii, diameters and angles are always true |
| A67 | Every edit of a sketch stores the solved positions, so the next one starts from what the user sees. Points the user drags stay where they were dropped, or end as near to it as the constraints allow |
| A68 | While something is dragged in a sketch only the sketch follows; the part is rebuilt when it is dropped |
| A69 | A change that is still being built counts as unsaved work when the project is closed (A31) |
| A70 | Dimensions and views whose target is lost can still be moved, renamed and deleted |
| A71 | The path of a sweep has to start on the plane of its profile and lead out of it. An open path needs an end there; a closed one has to cross the plane and starts at the crossing nearest to the middle of the profile. Otherwise the step is refused, with the distance if the path does not reach the plane |
| A72 | A STEP file with more in it than solid bodies is imported without the rest, and the step says how many shapes were left out. Solids that cannot be read or repaired count as left out. A file without a usable solid is refused |
| A73 | A projected view stays in line with its parent and moves along with it (D30), as do the views projected from it. Dragging it stops at the parent, and changing its side puts it 90 mm away on that side. Sections stay where they are |
| A74 | PDF shows Latin, Greek and Cyrillic text. Hebrew comes out in reversed order, Arabic reversed and unjoined, and characters missing in the built-in font (Chinese, Japanese, Korean, Thai, Hindi, most emoji) as empty boxes; the text stays searchable. DXF carries every text unchanged |
| A75 | On a drawing sheet, clicks that add or delete something are ignored while the answer to an earlier change is still out |
| A76 | A change that leaves everything as it was, such as dragging geometry that cannot move, succeeds without a new revision or undo step |
| A77 | Deleting a curve in the window also deletes its end and centre points unless another curve uses them. Agents remove points themselves |
| A78 | An open form keeps only what the user entered. The rest follows the model, and Apply writes the entered fields over the current values |
| A79 | Changes, undo, redo and save from the window take effect in the order they were asked for. In a sketch, constraints and deletions are ignored while an earlier change is unanswered; drawing and dragging go on. "Finish sketch" waits for the last answer and stays in the sketch if that is a refusal |
| A80 | A new revolve starts with the model axis that lies in the sketch's plane (Z, or Y for a level sketch), and with none if no model axis does |
| A81 | A joint needs two different parts. Its form takes the first selected shape and the first one on another part |
| A82 | The form of a step that failed because a face or edge is gone marks those of its shapes that the finished part no longer has |
| A83 | A project lock (A29) that a network share dropped is taken again at the next access. While another program holds it, saving and journaling are refused |
| A84 | After a change, a click in the 3D view selects nothing until the picture and the list of faces show the same state. The old highlight stays until then |
| A85 | A lost graphics device is replaced within 5 seconds. If that fails, or the device reports an error, the 3D view stops, says why and offers "Try again", which starts a new renderer and fits the model in the isometric view |
| A86 | An edge is hidden by every wall that is at least about 1.4 pixels thick in the picture, and by a quarter of a pixel when the wall is seen straight on. Behind thinner slanted walls, and at the ends of lines, traces can show |
| A87 | 60 fps (A9) means that 95 % of the frames are finished within 16.7 ms, in the browser as well as without a window |
| A88 | The app's pipe belongs to the Windows user who runs the app. An MCP server that finds another user's pipe under that name behaves as if no app were running |
| A89 | When an agent cancels a script, the script ends and leaves nothing behind, also in the middle of a long rebuild. A single change that has begun is finished. When the agent's client goes away, a running script has up to 5 more seconds |
| A90 | A script that is over its 30 seconds (A3) fails, even when it caught the error and returned something. A rebuild that still runs then stops between two steps |
| A91 | When another program changed the project files or took the project over, a headless server refuses the change and opens the project again with the next call. The agent has to read the model first |
| A92 | The calls of one agent run one after the other, so a long script keeps its next call waiting |
| A93 | MCP clients are told that every tool is destructive that does more than read or add, although undo brings everything back. Some clients therefore ask the user before such a call |
| A94 | When the window does not show its question about unsaved work (A31) within 3 seconds, because it hangs or has crashed, the app asks in a system dialog, and asks again with the reason when saving fails. After Cancel there, a window that responds again does not ask the same once more |
| A95 | Every window of the app keeps its own agent access switch while it runs, and the settings file decides at the next start. A window that saves a setting changes only that one |
| A96 | An import that finishes after the user has gone on to something else does not open the new part |
| A97 | The installer brings the licenses of everything it contains. Building it stops for a library whose license is not listed |
| A98 | A face or edge that was the only one of its name when it was picked is found by that name alone, however its surroundings change. If it was one piece of a face and edits replace it by another piece of the same face, the reference follows without a report |
| A99 | The path of a sweep may not turn more tightly than the profile reaches towards the centre of the turn. The refusal names both sizes |
| A100 | A body of separate pieces cannot be shelled, and the refusal says so |
| A101 | A side of a loft is named after its curve in the first profile it touches. Where one curve leads to several sides, as from a circle to a square, each is named after all its curves |
| A102 | A sketch has at most 4000 points and curves and 2000 constraints, in project files too. The solver cannot be interrupted, and up to that size it needs about a second at most |
| A103 | A constraint that can hold on two sides (parallel, perpendicular, tangent, distance to a line) keeps the side on which the sketch is drawn. The other side is tried before a contradiction is reported, so an outline can turn over |
| A104 | A contradiction names just the constraints it needs. When it needs 12 or more, or lies among more than about 80 connected constraints, others can be named with them |
| A105 | What can still move is worked out for up to 500 connected points. In a larger group every point and circle counts as movable that has no fixed or radius constraint of its own |
| A106 | A step that names no body works on the latest one. When a broken step leaves open which body that is, the step is skipped instead of changing another body |
| A107 | When a part can be built but not shown, the step to blame is found by trying the part up to some of its steps. If it is the edited step, the edit is refused; otherwise the step is flagged and the rest is built without it |
| A108 | When a restarted geometry worker cannot build an earlier step again, that step is flagged. An edit that depends on it is refused and names it |
| A109 | When the geometry worker does not start (A25), the message says why and what the user can do. It is not tried again for the rest of the same change, or while the same project is being opened; the next change tries once more |
| A110 | A cutting line is shown only in the view that the section was made from, when that view sees the plane edge-on and both views can be drawn. It reaches 8 mm past the view, its arrows point the way the section looks, and both ends carry the letter from the section's name ("Section A-A" gives A), or the whole name if there is none |
| A111 | Restored over changed files (D28), every file that the unsaved work touched takes the work's version, and all others stay as they are on disk. The project then has every document that is there. The disk changes only at the next save, and one undo goes back to the files as they are |
| A112 | The notice about the drive (D29) comes each time the project is opened. A headless server writes it to its log. A drive whose file system Windows does not name gets no notice |
| A113 | The installer works for the current Windows user without administrator rights. It installs allsmith whether or not the runtime (D25) is there, and asks nothing when it runs silently. If the computer lacks Microsoft's WebView2, it downloads that |
| A114 | The portable version (D33) keeps its settings in the Windows profile and shares them with an installed one. A new build updates its folder in place, so shortcuts and agents that point to it keep working. Other files in the folder stay. While the app or an agent's server runs from it, nothing is updated. It brings neither the runtime (D25) nor WebView2. Without WebView2 the app shows where to get it and ends |
| A554 | The list shows every part of the project, in the order of the left panel, with a tick for each and one for all of them on top. A new part is ticked. A part without a body cannot be ticked. A part with a step that failed is marked, because its file shows what could be built without that step |
| A555 | The choice is sent only with "Export…", only for parts whose tick differs, and as one undo step. "Cancel" sends nothing. When the user gives up later, such as at the folder, the choice stays, and no files are written. The file of a part mentions the tick only while the part is left out, so all others stay as they are. A project in which a part is left out does not open in versions from before B86 |
| A556 | A file is called like its part and ends in `.stl`. Characters that Windows does not allow become `_`. Of several parts with the same name all but the first get a number, such as `Bracket (2).stl`. It counts all parts of the project, so a part keeps its file whichever others are exported |
| A557 | The user picks a folder, which may hold files already. They stay. When files of the same names are there, the app names them and asks once whether to replace them all, so a slicer can load the new ones from the same place, or to choose another folder. The key Enter replaces nothing. After "Cancel" nothing is written |
| A558 | All files show the project at the same revision. When one part cannot be exported, nothing is written, and the message names the part. Each file appears whole or not at all. When one cannot be written, such as on a full disk, the message names it, and those before it are there |
| A559 | A file holds what "Export STL…" writes for the part: all of its bodies, in mm, where they lie in the part. Each part gives one file, however often an assembly has it. The bill of materials says how many are needed |
| A560 | Agents see in `get_model` which parts are left out, and choose with `choose_for_export`. They export one part at a time with `export_file`, into the project, as before |
| A595 | The preview shows one model at a time: that of the line on which the pointer or the keyboard rests for a moment. This line is marked. At first it is the first ticked one. The model stays when the pointer leaves the list, so that it can be turned, also when such a drag ends on another line, or when the user goes to another program and comes back. The arrow keys go from line to line, and Tab leads from the marked line to its model |
| A596 | The model turns, moves and zooms as in the 3D view, with mouse and keyboard. Nothing in it can be selected or changed. The next model is seen from the same side, as large as it fits |
| A597 | Beside the parts that JLCPCB solders the preview shows their board, and lights up the components of the marked line. Those on the back are seen when the user turns the board |
| A598 | A board is shown with all of its components, whoever solders them |
| A599 | Where a part has no body yet, the preview says so, and for a board it says why. When the graphics cannot draw, it says so, too, and the export works all the same |
