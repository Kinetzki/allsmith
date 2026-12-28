# allsmith: exploded view of an assembly (design)

**Status:** Agreed and built, B63 to B67. The owner has yet to judge the order of the parts · **Last updated:** 2026-12-29 · **Builds on:** [release 1](cad-foundation.md), [release 2](pcb-foundation.md) · **Test spec:** [exploded-view.tests.md](exploded-view.tests.md)

Numbers go on from those of [release 3](circuit-simulation.md) (R51, Q25, F74, D84, A461, S119, P12, B63), so every ID means one thing in all documents. What the three releases say still holds unless this document changes it.

## Decision brief

**What it is:** a switch in the Assemblies tab pulls the open assembly apart, so that every part stands by itself. A slider sets how far, from put together to fully apart. The parts leave in the order in which they lie on each other: screws on the side of their heads, a board out of its case, the lid above it. Agents get pictures of it, and a view on a drawing can show it.

**Open now:** nothing. The owner answered ten questions in three rounds (D85 to D94), asked for the slider (D84), and confirmed the defaults A461 to A483 on 2026-12-28.

**Decisions that shaped the design most:**
- D85: the parts leave in the order in which they lie on each other. That order is worked out from their shapes, in one new component, AssemblyExploder.
- D86: the exploded view is a way of looking, like the camera. Nothing of it is saved, except in a view on a drawing (D87).
- D90: all tools keep working while the parts are apart.
- D93: the switch is in the 3D view, so each pane has its own.
- D94: on a drawing, a distance between two parts that are apart has no number.

**Defaults that weigh most** (all in [section 8](#8-assumptions)):
- A463: fully apart means that each part is clear of those it lay on or in by 5 % of the assembly's largest extent.
- A466: a part in a case is lifted over its walls, and the lid goes above it.
- A470: the view begins fully apart, afterwards with the last setting.
- A471: switching frames the assembly. Dragging the slider leaves the camera alone.

**Build or buy:** build. Nothing on offer fits, see [section 2](#2-verified-facts-and-findings).

**Top risks:**
- The order looks wrong in an assembly unlike the two that were tried. The owner has yet to judge it. Whatever is corrected then holds for the window, pictures and drawings alike, because they take it from one place.
- Somebody takes a distance in the exploded view for a real one. Such a dimension has no value (D94).
- The plan for the 3D view of boards changes the same places in the code. This design is built first. Of that one, only slices that change other places are built beside it (D106 there).

## 1. Requirements

Whoever has put together an assembly wants to see what it consists of and how it goes together. Today that takes a second assembly in which every part is laid out by hand or by a script. The racing drone has one with 106 instances. It does not follow changes, and nothing leads from it back to the drone. The exploded view shows the same assembly pulled apart, as far as the user wants.

| ID | Requirement | Source |
|---|---|---|
| R51 | A user can switch the open assembly to an exploded view, in which every part stands by itself | user |
| R52 | A user sets with a slider how far the parts are apart, from put together to fully apart, and the picture follows while the slider is dragged | user |
| R53 | The exploded view shows how the parts go together: each one leaves on its free side, in the order in which they lie on each other | D85 |
| R54 | The exploded view follows every change to the assembly and its parts | follows from R51 |
| R55 | Looking at the exploded view changes nothing: positions, joints, checks, bill of materials and exported models are those of the assembly put together | D86 |
| R56 | An agent can get a picture of the exploded view, as far apart as it wants | D87 |
| R57 | A view on a drawing can show an assembly exploded. How far is saved with the view, and sheet and PDF show it | D87 |
| R58 | While the pointer is on a part in the exploded view, the part's name stands beside it | D89 |
| R59 | Selecting, joining and all other tools of the tab work while the parts are apart | D90 |

| ID | Quality attribute | Source |
|---|---|---|
| Q25 | Dragging the slider runs at 60 fps with an assembly of the size of Q2: 200 parts and 2 million triangles | as Q2, A482 |
| Q26 | An assembly of that size is apart within 2 s after the switch is pressed. The window stays usable meanwhile | A482; the racing drone takes less than 1 s (F78) |

**Non-goals**
- Steps by hand, directions set by hand, named exploded views (D86, D92).
- Components that lift off their board (D88).
- Numbers in circles and a parts list on drawings. They come later, in a plan of their own (D91). Names beside all parts and lines to their places (D89).
- Animations and videos (A471), STEP and STL files of the exploded state (A478).

**Constraints**
- No new dependency and no new version of the files.
- Earlier rules that matter most here: a broken shape never closes the app (Q1), one undo step for each change of an agent (D7), everything can be clicked (D12), broken things are kept and flagged (D14), files that can be compared (D19), 60 fps as A9 and A87 define it, dimensions as in A66, boards on drawings as in A140, panes as in A266.
- Two other pieces of work began on the same day. The plan for the 3D view of boards (R71, D101, A501, B71 and up) meets this one in five places, which are agreed: see [Shared with the 3D view of boards](#shared-with-the-3d-view-of-boards). The export for JLCPCB (D121, A521, B81 and up) touches none of this.

## 2. Verified facts and findings

| ID | Fact | Consequence |
|---|---|---|
| F74 | Shape and position are separate in the 3D view: a body is a shape plus a matrix (`SceneBody`), and a body that only moves costs the renderer one small write (`BodyBuffers::upload_changes`) | An exploded view changes no shapes and can follow a slider |
| F75 | When the window asks for a scene, it gets a list of all bodies, and highlights on replaced bodies are lost and set again (`scene_changes`, `Scene::update`) | The slider must not ask the program behind the window at every step |
| F76 | A picked face or edge is named by its body and its number, not by a place in space (`Pick`). The names of all bodies of an instance begin with `<instance>/`, those of a board and its components, too | Selecting and joining work on moved parts. A way belongs to an instance and holds for all its bodies |
| F77 | Drawing, picking, zooming to the pointer and "Fit" all go through the matrix of a body (`Body::to_world`) | One place in the renderer has to know where the parts are |
| F78 | P12, a throwaway prototype of the rules in [section 4](#assemblyexploder-new--pure), on copies of two real projects. Racing drone, 129 parts and 447,000 triangles: all 34 screws leave on the side of their heads, equal parts stay level, 279 x 273 x 492 mm fully apart instead of 131 mm high, 0.4 s. Keyboard, 215 parts and 475,000 triangles, tilted by 6°: clean layers from the screws to the keycaps, 0.8 s. With four times the triangles 0.8 s and 1.3 s, with the same ways. In neither of them does a part lie in another one at the end. All on one thread | The rules work, and one thread is enough |
| F79 | What did not work: away from the middle, 38 pairs of boxes of the drone still overlap. Along the joints alone, equal arms end up at different heights. With one vote for each joint, four screws from the side outvote the lid. Without looking beside a line, a screw stays in its hole. Without looking for walls, a board stays in its case under the lid. In 48 of 300 random assemblies, parts that go along with others ended up in a third one. When every caught part leaves along the axis of its joint, the camera is pulled sideways through its holder | Each of these is a rule of the new component with a test of its own |
| F80 | Li, Agrawala, Curless and Salesin (SIGGRAPH 2008) compute exploded views in the same way: parts leave in directions that nothing blocks, no further than needed. They assume that parts do not overlap | The approach is proven. Small overlaps, such as threads, need a tolerance |
| F81 | The viewer of Autodesk pulls models apart from the middle or by their structure, with a slider from 0 to 1 (`ExplodeExtension`: `setStrategy`, `setScale`) | Users know a slider for this |
| F82 | A question is answered from one version of the project, which holds no lock (`ProjectView`) | Working out the ways holds up no change |
| F83 | Drawings show the components of a board as boxes, also when their 3D shapes are loaded (`ComponentSolid::boxes`) | With the same boxes, window, picture and drawing get the same ways |
| F84 | The drawing engine gets the parts of a model through one function (`ModelSource::placed_parts`), and views that come from another one take over its model (`plan_view`) | One more value goes the same way |
| F85 | The window has a memory for how each pane looks at each document, as long as the project is open (`createDocumentMemory`) | Nothing new is needed for D86 and for several panes |
| F86 | Only the solver knows the axis of a joint (`assembly-solver/src/frame.rs`) | It has to give it out |
| F87 | A sheet has one scale for all its views | An exploded view, which needs more room, often needs a drawing of its own (A476) |
| F88 | The window works out by itself where the edges of a view lie on the sheet, from the places of the parts in the assembly (`useViewGeometry`, `viewEdges`) | In an exploded view these would lie beside the drawn lines. A drawn view therefore says where it shows each instance (`placements`), and the window takes the places from there |

**Build or buy:** nothing to buy. OCCT and `wgpu` offer nothing for this, and the methods of other programs are not libraries for Rust. The rules are small and work on meshes that the app already has.

## 3. Architecture

The assembly stays as it is. One new component works out the **way** of each part: where it goes until the assembly is fully apart. Whoever shows the assembly adds a share of that way to the place of the part. For the slider that is the renderer, so that nothing has to be asked while it is dragged. For pictures of agents and for drawings it is the session.

| Subsystem | Component | Status | Tier | Responsibility | Serves | File | Tested alone with |
|---|---|---|---|---|---|---|---|
| Modeling | AssemblyExploder | new | Pure | Works out the way of each part when an assembly is pulled apart | R51, R53, Q26 | `crates/modeling/assembly-exploder` | nothing, plain values |
| Modeling | AssemblySolver | modified | Pure | Gives out the axis of a joint | R53 | `crates/modeling/assembly-solver` | nothing, plain values |
| Documents | DocModel | modified | Pure | Keeps with a view how far it is exploded | R57 | `crates/documents/doc-model` | nothing, plain values |
| Session | Session | modified | Full | Tells whoever shows an assembly where its parts go | R51, R54, R55, R56, R57 | `crates/session/session` | a kernel, a project folder and a library that live in memory |
| Drawings | DrawingEngine | modified | Full | Draws a view of an exploded assembly | R57 | `crates/drawings/drawing-engine` | a kernel that is played |
| Rendering | Renderer | modified | Full | Shows bodies on their way | R51, R52, R59, Q25 | `crates/rendering/renderer`, `crates/rendering/renderer-web` | scenes built in memory, drawn without a window |
| Agent | AgentTools | modified | Full | Offers the exploded view to agents | R56, R57 | `crates/agent/agent-tools` | a session in memory |
| Desktop | AppShell | modified | Compact | Sends the ways along with a scene | R51, R54 | `apps/desktop/src-tauri` | the app without its window |
| Desktop | ViewportUI | modified | Compact | Pulls the open assembly apart by switch and slider | R51, R52, R54, R58, R59, Q25 | `apps/desktop/src/features/viewport` | a backend (`src/dev`) and a renderer that are played |
| Desktop | DrawingUI | modified | Compact | Sets how far a view is exploded | R57 | `apps/desktop/src/features/drawing` | a backend that is played (`src/dev`) |

```mermaid
flowchart LR
  subgraph Desktop
    V[ViewportUI] --> SH[AppShell]
    D[DrawingUI] --> SH
  end
  subgraph Rendering
    R[Renderer]
  end
  subgraph Agent
    AT[AgentTools]
  end
  subgraph Modeling
    X[AssemblyExploder]
    AS[AssemblySolver]
  end
  subgraph Drawings
    DE[DrawingEngine]
  end
  subgraph Documents
    DM[DocModel]
  end
  V --> R
  SH --> S[Session]
  AT --> S
  S --> X
  S --> AS
  S --> DE
  S --> DM
```

**Flows**
- R51: user → ViewportUI (switch) → AppShell → Session → AssemblySolver (axes) → AssemblyExploder (ways) → back with the scene → ViewportUI → Renderer
- R52: user → ViewportUI (slider) → Renderer. The program behind the window is not asked
- R53: AssemblyExploder
- R54: any change → Session → event → ViewportUI → as R51
- R55: no step above changes a document. Interference, bill of materials and export ask Session as before
- R56: agent → AgentTools → Session (bodies at their exploded places) → Renderer, as a picture
- R57: DrawingUI → AppShell, or AgentTools → Session → DocModel (saved with the view). When drawn: Session → DrawingEngine, which gets the parts at their exploded places from Session
- R58, R59: pointer → ViewportUI → Renderer (pick) → name, selection or form as before

**Seams**

S4, S15, S21, S23, S24 and S27 exist since release 1. The table says what they carry in addition.

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S119 | Session → AssemblyExploder | call | ways(items, links) | none, it always answers | T-SESSION-49 |
| S120 | Session → AssemblySolver | call | axis(parent side of a joint) | the joint still links its two parts, but does not count for the direction | T-SESSION-50 |
| S4 | Session → DrawingEngine | call | the parts of a model at `exploded` | failed view marked | T-SEAM-71 |
| S15 | AgentTools → Session | call | exploded_scene(assembly, exploded) | structured tool error | T-SEAM-72 |
| S21 | AppShell → Session | call | ways_apart(assembly) beside the scene | typed error to UI | T-SHELL-26 |
| S23 | ViewportUI → AppShell | Tauri IPC and events | whether ways are wanted; ways in the header | keeps last picture, shows error | T-E2E-29 |
| S24 | ViewportUI → Renderer | WASM call | setWays, explode | fallback or message | T-SEAM-73 |
| S27 | DrawingUI → AppShell | Tauri IPC | `exploded` in a view that is added or changed; in the sheet, where a drawn view shows each instance | error shown inline | T-DRAWUI-03, T-DRAWUI-05 |

**Repository layout**, with what this design adds or changes:

```
crates/
  documents/doc-model/src/drawing.rs, validate/drawing.rs     exploded in a base view
  modeling/assembly-exploder/                                 new
    src/lib.rs          ways(items, links), all that others use
    src/scale.rs        all lengths that depend on the size of the assembly
    src/direction.rs    the main direction
    src/space.rs        a direction as Z, and the box around something
    src/seen.rs         a part as it looks along a direction
    src/lines.rs        lowest and highest point of a part on parallel lines
    src/relation.rs     how two parts lie to each other on these lines
    src/walls.rs        walls on two opposite sides of a part
    src/order.rs        which one of two parts goes up, and how far
    src/tree.rs         what each part is joined to, seen from the one that stays
    src/sideways.rs     which parts leave another way, and on which side
    src/stack.rs        who lies on whom along one axis, and how far each one goes
    src/levels.rs       equal parts at the same height
    src/circles.rs      parts that lie on each other in a circle
    src/heights.rs      no further than needed, near to the part it is joined to
    src/groups.rs       the last check: groups go along and end up in nothing
  modeling/assembly-solver/src/frame.rs                       axis of a joint
  session/session/src/exploded.rs                             ways of an assembly, the last ones kept
  session/session/src/project_view/shapes.rs, drawings.rs     scene and parts at their exploded places
  drawings/sheet-model/src/lib.rs                             where a view shows each instance
  drawings/drawing-engine/src/view_plan.rs, render.rs, dimension.rs
  rendering/renderer/src/scene/mod.rs, viewport.rs            ways and share
  rendering/renderer-web/src/viewport.rs
  agent/agent-tools/src/catalog/render/view.rs, catalog/drawings.rs
apps/desktop/
  src-tauri/src/meshes.rs                                     ways in the header of a scene
  src/shared/ui/inputs.tsx                                    Slider, for both features
  src/features/viewport/exploded/                             setting, switch, slider, name beside the pointer
  src/features/viewport/scene/SceneSync.ts, ViewportController.ts
  src/features/drawing/forms/ViewForms.tsx, ViewDetails.tsx
  src/features/drawing/useViewGeometry.ts, model/edges.ts     edges where the view shows them
```

`tests/architecture` gets `assembly-exploder` with `doc-model` and `mesh-data`, and `session` may use it. The new crate is optimized in test builds, like `placer`, with a line in `Cargo.toml`. Tests lie in the crate's `tests/<name>/`, or beside the code of the window.

**Wired together in:** nothing new. Session calls AssemblyExploder directly, as it does AssemblySolver.

**Where a change goes:**
- Parts leave in another order or further apart: `crates/modeling/assembly-exploder` and nothing else.
- Numbers and a parts list on the sheet (D91): `drawing-engine/src/annotate`, `doc-model/src/drawing.rs` and `features/drawing`.
- A direction set by hand (D92): a field in `doc-model/src/assembly.rs`, and the items that Session hands to AssemblyExploder.

### Shared with the 3D view of boards

That plan was made at the same time. It fits itself to what this one leaves, and its D106 says which of its slices begin when. What the two have agreed:

| Place | This design | The other plan | Agreed |
|---|---|---|---|
| `scene_changes` | asks for ways and gets them in the header | a board becomes a third kind of model | One command. The ways are empty for a part and a board |
| `ViewportPane` | switch and slider | a switch between the flat and the 3D view of a board | The one only for assemblies, the other only for boards |
| Toolbar of the Assemblies tab | nothing (D93) | "Insert board" | Only that plan changes it |
| `render_view` | `exploded` | pictures of a board by itself (B74) | `exploded` is refused for a part and a board, with the reason |
| Bodies of a board | go along with their instance | copper and print are painted on the plate | All names keep beginning with `<instance>/`, so whatever is added there goes along, too |

## 4. Components

**Words used everywhere**, in the window, the tools, the code and the files:

- **Exploded view:** the assembly pulled apart. **Put together** and **fully apart** are its two ends.
- **`exploded`:** how far, from 0 (put together) to 1 (fully apart). The window shows it in percent.
- **Way:** where a part goes until it is fully apart, as a vector in mm. At `exploded` 0.4 it has gone 40 % of it.

### AssemblyExploder (new) · Pure
- **Interface:** `ways(items, links)` → one way for each item, and how many relations were turned round (rule 8). An item is an instance of a part or board: which one, its meshes with their places in the assembly, and whether it is grounded. A link is a joint: parent, child, and its axis if it has one. There is always an answer, never an error.
- **Rules,** in this order:
  1. *Direction.* The parts leave along the axis along which the largest ones are joined: the boxes around the joined children are added up for each axis (A462).
  2. *Who lies on whom.* Two parts whose outlines overlap, seen along the direction, are compared on parallel lines through the whole of the smaller one, 40 across its narrow side. Where all of one lies above the other on more lines than the other way round, it goes up. The clearer that is, the more the relation counts. Of two sheets that are thinner than the tolerance, the higher one goes up.
  3. *How far.* Until it is clear of everything that the other one has on the lines and on the four lines on each side of them. Walls on two opposite sides count, too (A466), when they stand along more than half of the part, or of themselves if they are shorter.
  4. *Caught.* When on most lines neither lies above the other, their middles decide, and the way is until their boxes are clear. That holds for two parts that are joined, for those that meet on more than a tenth of the lines or are close to each other on a quarter, and for one that stands between the walls of the other, such as a board in a frame. All others only stand beside each other.
  5. *Another way out* (A467). A part can leave sideways when its joint has another axis, when it is caught in the part it is joined to, or when it stands beside it. It takes the first free one of these: the joint's axis, then the two directions across. A ring on a shaft slides along it to the nearer end. What is joined to it and leaves along the same axis goes to the same side. When nothing is free, the part leaves like all others.
  6. *One stack for each axis.* For the main direction, and for each one in which parts leave sideways, rules 2 to 4 say who lies on whom among those that leave along it. What does not leave along an axis goes along with the part it is joined to, or keeps its place. So the nut under a bracket goes sideways with the bracket and comes off it downwards. A part that leaves sideways comes clear of the one it is joined to and of whatever stays beside it.
  7. *Equal parts* at the same height go as one (A465), unless they lie in each other.
  8. *Circles* (A483). Relations are taken from the clearest to the weakest. One that would close a circle is turned round, which cannot close another one. The free side of rule 5 comes before all of them.
  9. *Heights.* From the part that stays (A461), each part goes only as far as the relations need, and as near as it can to the part it is joined to. The others make way for it. Two that lie in each other all the same, such as a panel and the tab in its slot, get a relation by rule 4, and the heights are worked out once more.
  10. *Last check.* Parts with relations among each other that leave to the same side are a group. The group of the part that stays is placed first, then those with fewer joints between them and it. Each one goes along with what it is joined to. If one of its parts then lies in a part placed before, the group goes on along its direction until none does. What fewer than three lines see counts as touching.
- **Invariants:** at 1 no part lies in another one that it was clear of or only touched at 0, and what lay on another part and leaves in the same direction is clear of it by the gap (A463). The part that stays has no way. The same assembly always gets the same ways, however fine its meshes are.
- **What it does not see:** an edge that reaches into another part by less than the distance between two lines. Walls thinner than 1/512 of the assembly, except at the outer sides of a part. And a part that lies on one that leaves sideways without being joined to it keeps its place, while the other one slides out below it.
- Every limit is a share of the assembly's largest extent, so that a watch and a machine come apart alike: 5 % between parts (A463), 1/1000 for parts at the same height, 1/2500 of tolerance for parts that overlap a little, at least 1/5000 between two lines and at most 160 lines along a part.
- An item without a mesh, a triangle without area and numbers that are not finite count as nothing.
- Pure: no I/O.

### AssemblySolver (modified) · Pure
- **New:** `axis(side, topology)` → the direction along which the two sides of a joint meet, in the coordinates of the part on this side, or none: the normal of a flat face, the axis of a round one, the direction of a straight or round edge, and Z of the part when the joint sits at its origin. None when the face or edge is lost.
- Pure: no I/O.

### DocModel (modified) · Pure
- **New:** `ViewKind::Base` gets `exploded`, a number from 0 to 1. Left out it is 0, and 0 is left out of the file, so that existing drawings stay the same to the letter. Any other number is refused, and so is one above 0 when the model is not an assembly, both naming `kind.exploded`.
- Pure: no I/O.

### Session (modified) · Full
- **Interface,** new:

  | Operation | Input | Output | Errors | Idempotent? |
  |---|---|---|---|---|
  | `ways_apart` | assembly | a way for each instance that can be seen, for the version of the view | NOT_FOUND | yes, it only reads |
  | `exploded_scene` | assembly, `exploded` | the bodies of the scene at their exploded places, after waiting for 3D shapes for 45 s at most. Takes the place of `loaded_assembly_scene`, which was the same at 0 | NOT_FOUND, INVALID_ARGS | yes, it only reads |

  DrawingEngine gets the parts of a model through `placed_parts(model, exploded)`.
- **Items:** a part with all its bodies, or a board with its plate and the boxes of its components (F83). Instances of the same part or board are equal. Instances without a body are left out.
- **Links:** all joints between two instances with a body. The axis is that of the parent's side, turned as the parent lies in the assembly. A broken joint has none, because its parts do not lie as it says.
- **Data owned:** the last ways of each assembly, with a key of what they rest on: meshes, places, joints and what is grounded. Only in memory, gone with the project.
- **State machine:** none.
- **Invariants:** nothing here changes a document, the revision, the undo stack or the mark for unsaved changes. Bodies and ways of one answer belong to the same version.
- **Failure behavior:** a broken joint still links its parts. 3D shapes that do not load within 45 s are boxes, as before. An agent's transaction that is cancelled or out of time ends before the ways are worked out.
- **Security:** `exploded` is checked here, before anything else, so that the same rule holds for whoever asks.
- **Concurrency:** works on one version without a lock on the project (F82), so changes go on. When two ask for the same assembly at once, the ways are worked out once and the second one waits.
- **Observability:** logs duration, number of parts and triangles, and how many relations were turned round. No names.
- Depends on: AssemblyExploder, AssemblySolver, DrawingEngine

### DrawingEngine (modified) · Full
- **Interface:** `ModelSource::placed_parts(model, exploded)`. A view that comes from another one takes over its `exploded` together with its model. A drawn view of an assembly carries `placements`: where it shows each instance (F88).
- **Data:** none stored, as before.
- **Invariant:** never show a number that is not real. Parts are moved and never turned, so sizes within one part and all angles stay right. A distance between two parts has no value in an exploded view, and says why (D94).
- **Failure behavior:** as before, a view that cannot be drawn is marked and the others continue.
- **Security, concurrency, observability:** as before.

### Renderer (modified) · Full
- **Interface,** new in `Viewport`: `set_ways(ways)` replaces all ways, each with the beginning of the body names it holds for; `explode(share)` sets how far. For the web view they are `setWays` and `explode`.
- **Data:** ways and share, beside the bodies. A body that is added or replaced later gets its way, too.
- **Invariants:** drawing, picking, zooming and "Fit" use the same place for a body. Highlights and camera stay when ways or share change. At 0 the picture is the same as without ways.
- **Failure behavior:** a share outside 0 to 1 is limited to it, and one that is not a number changes nothing. Ways that are not finite are refused, and the old ones stay. A lost graphics device: as before.
- **Security, concurrency, observability:** as before.

### AgentTools (modified) · Full
- `render_view` gets `exploded` from 0 to 1, only for an assembly. For a part, 0 is the same as leaving it out. `from` shows everything where it then is, and `camera` is taken as it is given.
- `edit_drawing` takes `exploded` in a base view. Its description says so in one sentence and stays below 2,000 characters. `get_drawing` leaves `placements` out, like the drawn lines.
- **Failure behavior:** INVALID_ARGS naming `exploded`, before anything is drawn. The rest as before.
- **Security, concurrency, observability:** as before.
- Depends on: Session

### AppShell (modified) · Compact
- `scene_changes(model, known, exploded)`: the header also carries `ways`, each with the beginning of the body names and a vector. Only when they are asked for, and empty for anything but an assembly.
- **Failure behavior:** typed errors, as before. Runs in the background like every question for a scene.
- **Security:** as before.
- Depends on: Session

### ViewportUI (modified) · Compact
- **Interface:** the switch "Exploded view" (D93), right below "View" and "Fit" so that these stay in reach in a narrow pane, and while it is on, a slider at the lower edge of the 3D view with its percentage. The name of the part beside the pointer (A473).
- **State:** on or off and how far, for each pane and assembly, as long as the project is open (F85).
- When it is switched on, it asks for the scene with ways, hands them to the renderer, frames the assembly fully apart and then goes to the last setting. Each step of the slider goes to the renderer only. After a change it asks for the scene with ways again. Switching off needs no answer from anybody.
- **Failure behavior:** a question that fails shows its message, as before, and the last picture stays. An answer that comes after switching off is not used. When it takes longer than 0.3 s, the view says "Working out the order".
- **Security:** names are shown as text.
- Depends on: AppShell, Renderer

### DrawingUI (modified) · Compact
- A slider "Exploded" in the form for a new base view and in the details of one, only while its model is an assembly. Choosing another model sets it back to 0. In the details it takes effect with "Apply", like everything there.
- The edges that can be picked for a dimension lie where the view shows them (F88).
- **Failure behavior:** as before, an error is shown in the form.
- **Security:** as before.
- Depends on: AppShell

## 5. Key flows

The slider, and a change while the assembly is apart:

```mermaid
sequenceDiagram
  actor User
  actor Agent
  User->>ViewportUI: switches the exploded view on
  ViewportUI->>AppShell: scene_changes(assembly, known, exploded)
  AppShell->>Session: scene and ways_apart(assembly)
  Session->>AssemblyExploder: ways(items, links), unless they are kept
  AppShell-->>ViewportUI: revision 7, ways
  ViewportUI->>Renderer: setWays, explode(1), fit, explode(last setting)
  User->>ViewportUI: drags the slider to 40 %
  ViewportUI->>Renderer: explode(0.4), shown with the next frame
  Agent->>Session: changes a joint
  Session-->>ViewportUI: changed, revision 8
  ViewportUI->>AppShell: scene_changes(assembly, known, exploded)
  AppShell-->>ViewportUI: revision 8, changed bodies, new ways
  ViewportUI->>Renderer: updateBodies, setWays, in one step
```

The most important failure: the question for the scene fails, for example because the assembly was deleted in the meantime. The window keeps the last picture, shows the message and can still be switched back.

## 6. Security and errors

- **New input from outside:** one number, from agents and from project files. DocModel and AgentTools let only 0 to 1 through. No new paths, no new text.
- **Resources:** the work grows with the pairs of parts that lie above each other. It runs in the background, once for each assembly at a time, and takes about 1 s for an assembly of the size of Q2 (F78).
- **Errors** are the codes that exist: NOT_FOUND, INVALID_ARGS with the field.

## 7. Decisions

| ID | Question | Answer | Consequence | Round | Status |
|---|---|---|---|---|---|
| D84 | How does the user set how far the parts are apart? | With a slider in the exploded view, from put together to fully apart. The picture follows while it is dragged | The renderer knows the ways | 1 | user |
| D85 | Which way do the parts move? | In the order in which they lie on each other, each on its free side, screws on the side of their heads | AssemblyExploder | 1 | user (OQ-1) |
| D86 | Is the exploded view kept in the project? | No, it is a way of looking, like the camera. After opening the project, the assembly is put together | Memory of the window, no undo step | 1 | user (OQ-2) |
| D87 | Who gets it besides the 3D view? | Agents in their pictures, and drawings. There it is saved with the view | `render_view`, a field in a base view, DrawingEngine | 1 | user (OQ-3) |
| D88 | What is a single part on a circuit board? | The board stays whole, with everything on it | One way for each instance | 1 | user (OQ-4) |
| D89 | How does the user learn the names of the parts? | The name appears beside the pointer. No names beside all parts, no lines to their places | ViewportUI | 2 | user (OQ-5) |
| D90 | What happens to the view when a tool such as Joint is used? | It stays apart. All tools work, and after each change the parts take their new places | Picking at the exploded place | 2 | user (OQ-6) |
| D91 | Numbers in circles and a parts list on drawings? | Later, in a plan of their own | Non-goal here | 2 | user (OQ-7) |
| D92 | Can a wrong direction be corrected by hand? | Not at first. A part follows the axis of its joint, so another joint gives another direction | No new field in the assembly | 2 | user (OQ-8) |
| D93 | Where is the switch? | In the 3D view, beside "View" and "Fit" | Each pane has its own; PanelsUI stays as it is | 3 | user (OQ-9) |
| D94 | What does a distance between two parts say in an exploded view on a drawing? | Nothing, and it says why, also when the two happen to move alike | A rule in DrawingEngine | 3 | user (OQ-10) |

## 8. Assumptions

The owner confirmed all of them on 2026-12-28.

| ID | Default | If it is wrong |
|---|---|---|
| A461 | One part stays in its place: the grounded one, the largest of several grounded ones, or the largest of all. Of equal ones it is the lowest. The others leave to both sides of it | Another part stays, the distances are the same |
| A462 | The parts leave along the axis along which the largest ones are joined. Axes that differ by less than 1° count as the same. Without joints it is up and down (Z) | A rule in AssemblyExploder |
| A463 | Fully apart means that each part is clear of those it lay on or in by 5 % of the assembly's largest extent. The slider goes no further | One number |
| A464 | All parts move at the same time, straight and evenly. At 50 % each has gone half its way, so a long screw can still be in its hole | One part after the other would need steps in time |
| A465 | Equal parts at the same height stay level, like the four arms of the drone | A rule in AssemblyExploder |
| A466 | A part between walls on two opposite sides, such as a board in a case, is lifted over the lower of them. What lies above it goes further up | The board stays hidden in its case |
| A467 | A part whose joint has another axis, such as a screw from the side, leaves on its free side. So does one that is caught in the part it is joined to, or stands beside it. When no side is free, it goes up or down to where its middle lies, through the other part, as the camera of the drone does. That also holds for a screw from the side whose hole is not modelled | A rule in AssemblyExploder |
| A468 | A part goes along with the one it is joined to. Parts without a joint that lie on nothing stay where they are | Loose parts would need places of their own |
| A469 | A part with several bodies stays whole | Ways for bodies instead of instances |
| A470 | The first time, the view begins fully apart, afterwards with the last setting. At 0 % the assembly looks put together and the view is still on. The slider goes in steps of 1 %, also with the arrow keys | One number |
| A471 | Switching on frames the assembly as large as it is fully apart, switching off as it is put together. Dragging the slider and changes to the assembly leave the camera alone, and "Fit" shows what is there at that moment. The parts are at their places at once, without an animation | Parts leave the picture while the slider is dragged, or the picture jumps |
| A472 | Each pane has its own setting for each assembly. A new pane starts with that of the pane it was split from (A266) | One setting for all panes |
| A473 | The name beside the pointer is that from the list on the left. On a component of a board it is the component and the board, such as "U3 on Flight controller". It appears only in the exploded view, and not while the camera is moved | Text of a label |
| A474 | The components of a board count as the boxes that drawings show (A140), so that window, pictures and drawings show the same. When a 3D shape has been loaded, the parts can shift a little | Slightly different places in window and drawing |
| A475 | After a change, the picture waits for the new ways. Bodies and ways on the screen always belong to the same version | A change is seen sooner, with ways of the version before |
| A476 | On a drawing, only a base view of an assembly has the setting. Views that come from it show the same. The scale is that of the sheet, so an exploded view that needs another one gets a drawing of its own | A scale for each view would be a change to all drawings |
| A477 | A section through an exploded view cuts the parts where they are drawn | A rule in DrawingEngine |
| A478 | Interference, positions, bill of materials, STEP and STL always mean the assembly put together | Exports of the exploded state |
| A479 | The switch is grey, with the reason, while fewer than two parts can be seen, and the assembly is then shown put together | A switch that does nothing |
| A480 | An agent gives how far as a number from 0 to 1, and 0 when it says nothing. Anything else is refused, and so is a part or a board. An agent cannot switch the view in the user's window: `show_in_app` opens the assembly, as before | One more field in `show_in_app` |
| A481 | The version of the files stays 3, because the field is left out at 0 and no installer of 0.3.0 has been published. A build from before refuses a project with an exploded view on a drawing, and names it | Version 4 for all files |
| A482 | 60 fps while dragging and 2 s until the assembly is apart, both at the size of Q2 | Several threads, or ways that follow the picture |
| A483 | Parts that lie on each other in a circle, such as two hooks, have no right order. The weakest relation gives way | A rule in AssemblyExploder |

## 9. Build plan

**Prototype**

| Proto | Proves | Pass | If it fails |
|---|---|---|---|
| P12 | The order can be worked out from the shapes, fast enough | **Done on 2026-12-28:** F78, F79. Besides the two projects, 44 small cases with known results and 1,200 random assemblies were tried. In one of these, two parts still share a corner at the end, 0.2 of 720 mm², which fewer than three lines see. The prototype is thrown away | Order along the joints only, corrected by hand |

| ID | Slice | Components | Depends on | Done when |
|---|---|---|---|---|
| B63 | Walking skeleton: in the window, switch and slider pull an assembly apart whose parts lie on each other | AssemblyExploder (who lies on whom, how far, heights), Session (ways_apart), AppShell (ways in the header), Renderer (set_ways, explode), ViewportUI (switch, slider) | P12 | T-EXPLODE-01, T-SESSION-49, T-SHELL-26, T-RENDER-11, T-VIEW-05, T-VIEW-06, T-SEAM-73, T-E2E-29 |
| B64 | Real assemblies come apart in the right order | AssemblyExploder (all other rules), AssemblySolver (axis), Session (axes, boards) | B63 | T-EXPLODE-02, T-EXPLODE-03, T-EXPLODE-04, T-EXPLODE-05, T-EXPLODE-06, T-EXPLODE-07, T-EXPLODE-08, T-EXPLODE-09, T-EXPLODE-10, T-EXPLODE-11, T-EXPLODE-12, T-EXPLODE-13, T-EXPLODE-14, T-EXPLODE-15, T-EXPLODE-16, T-EXPLODE-17, T-EXPLODE-18, T-JOINT-06, T-SESSION-50, T-SESSION-51 |
| B65 | Working while the assembly is apart: changes, tools, names, several panes | Session (last ways kept), Renderer (picking, framing, wrong values), ViewportUI (changes, memory, names, failures) | B64 | T-SESSION-52, T-SESSION-53, T-RENDER-12, T-RENDER-13, T-RENDER-14, T-VIEW-07, T-VIEW-08, T-VIEW-09, T-VIEW-10, T-VIEW-11, T-VIEW-12, T-VIEW-13, T-E2E-30 |
| B66 | Agents get pictures of the exploded view | Session (exploded_scene), AgentTools (render_view) | B64 | T-SESSION-54, T-TOOLS-38, T-SEAM-72 |
| B67 | Exploded views on drawings, README and guide | DocModel, Session (parts for drawings), DrawingEngine, DrawingUI, AgentTools (edit_drawing) | B66 | T-DOC-24, T-DOC-25, T-SESSION-55, T-DRAW-08, T-DRAW-09, T-DRAWUI-03, T-DRAWUI-04, T-DRAWUI-05, T-TOOLS-39, T-SEAM-71, T-E2E-31 |

After every slice there is a portable build to try (D33), except as long as the owner wants none, which is so since 2026-12-28. So far T-E2E-29 and T-E2E-30 have run in the real window only with a debug version of the app. **Review after B64:** the owner pulls the racing drone and the keyboard apart and says whether the order reads like an assembly manual. If not, the rules are corrected before B66 and B67 rest on them. On 2026-12-29 the owner had B66 and B67 begin and has not said anything about the order yet. Pictures and drawings take over whatever is corrected later, because the ways come from AssemblyExploder alone.

**Beside the 3D view of boards:** both change `scene_changes`, `ViewportPane` and `render_view`. B71 begins with what B65 leaves of them, B73 and the slices after it begin when B67 is done (D106 of that plan).

## 10. Risks and rollout

| Risk | Likelihood | Impact | Mitigation | Test |
|---|---|---|---|---|
| The order looks wrong in an assembly unlike the two that were tried | medium | medium | All rules are in one component that is tested without the app; the owner judges after B64 | T-EXPLODE-15 |
| A distance between parts that were moved apart is taken for a real one | medium | high | It has no value on drawings, and checks and exports use the assembly put together | T-DRAW-09, T-SESSION-55 |
| A part stays hidden in another one | medium | medium | Walls, caught parts, and a last check of each part | T-EXPLODE-04, T-EXPLODE-05, T-EXPLODE-15 |
| The slider stutters | low | medium | No question to the program behind the window; one small write for each body | T-VIEW-06, T-RENDER-14 |
| A large assembly takes long | low | medium | In the background, last ways kept, switching off needs no answer | T-EXPLODE-16, T-VIEW-11 |
| Window, picture and drawing show different places | low | medium | The same ways for all, with the same boxes | T-SESSION-54, T-SEAM-71, T-SEAM-73 |
| Files of today change | low | high | The field is left out at 0 | T-DOC-24 |

**Rollout:** a portable build after each slice. The view is off until somebody switches it on, so there is no other switch to release it. B63 also names this design in `CLAUDE.md`. **Migration:** none. **Rollback:** up to B66 nothing is saved. From B67 on, a build from before refuses a project with an exploded view on a drawing (A481); setting it to 0 % makes it readable again.

## 11. Test plan

55 test cases, in the [test spec](exploded-view.tests.md): 46 unit, 6 integration, 3 e2e. By subsystem: Modeling 19, Documents 2, Session 7, Drawings 2, Rendering 4, Agent 2, Desktop 13, Cross-component 6. The commands stay those of the releases.

Highest-risk cases:
- T-EXPLODE-15: in 600 random assemblies, no part lies in another one at the end.
- T-EXPLODE-04: a board comes out of its case, and the lid lies above it.
- T-EXPLODE-03: screws leave on the side of their heads.
- T-DRAW-09: an exploded view shows no distance that is not real.
- T-SESSION-53: looking changes nothing and holds up nobody.
- T-VIEW-06: the slider asks nobody but the renderer.
- T-VIEW-07: a change while the assembly is apart.
- T-VIEW-13: a joint between two parts that are apart.
- T-DOC-24: drawings of today stay the same to the letter.
- T-RENDER-14: 60 fps while dragging.

**Skeletons:** none, because building began right after the design was confirmed. Each slice writes its tests.
