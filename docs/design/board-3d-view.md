# allsmith: boards in 3D (design)

**Status:** Agreed and built (B71 to B75). What is left is the owner's look at their own boards, see [section 9](#9-build-plan) · **Last updated:** 2026-12-30 · **Builds on:** [release 1](cad-foundation.md), [release 2](pcb-foundation.md), [exploded view](exploded-view.md) · **Test spec:** [board-3d-view.tests.md](board-3d-view.tests.md)

Numbers begin where the [exploded view](exploded-view.md) leaves room for its own (R71, Q31, F91, D101, A501, S141, P14, B71), so every ID means one thing in all documents. What the earlier designs say still holds unless this document changes it.

## Decision brief

**What it is:** in the Boards tab, the picture of a board can be switched between 2D, as today, and 3D: the board with its components, to turn and to zoom. In the Assemblies tab, boards get a button of their own beside "Insert part", and the Boards tab can put the open board into an assembly. In a second step boards look real in 3D, with pads, tracks under the green and printing, in assemblies as well. Agents get the same pictures.

**Open now:** nothing. The owner answered six questions in two rounds (D101 to D106), and confirmed the defaults A501 to A530 on 2026-12-28 and A536 to A538 on 2026-12-29.

**Decisions that shaped the design most:**
- D101: two steps. First the board as assemblies show it today, then the real look, in both tabs.
- D102: the switch is in the picture, so each pane has its own, and a split view can show 2D and 3D side by side.
- D103: in 3D the user looks and selects. Drawing and moving stay in 2D.
- D104: boards get into an assembly by a button of their own, and from the Boards tab.
- D106: the exploded view is built first. At the owner's word all of this is built beside its last slices.

**Defaults that weigh most** (all in [section 8](#8-assumptions)):
- A505: what can be typed on the right, such as the position of a component, takes effect in 3D, too.
- A518: the colours are fixed: green, gold for bare copper, white printing. Those of a KiCad board are not read.
- A520: holes of vias can be seen only where the solder mask leaves them open.
- A514: "Put into an assembly…" asks which assembly, or makes a new one, and then opens it.

**Build or buy:** build. The app has the bodies, the renderer and the layers already, see [section 2](#2-verified-facts-and-findings).

**Top risks:**
- 3D shows something other than what the factory makes. Both 2D and 3D take what lies on a board from the same place (T-FLAT-06).
- The real look slows down large boards. It is worked out in the background when somebody looks, never inside a change, and P15 measured it on four real boards.
- The exploded view changes some of the same places. B71 begins when its part of the 3D view is finished (B65), the slices after it when what is left of it (B67) changes other places.

## 1. Requirements

Since release 2 a board can stand in an assembly and be seen there in 3D. Someone who lays out a board does not see it that way, because the Boards tab shows it flat only. Someone who looks for boards in the Assemblies tab does not find them, because they are at the end of a list behind a button called "Insert part". The owner missed both.

| ID | Requirement | Source |
|---|---|---|
| R71 | A user can switch the open board in the Boards tab between the flat picture and a 3D view, and back | user |
| R72 | The 3D view follows every change to the board, its components and their 3D shapes | follows from R71 |
| R73 | In the 3D view a user can select a component, sees its details and why a box stands in for it, and can enter its height. What is selected stays selected when switching | D103 |
| R74 | In the Assemblies tab, boards have a button of their own that puts them into the open assembly | user, D104 |
| R75 | From the Boards tab, a user can put the open board into an assembly that exists, or into a new one | D104 |
| R76 | A board looks in 3D like the finished one, with pads, tracks under the green and printing, in the Boards tab and in assemblies | D101 |
| R77 | An agent can get a picture of a board in 3D, and can show it to the user that way | D61 |

| ID | Quality attribute | Source |
|---|---|---|
| Q31 | A board of D39's size can be seen in 3D within 1 s after switching. 3D shapes that are still loading may follow, as in Q8 | A530 |
| Q32 | After a change, 3D shows it within 1 s, copper areas as soon as they are worked out. The change itself takes no longer than without 3D | A530 |
| Q33 | 60 fps with an assembly of Q2's size in which six boards have their real look | as Q2; six as in the racing drone |
| Q34 | What nobody looks at costs nothing: a board that stands in no assembly gets no bodies and loads no 3D shapes, and no board is painted, before somebody looks | A517 |

**Non-goals**
- Moving components, laying tracks or drawing in 3D (D103).
- Hiding the components, or choosing the colour of the board (D105).
- Inner layers, solder paste, bodies for vias, and a height for copper (A519, A523).
- STEP or STL files and drawings of a board that stands in no assembly. An assembly with the board gives them, as before (A525).
- 3D views of single footprints.

**Constraints**
- No new version of the files, and no dependency that the project does not have yet.
- Earlier rules that matter most here: a broken shape never closes the app (Q1), 60 fps as A9 and A87 define it, everything can be clicked (D12), broken things are kept and flagged (D14), one undo step for each change (D7), boxes for missing shapes (D47, A137, A216, A230), holes of the plate (A139, A217), joints to boards (A229), panes (D60, A265, A266), agents in the window (D61, A273).
- **Changes to what holds today:** D101 lifts the non-goal "tracks on the 3D plate" (A163) and the last part of A139, which says that the plate shows no vias and tracks. Vias still have no hole in it.
- **Other work of the same day:** the [exploded view](exploded-view.md) (B63 to B67) is confirmed and being built. What it shares with this design is in [section 3](#shared-with-the-exploded-view). The export for JLCPCB (D121, A531, B81) is written and will be finished before this begins. Both add to `api.rs` of the session and to the played backend in `src/dev`, in different places.

## 2. Verified facts and findings

| ID | Fact | Consequence |
|---|---|---|
| F91 | Only boards that stand in an assembly get bodies, "because nobody sees any other in space" ([solids.rs](../../crates/session/session/src/solids.rs)), and only their 3D shapes are loaded ([shape_loader.rs](../../crates/session/session/src/shape_loader.rs)) | Session has to make them for a board that is looked at by itself |
| F92 | Boards can be put into assemblies since release 2, at the end of the list in "Insert part". The button, the heading of the list and the hint of an empty assembly speak of parts only ([AssemblyToolbar.tsx](../../apps/desktop/src/features/panels/assembly/AssemblyToolbar.tsx), [InstanceForms.tsx](../../apps/desktop/src/features/panels/assembly/InstanceForms.tsx)) | What the owner missed is there but hidden: D104 |
| F93 | What a board looks like is worked out without the kernel: 70 ms for a plate with 500 holes, not optimized. In a copy of the racing drone, the first picture of an assembly with a board took 0.6 s, later ones less than 0.05 s | It can be done when somebody looks, not inside a change (A517) |
| F94 | A question is answered from one version without a lock (F82), and only bodies with another shape are sent to the window again ([meshes.rs](../../apps/desktop/src-tauri/src/meshes.rs)) | Working it out holds up nobody. The last bodies of a board are kept, so that what stays the same is not sent |
| F95 | `ModelRef` (part or assembly) is also what drawings, exports and checks take | What can be seen in 3D gets a type of its own, so that no board slips into a drawing |
| F96 | 2D and 3D call components alike, `component:<id>` and `loose:<id>`. In 3D an index follows, and in an assembly the instance stands before it | One selection can serve both (D103) |
| F97 | Both kinds of pictures stand in the same frame, with room for controls in its upper right corner (`CanvasFrame`), and there is a memory for each pane and document (F85). Both lose their camera when they are left. The flat one can be put back with what the renderer offers, the other one cannot | Renderer has to give out its camera |
| F98 | Features of the window may not use each other (T-ARCH-04). What stands as a box, its list and the field for the height belong to the assemblies today | They move to `shared` |
| F99 | KiCad opens its [3D viewer](https://docs.kicad.org/9.0/en/pcbnew/pcbnew.html) with Alt+3 | A key that many users know (A503) |
| F100 | P14: pictures of today with the outer layers drawn onto them by hand, for four boards of two real projects. As the flat picture has them, these layers have 69,000 to 332,000 triangles for each board | Six boards in an assembly stay below the 2 million of Q2 |
| F101 | P15, a throwaway prototype: the outer layers of the same four boards cut into areas that do not overlap, laid onto their plates and drawn by the app's own renderer. Boards of 30 to 40 mm: 17,000 to 44,000 triangles in 0.02 to 0.12 s. One of 346 mm: 122,000 triangles in 0.7 s, most of it for texts. 0.7 to 5.3 MB for a board. No flicker from close, from far and at a flat angle, with 0.01 mm between two layers | Fast enough for Q31 and Q32, and fewer triangles than the flat layers have |
| F102 | How long cutting takes depends on how often the lines of outlines cross. Two million crossings on each side take 3.5 s and 1.6 GB of memory when they form a grid, and 0.7 million 98 s when 397 tracks go out from one point. Two round outlines can cross at each of their lines, so pairs of whole outlines say too little. The largest samples of KiCad have up to 0.9 million pairs of lines on a side that could cross, because the boxes around them overlap, and 0.2 million that do. They are painted in 2 s | The work needs a limit that is counted before it begins (A526, A536) |
| F103 | A click finds the nearest surface, and a face is lit by drawing it once more in its own place ([pick.rs](../../crates/rendering/renderer/src/pick.rs), [painter.rs](../../crates/rendering/renderer/src/gpu/painter.rs)). Bodies of their own above the plate would catch clicks meant for it, and hide its light | The layers are painted onto the plate's own faces. Names, joints, highlights and the exploded view need no change |
| F104 | A shape has one colour for each face or none, and the renderer refuses any other number of colours ([shape.rs](../../crates/shared/mesh-data/src/shape.rs), [check.rs](../../crates/rendering/renderer/src/scene/check.rs)) | Runs of triangles get colours instead of faces |
| F105 | When copper areas have caught up, their board is announced once more with the same revision, and the 3D view leaves that out ([useScene.ts](../../apps/desktop/src/features/viewport/useScene.ts)) | With the real look it has to follow |

**Other findings**
- The demo that runs in a plain browser wrote scenes in the first format, `ASM1` ([encodeScene.ts](../../apps/desktop/src/dev/encodeScene.ts)), while the renderer reads `ASM2` since release 2, so the demo showed no 3D. Repaired with B72. B75 changes the format again, and from then on a test keeps both in step (T-SEAM-93).
- A KiCad board says how it is built up and which colours it has. The import leaves that out ([setup.rs](../../crates/library/kicad-format/src/board/setup.rs)), so the colours here are fixed (A518).

**Build or buy:** KiCad's 3D viewer is open source and its license would fit, but it is part of KiCad: written for its windows and its own data, and not able to run inside this window. The two libraries for areas and triangles are in the project already (`i_overlay` in CopperFiller, `i_triangle` in FlatView and BoardSolid).

## 3. Architecture

The board by itself gets the same bodies as in an assembly, made when somebody asks for them. The window shows them with the 3D view that parts and assemblies have. For the real look, one new component, BoardSurface, paints what lies on the two outer sides onto the faces of the plate. It takes that from FlatView, which already collects it for the flat picture.

| Subsystem | Component | Status | Tier | Responsibility | Serves | File | Tested alone with |
|---|---|---|---|---|---|---|---|
| Rendering | BoardSurface | new | Pure | Paints the outer sides of a board onto its plate | R76, Q32 | `crates/rendering/board-surface` | a small plate and board built in memory |
| Rendering | FlatView | modified | Pure | Gives out what lies on the outer sides of a board | R76 | `crates/rendering/flat-view` | a small board built in memory |
| Rendering | Renderer | modified | Full | Shows faces with several colours, and a camera from before | R71, R76, Q33 | `crates/rendering/renderer`, `crates/rendering/renderer-web` | scenes built in memory, drawn without a window |
| Boards | BoardSolid | modified | Full | Tells the faces of a plate apart by their colour | R76 | `crates/boards/board-solid` | a kernel that notes what it is asked |
| Session | Session | modified | Full | Tells whoever looks at a board in 3D what is to be seen | R71, R72, R73, R76, R77, Q31, Q32, Q34 | `crates/session/session` | a kernel, a project folder and a library that live in memory |
| Agent | AgentTools | modified | Full | Offers boards in 3D to agents | R77 | `crates/agent/agent-tools` | a session in memory |
| Desktop | AppShell | modified | Compact | Sends the window the bodies of a board, and puts the views in their places | R71, R72, R73, R77 | `apps/desktop/src-tauri`, `apps/desktop/src/app` | the app without its window |
| Desktop | ViewportUI | modified | Compact | Shows a board by itself | R71, R72, R73 | `apps/desktop/src/features/viewport` | a backend (`src/dev`) and a renderer that are played |
| Desktop | BoardUI | modified | Compact | Switches between 2D and 3D | R71, R73, R75 | `apps/desktop/src/features/board` | a backend that is played (`src/dev`) |
| Desktop | PanelsUI | modified | Compact | Offers boards for an assembly | R74 | `apps/desktop/src/features/panels` | a backend that is played (`src/dev`) |

```mermaid
flowchart LR
  subgraph Desktop
    B[BoardUI] --> SH[AppShell]
    V[ViewportUI] --> SH
    P[PanelsUI] --> SH
  end
  subgraph Agent
    AT[AgentTools]
  end
  subgraph Rendering
    R[Renderer]
    BS[BoardSurface] --> F[FlatView]
  end
  subgraph Boards
    SO[BoardSolid]
  end
  V --> R
  AT --> R
  AT --> SH
  AT --> S
  SH --> S[Session]
  S --> SO
  S --> BS
```

**Flows**
- R71: user → BoardUI (switch) → AppShell (puts the other view in place) → ViewportUI → AppShell → Session (board_scene) → BoardSolid → back → ViewportUI → Renderer
- R72: any change, or a 3D shape that is loaded → Session → event → ViewportUI → as R71
- R73: pointer → ViewportUI → Renderer (pick) → selection of the pane → BoardUI (details, reason, height) → AppShell → Session
- R74: user → PanelsUI (Insert board) → AppShell → Session
- R75: user → BoardUI (Put into an assembly) → AppShell → Session, one undo step → the window opens the assembly
- R76: Session → BoardSurface → FlatView (what lies on the outer sides) → painted plate, in every scene with this board → Renderer
- R77: agent → AgentTools → Session (loaded_board_scene) → Renderer, as a picture. Agent → AgentTools → AppShell → BoardUI (2D or 3D)

**Seams**

S15 to S82 exist since releases 1 and 2. The table says what they carry in addition.

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S141 | Session → BoardSurface | call | painted(plate, state) | none, it always answers, at worst with the plate as it is | T-SESSION-76 |
| S142 | BoardSurface → FlatView | call | outside(state) | none, it always answers | T-SURFACE-01 |
| S143 | BoardSolid → BoardSurface | constants | the colours of green, bare copper and board, so that all colours are in one file | none | T-SOLID-07 |
| S15 | AgentTools → Session | call | loaded_board_scene(board) | structured tool error | T-SEAM-92 |
| S17 | AgentTools → Renderer | call | picture of a board by itself | RENDER_UNAVAILABLE | T-SEAM-92 |
| S21 | AppShell → Session | call | board_scene(board), boxed_components(of) | typed error to UI | T-SHELL-46 |
| S23 | ViewportUI → AppShell | Tauri IPC and events | a board as what is shown; why it has no body | keeps last picture, shows error | T-E2E-49 |
| S24 | ViewportUI → Renderer | WASM call | camera, setCamera; faces with several colours | fallback or message | T-SEAM-93 |
| S26 | PanelsUI → AppShell | Tauri IPC | a board as a new instance | error shown inline | T-PANEL-43 |
| S51 | Session → BoardSolid | call | bodies of a board that stands in no assembly | box with the reason | T-SEAM-91 |
| S67 | BoardUI → AppShell | Tauri IPC | a board into an assembly; boxes and heights of a board | error shown inline | T-BOARDUI-15 |
| S82 | AgentTools → AppShell | call through the port `Host` | whether a board is shown in 2D or 3D | NOT_IN_APP, USER_BUSY, WINDOW_SILENT | T-E2E-52 |

**Repository layout**, with what this design adds or changes:

```
crates/
  rendering/board-surface/                          new
    src/lib.rs          painted(plate, state), all that others use
    src/regions.rs      which place of a side shows what
    src/plate.rs        the edge of a face, and the paint added to it
    src/colors.rs       the colours
  rendering/flat-view/src/board/outside.rs          new: what lies on the outer sides
  rendering/renderer/src/camera/mod.rs, gpu/vertices.rs, scene/check.rs
  rendering/renderer-web/src/viewport.rs            camera, setCamera
  shared/mesh-data/src/shape.rs, codec.rs           colours for runs of triangles, format ASM3
  boards/board-solid/src/plate.rs, holes.rs         colours of the plate's faces
  session/session/src/boards_in_space.rs            new: last bodies and paint of each board that is looked at
  session/session/src/solids.rs                     the body of a board, or why it has none
  session/session/src/shape_loader.rs, project_view.rs, project_view/shapes.rs, project_view/scene.rs, bodies.rs, api.rs
  agent/agent-tools/src/window.rs, catalog/app.rs, catalog/window.rs, catalog/window/place.rs, catalog/render/view.rs
apps/desktop/
  src-tauri/src/meshes.rs, queries.rs
  src/app/workspaces/BoardWorkspace.tsx             puts the 3D view into the board's pane
  src/app/agentQuestions.ts
  src/shared/boxes/                                 what stands as a box, moved from features/panels/assembly
  src/shared/state/documentMemory.ts                what a pane remembers, also what does not go on to another pane
  src/features/board/look/                          new: switch, memory of 2D or 3D and of the flat picture, what lies over 3D
  src/features/board/EdgeHint.tsx                   new: why there is no edge, with the button for it
  src/features/board/details/BoxInSpace.tsx         new: why a component is a box, with its height
  src/features/board/intoAssembly/                  new: "Put into an assembly…"
  src/features/board/board.css                      room for it in a narrow window
  src/features/board/FlatBoard.tsx                  new: the flat picture and its tools, taken out of BoardPane
  src/features/board/BoardPane.tsx, BoardToolbar.tsx, BoardTree.tsx, BoardPanel.tsx, details/ComponentDetails.tsx
  src/features/viewport/standpoints.ts              new: where each pane has left the 3D view of a document
  src/features/viewport/useComponentPicking.ts      new: clicks on the components of a board by itself
  src/features/viewport/ViewportPane.tsx, ViewportController.ts, useScene.ts, usePicking.ts, scene/sceneBody.ts
  src/features/panels/assembly/insertions.ts        new: what can be inserted, and why not
  src/features/panels/assembly/AssemblyToolbar.tsx, AssemblyTree.tsx, InstanceForms.tsx
  src/shared/model/members.ts                       a new occurrence of a part or board, for both ways into an assembly
  src/shared/flat/FlatPane.tsx, FlatController.ts   room for the switch in its corner, and where it was left
  src/shared/renderer/CanvasFrame.tsx               the corner for the options of a view, flat or in 3D
  src/dev/encodeScene.ts, modelScene.ts, boardBodies.ts
```

`tests/architecture` gets `board-surface` with `electronics-model`, `electronics-state`, `flat-view` and `mesh-data`, and `session` may use it. The new crate is optimized in test builds, like `copper-filler`, with a line in `Cargo.toml`. Tests lie in the crate's `tests/<name>/`, or beside the code of the window.

**Wired together in:** `apps/desktop/src/app/workspaces/BoardWorkspace.tsx` hands the 3D view to the board's pane, because features do not know each other (F98). Session calls BoardSurface directly, as it does BoardSolid.

**Where a change goes:**
- Another colour: `crates/rendering/board-surface/src/colors.rs` and nothing else. One that the user chooses (D105) also needs a field in the board.
- Something new on an outer layer, such as another kind of drawing: `flat-view/src/board`, and it is in 2D and 3D.
- Another thing that can be done in 3D: `features/board/look`, and the pointer in `features/viewport`.

### Shared with the exploded view

Both designs change some of the same places. What the exploded view adds to them is there when the slice that needs it begins (D106): `scene_changes` and `ViewportPane` since B65, `render_view` with B66.

| Place | What the exploded view leaves | What this design does with it |
|---|---|---|
| `scene_changes` | a third argument that asks for ways, and `ways` in the header | A board becomes a third kind of model. Its ways are always empty |
| `ViewportPane` | its switch and slider, only for assemblies (D93) | The switch between 2D and 3D, only for boards, comes from outside through one more property |
| Toolbar of the Assemblies tab | nothing | "Insert board" |
| `render_view` | `exploded`, refused for a part | Also refused for a board |
| Bodies of a board | go along with their instance by the beginning of their name | No body is added, because the paint belongs to the plate. The table there speaks of bodies of their own, which F103 has made unnecessary |
| `exploded_scene` | bodies at their exploded places | Shows painted plates, too. The ways are worked out from the plain ones, so they stay the same |

## 4. Components

**Words used everywhere**, in the window, the tools, the code and the files:

- **2D** and **3D:** the two views of a board, and what the switch says.
- **Plate:** the bare board as a body, as in release 2.
- **Paint:** what lies on the two outer sides of a board, as it is seen on the plate.
- **Solder mask**, or the green: what covers a board. It has **openings** for pads.
- **Box:** stands in for a component without a 3D shape, as in release 2.

### BoardSurface (new) · Pure
- **Interface:** `painted(plate, state)` → the plate's shape with the paint on it. There is always an answer, never an error.
- **Rules:**
  1. *What lies where* comes from FlatView, for the front and for the back, so that 2D and 3D cannot differ.
  2. *What is seen.* Copper in an opening is bare. An opening without copper shows the board itself. Copper outside of openings shows through as a lighter green, and all the rest is green. Printing lies on the green. The hole of a via is a dark dot where an opening leaves it free (A520).
  3. *Where it ends.* Printing ends at openings (A521), and everything ends at the edge, the cut-outs and the holes that the plate really has (A217).
  4. *How deep.* The paint goes down into the plate and never up: printing and dots lie at the height of the face, copper and bare board 0.01 mm below, the green 0.02 mm below. So nothing stands out, components stand on it, and lines along edges stay visible.
  5. *To whom it belongs.* All paint of a side belongs to that one face of the plate. Faces and edges keep their numbers.
  6. *Limits* (A526, A536). More than 2 million lines on a side, more than 2 million pairs of them that could cross, or more than a million triangles: the plate stays as it is. Lines and pairs are counted before the work begins (F102).
- **Invariants:** no place of a side has two surfaces at the same depth. The green is as large as the face and lies below all others, so there is no gap in it.
- The two sides, and the kinds of surfaces on them, are worked out at the same time on several threads. Two very full sides follow one after the other, because they need less memory that way (F102).
- Pure: no I/O.
- Depends on: FlatView

### FlatView (modified) · Pure
- **New:** `outside(state)` → for each outer side the copper, the openings in the solder mask and the printing, and the holes of vias, as closed outlines in nanometres. They come from the same collection that `board` draws from. Left out are outlines of areas, keep-outs, open connections, numbers of pads, inner layers, paste and all layers for people (A519), and also components that wait beside the board, and the spot that the flat picture draws for clicks where a via has no ring.
- Pure: no I/O.

### Renderer (modified) · Full
- **Interface,** new in `Viewport`: `camera()` gives out where the viewer stands, as a list of numbers that only the renderer reads, and `set_camera(camera)` goes back there. For the web view they are `camera` and `setCamera`.
- A shape carries colours for runs of triangles instead of one for each face. The format in which scenes travel becomes `ASM3` (`mesh-data`). A face can have several colours, and is still one thing to click and to light.
- **Data:** none stored, as before.
- **Invariants:** a camera that was given out and set again shows the same picture in a view of the same size. A click gives the face, whatever its colours.
- **Failure behavior:** a camera with a wrong number of values, or with one that is not finite, is refused and the old one stays. Colours that do not add up to the triangles of their shape are refused, as bad meshes are. A lost graphics device: as before.
- **Security, concurrency, observability:** as before.

### BoardSolid (modified) · Full
- **New:** the plate's shape has colours: green above and below, the colour of the board itself at its edge, at cut-outs and in plain holes, gold in plated holes.
- **Data, invariants, failure behavior, security, concurrency, observability:** as before. The kernel's solid has no colours, so STEP and STL files, drawings and checks stay as they are (A525).

### Session (modified) · Full
- **Interface,** new:

  | Operation | Input | Output | Errors | Idempotent? |
  |---|---|---|---|---|
  | `board_scene` | board | its plate and components as bodies, with boxes for shapes that are still loading, or why it has none | NOT_FOUND | yes, it only reads |
  | `loaded_board_scene` | board | the same after waiting for 3D shapes and copper areas, 45 s at most | NOT_FOUND, INVALID_ARGS with the reason | yes, it only reads |
  | `boxed_components` | an assembly, or now a board | as before, without an instance when a board is asked for | NOT_FOUND | yes, it only reads |

- The bodies of a board by itself are those that it has in an assembly. They are called the same, without the instance in front (F96).
- With the real look, every scene with a board shows the painted plate: of a board by itself, of an assembly, and exploded.
- **Data owned:** the boards that somebody has looked at by themselves, with their last bodies, and the last painted plate of each board with what it rests on: the plate and one version of the board. Only in memory. It is gone with the project, and a board's share with the board.
- **State machine:** none.
- **Invariants:** nothing here changes a document, the revision, the undo stack or the mark for unsaved changes. Nothing is worked out inside a change, and nothing for what nobody looks at (Q34). What looks as before keeps its shape, so that it is not sent again.
- **Failure behavior:** a board without a usable edge has no bodies but a reason (D14). When the paint fails, the plate stays plain, with a line in the log. 3D shapes that do not load within 45 s are boxes, as before. An agent's transaction that is cancelled or out of time ends the waiting.
- **Security:** as before. The limits of BoardSurface hold for boards from files that others made.
- **Concurrency:** works on one version without a lock on the project (F94), so changes go on. When two ask for the same board at once, it is worked out once and the second one waits. 3D shapes of boards that are looked at are loaded in the background with those in assemblies, one after the other, and changes go first (A179).
- **Observability:** logs duration, triangles, and when a limit was reached. No names.
- Depends on: BoardSolid, BoardSurface

### AgentTools (modified) · Full
- `render_view` takes a board. It waits for 3D shapes and copper areas (A528). `camera` counts in the board's own coordinates, with z = 0 at the underside. `exploded` is refused.
- `show_in_app` takes `view` for a board, `2d` or `3d`, and 2D when it is left out (A529). In 3D, `items` can only be components, and `at` is refused. `app_info` says for each pane with a board which view it shows.
- **Failure behavior:** INVALID_ARGS that names the field, before anything is drawn or shown; for a board without a body also the reason. The rest as before.
- **Security, concurrency, observability:** as before.
- Depends on: Session, Renderer, AppShell

### AppShell (modified) · Compact
- `scene_changes(model, known, exploded)` takes a board as well. The header then also says why there is nothing to see, if so. The question for boxes takes an assembly or a board.
- In the window, `BoardWorkspace` puts the flat or the 3D view into the pane, and `agentQuestions` answers and follows agents for both.
- **Failure behavior:** typed errors, as before. Runs in the background like every question for a scene.
- **Security:** as before.
- Depends on: Session

### ViewportUI (modified) · Compact
- **Interface:** the 3D view takes a board, and controls from outside for its corner.
- A click on a component selects it in the pane, as in 2D (A506). What is selected there is lit, whoever selected it.
- **State:** the camera of each board for each pane, as long as the project is open (A502).
- Follows changes and 3D shapes as for an assembly, and with the real look also copper areas that have caught up (F105).
- **Failure behavior:** a question that fails shows its message, and the last picture stays, as before. A board without a body shows the reason in the middle, and without an edge also the button that 2D has (A509).
- **Security:** names and reasons are shown as text.
- Depends on: AppShell, Renderer

### BoardUI (modified) · Compact
- **Interface:** the switch "2D" and "3D" in the upper right corner of both views (A503). "Put into an assembly…" in the toolbar (A514).
- **State:** 2D or 3D for each pane and board, as long as the project is open (A501), and where the flat picture was (A502).
- In 3D the tools for drawing rest, and so do their keys (A504). Lists, details and what the router shows stay (A505, A510, A511). The details of a component that a box stands in for say why, and take its height (A507).
- **Failure behavior:** what is refused is shown in the form or at the field, as before, and nothing changes.
- **Security:** as before.
- Depends on: AppShell

### PanelsUI (modified) · Compact
- "Insert board" in the toolbar and above the list, with its own form. "Insert part" offers parts only (A513).
- **Failure behavior:** as before, an error is shown in the form.
- **Security:** as before.
- Depends on: AppShell

## 5. Key flows

Switching to 3D, and a change while it is open:

```mermaid
sequenceDiagram
  actor User
  actor Agent
  User->>BoardUI: presses "3D"
  BoardUI->>ViewportUI: takes the place of the flat picture
  ViewportUI->>AppShell: scene_changes(board, nothing known)
  AppShell->>Session: board_scene(board)
  Session->>BoardSolid: plate, components, boxes
  Session->>BoardSurface: painted(plate, state), unless it is kept
  AppShell-->>ViewportUI: revision 7, bodies
  ViewportUI->>Renderer: setScene, then fit or the camera from before
  Session-->>ViewportUI: 3D shapes of this board are loaded
  ViewportUI->>AppShell: scene_changes(board, known)
  Agent->>Session: moves a component
  Session-->>ViewportUI: changed, revision 8
  ViewportUI->>AppShell: scene_changes(board, known)
  AppShell-->>ViewportUI: revision 8, the moved bodies and the plate
  Session-->>ViewportUI: copper areas of revision 8 have caught up
  ViewportUI->>AppShell: scene_changes(board, known)
  AppShell-->>ViewportUI: the plate
```

The most important failure: the board loses its edge while it is shown, for example because its sketch is deleted. The next scene has no bodies but the reason, the view shows it with the button "Set the edge…", and the board is back as soon as it has an edge again.

## 6. Security and errors

- **New input from outside:** the id of a board and one word, `2d` or `3d`, from agents. Both are checked before anything happens. No new paths, no new text.
- **Boards from files that others made** can have any number of lines. BoardSurface counts what could cross before it begins, and stays plain above its limit (A526, A536). One filled line that crosses itself without end is refused with the file it is in (A538). A plate has at most 20,000 sides, as before.
- **Resources:** the paint of a board is 0.7 to 5.3 MB (F101) and is sent again after each change to that board while it is shown. One version is kept for each board.
- **Errors** are the codes that exist: NOT_FOUND, INVALID_ARGS with the field or the reason, RENDER_UNAVAILABLE.

## 7. Decisions

| ID | Question | Answer | Consequence | Round | Status |
|---|---|---|---|---|---|
| D101 | What does a board look like in 3D? | Both, in two steps: first as assemblies show it today, a green plate with holes, real shapes and boxes. Then the real look with pads, tracks under the green and printing, in assemblies as well | B71 shows what exists, B75 adds BoardSurface | 1 | user |
| D102 | Where is the switch between 2D and 3D? | In the picture, in its upper right corner | Each pane has its own, so a split view shows both side by side | 1 | user |
| D103 | What can be done in 3D? | Look and select: turn, zoom, click a component for its details and its height. What is selected stays selected when switching. Editing stays in 2D | One selection for both views; tools rest in 3D | 1 | user |
| D104 | How does a board get into an assembly? | With a button of its own, "Insert board", beside "Insert part" and above the list on the left. And from the Boards tab, with "Put into an assembly" | PanelsUI and BoardUI | 1 | user |
| D105 | Can the components be hidden, or the colour of the board be chosen? | Neither | Boards are always green, with everything on them | 2 | user |
| D106 | In which order are this design and the exploded view built? | The exploded view first, all of this after it. The owner had slices brought forward: on 2026-12-28 B72, because it changes no file that the exploded view changes, and on 2026-12-29 B71, because B66 and B67 change other places than it does, and later that day B73 and everything after it, beside B67 | B71 begins with what B65 leaves, B73 with what B66 leaves. B72 is built beside both | 2 | user |

## 8. Assumptions

The owner confirmed A501 to A530 on 2026-12-28, and A536 to A538 on 2026-12-29.

| ID | Default | If it is wrong |
|---|---|---|
| A501 | A board opens in 2D. Each pane remembers for each board whether it showed 2D or 3D, as long as the project is open, and a new pane starts like the one it was split from | One value |
| A502 | Both views come back as they were left in their pane: the flat one with its place and zoom, the 3D one from the same angle. The first time, 3D shows the whole board from the corner above, like a part. A new pane does so, too (A266) | The view jumps each time |
| A503 | The switch is two buttons, "2D" and "3D", above "View" and "Fit", so that it has the same place in both views and a double click does not go back or hit something else. Alt+3 goes to the other view, as KiCad's key for its 3D viewer | Another key |
| A504 | In 3D the tools for drawing, moving, suggesting and routing are grey and say "Switch to 2D to draw", and so are the choices of layer and grid. Their keys do nothing, so F fits and 1 to 7 turn the view, as in every 3D view. Switching puts away what is in the hand. "Board setup" and "Put into an assembly…" work in both | Tools that switch to 2D by themselves |
| A505 | The lists on the left and the details on the right are the same in both views. What can be typed or switched there takes effect in 3D, too, such as the position of a component or "Locked". D103 is about working in the picture | Fields that are grey in 3D |
| A506 | A click selects a component as in 2D, with Ctrl or Shift several. The plate, printing and copper cannot be selected in 3D, and a click on them or beside the board clears the selection. A track or text that was selected in 2D stays selected and has its details on the right, but nothing is lit | More bodies to click |
| A507 | In 3D, the details of a component that a box stands in for say why, and take its height, which holds for all with this footprint (A227). Above the view stands how many components are boxes, with a list, as in an assembly. 2D shows neither | The height only through an assembly or the footprint |
| A508 | What needs a place in the flat picture leads to 2D: a click on a problem, "Show on the board" in an assembly, "Draw the edge" in the setup of the board, and "Place", which puts a component into the hand. A component that is chosen in the list on the left stays in 3D and is lit, and the camera stays | 3D would have to turn to a place |
| A509 | Without an edge, 3D shows the same hint and button as 2D. When a board cannot be a body for another reason, the view says which | An empty view |
| A510 | The list of layers is left out in 3D, because it would change nothing there. Components of both sides are always shown | A list without effect |
| A511 | While the router works, or an agent works on the board, 3D can be looked at. Progress and "Stop" are where 2D has them | 3D is closed during that time |
| A512 | 3D shapes appear one after the other, with boxes until then, as in assemblies | A wait before the first picture |
| A513 | "Insert part" offers parts only, "Insert board" boards only. Each is grey and says so when the project has none. The list on the left is called "Parts and boards in this assembly", and an empty one says "Insert a part or a board to start." | Boards in both forms |
| A514 | "Put into an assembly…" is a button in the toolbar of the Boards tab. It asks for the assembly, with the last one that was open first and "New assembly" at the end, and for "Fixed in place", which is on when the assembly is empty. If the board is in there already, the form says so and still adds another one. Then the assembly opens | A form with other questions |
| A515 | A new assembly gets the name that the button "New" would give it. Assembly and board are one undo step | It is called like the board |
| A516 | The board lies at the origin of the assembly, not turned, as with "Insert part" | A place to choose in the form |
| A517 | Bodies and paint are worked out when somebody looks, not inside a change. Once a board has been looked at in 3D, its 3D shapes stay loaded until the project is closed | They are loaded anew each time |
| A518 | Fixed colours: green, lighter where copper lies below, gold for bare copper and plated holes, yellowish brown for the board itself at its edge and in openings, white printing | A colour for each board, and reading KiCad's |
| A519 | Seen are the outer copper, solder mask and printing. Not seen are inner layers, solder paste, outlines for people such as courtyards, and open connections | One more kind of paint |
| A520 | The hole of a via is a dark dot where the solder mask leaves it open. Where the mask covers it, as on most boards, it cannot be seen. The plate has no hole for it (A139) | Holes in the plate, and many more triangles |
| A521 | Printing ends at openings of the solder mask, at the edge and at holes, as on the finished board | White on pads |
| A522 | Sizes are the real ones: what is seen has the same outlines as in 2D and in the files for the factory | Other outlines in 3D |
| A523 | The paint has no height that can be seen. Its layers lie 0.01 mm apart, inside the plate, and tracks are not raised | Bodies for copper |
| A524 | After a change, tracks are right at once, and copper areas follow when they are worked out, as in 2D. Pictures for agents wait for them | A wait after each change |
| A525 | Joints, the interference check, drawings, STEP and STL work with the plate as before. None of them shows paint | Changes to all of these |
| A526 | A board is shown without paint when more than 2 million pairs of outlines could cross on a side, or when it needs more than a million triangles. The largest real one has 0.8 million pairs and 122,000 triangles. The log says so | One number |
| A527 | Boxes stay blue-grey, or orange when the height is not known (A230). They also hide the pad of a solder point that has a height. Since B94 they are [simple bodies](part-shapes.md) in the colours of parts (D134) | Another rule for flat boxes |
| A528 | A picture of a board for an agent waits up to 45 s for 3D shapes, as with assemblies (A228), and for copper areas | Pictures with boxes |
| A529 | An agent that shows a board without saying how gets 2D, as today, also when the user has it open in 3D. In 3D it can select components, but not turn to a place | It stays in 3D |
| A530 | 1 s until a board of D39's size is seen in 3D, and 1 s until a change is seen there | Paint that follows later |
| A536 | A526 counts pairs of lines, of which outlines consist, instead of pairs of whole outlines, and more than 2 million lines on a side are too many as well. Two round outlines can cross at each of their lines, so 2,000 discs with one centre would need more memory than a computer has. KiCad's largest samples have 0.9 million pairs, 0.7 million lines and 560,000 triangles, and are painted. The worst boards that could be made up below the limit take 98 s in the background, or 1.6 GB of memory | Very large boards reach the limit earlier |
| A537 | A hole that two pads share is gold when one of them is plated | The first pad decides |
| A538 | What A208 says of outlines also holds for a filled line with two open ends, on a board, in a footprint or in a pad: one that crosses itself more than 1,000 times is refused. Copper areas, factory files and paint all have to work out its inside. A project that holds one cannot be opened, as with an outline today | Such a line stays, and nothing on that board can be worked out |

## 9. Build plan

**Prototypes**

| Proto | Proves | Pass | If it fails |
|---|---|---|---|
| P14 | What the real look is like, and how much there is to draw | **Done on 2026-12-28:** F100 | Only the first step of D101 |
| P15 | Real layers can be cut and painted onto the plate, fast enough and without flicker | **Done on 2026-12-28:** F101, F102. Drawn by the app's renderer from close, from far and at a flat angle. The prototype is thrown away | The plain plate first, and its paint later |

| ID | Slice | Components | Depends on | Done when |
|---|---|---|---|---|
| B71 | Walking skeleton: a switch in the Boards tab shows the open board in 3D, as assemblies show it today | Session (board_scene, shapes of boards that are looked at), BoardSolid (as it is), AppShell (scene of a board), ViewportUI (a board), BoardUI (switch) | none | T-SESSION-69, T-SESSION-73, T-SHELL-46, T-VIEW-25, T-BOARDUI-10, T-SEAM-91, T-E2E-49 |
| B72 | Boards are easy to find in assemblies, and get there from the Boards tab | PanelsUI (Insert board, texts), BoardUI (Put into an assembly) | none | T-PANEL-43, T-PANEL-44, T-BOARDUI-15, T-E2E-50 |
| B73 | Working in 3D: selection, details, heights, tools, several panes, boards without an edge | Session (reasons, boxes, what is kept), Renderer (camera), AppShell (reason, boxes), ViewportUI (clicks, camera, reasons), BoardUI (tools, lists, details) | B71, B72 | T-SESSION-70, T-SESSION-71, T-SESSION-72, T-SESSION-74, T-RENDER-31, T-SHELL-47, T-VIEW-26, T-VIEW-27, T-VIEW-28, T-VIEW-29, T-BOARDUI-11, T-BOARDUI-12, T-BOARDUI-13, T-BOARDUI-14, T-BOARDUI-16 |
| B74 | Agents get pictures of boards in 3D and show them in the window | Session (loaded_board_scene), AgentTools (render_view, show_in_app, app_info), AppShell (questions to the window) | B73 | T-SESSION-75, T-TOOLS-58, T-TOOLS-59, T-TOOLS-60, T-SHELL-48, T-SEAM-92, T-E2E-52 |
| B75 | The real look, in both tabs and for agents. README and guide | BoardSurface, FlatView (outside), BoardSolid (colours), Renderer (runs of colours), Session (painted plates), ViewportUI (areas that catch up) | B74 | T-SURFACE-01, T-SURFACE-02, T-SURFACE-03, T-SURFACE-04, T-SURFACE-05, T-SURFACE-06, T-SURFACE-07, T-FLAT-06, T-FLAT-07, T-SOLID-07, T-SESSION-76, T-SESSION-77, T-SESSION-78, T-RENDER-32, T-RENDER-33, T-RENDER-34, T-VIEW-30, T-SEAM-93, T-E2E-51 |

**B73, B74 and B75 are built beside B67** of the [exploded view](exploded-view.md), one after the other (D106). After every slice there is a portable build to try (D33), except as long as the owner wants none: since 2026-12-28, until the work of all sessions is together. Tests in the real window run with the next one. Until then T-E2E-49, T-E2E-50 and T-E2E-52 run with the debug version of the app, which takes its window from a development server.

**The part of B75 that rests on nothing of B73 and B74 came ahead of them:** BoardSurface, FlatView, BoardSolid and the runs of colours in shapes and Renderer. The format in which scenes travel changes last, because the app, the renderer in the window and the demo have to change with it.

**Review after B75:** the owner looks at their own boards in both tabs and says whether they look right. Colours are one file (A518). If the whole look is not wanted, BoardSurface is not called and the plate is as in B74.

## 10. Risks and rollout

| Risk | Likelihood | Impact | Mitigation | Test |
|---|---|---|---|---|
| 3D shows something other than what is made | low | high | One source for 2D and 3D, compared at many places of a real board | T-FLAT-06, T-SURFACE-02 |
| A large board takes long after each change | medium | medium | In the background, on several threads, kept until something on it changes | T-SURFACE-07, T-SESSION-78 |
| A board from a hostile file fills the memory | low | high | Counted before the work begins, plain above the limit | T-SURFACE-06 |
| Layers flicker through each other | low | medium | 0.01 mm apart, tried in P15 from close, from far and at a flat angle | T-RENDER-34 |
| Clicks, joints and highlights go wrong on painted plates | low | high | The paint belongs to the faces that are there today | T-SURFACE-04, T-RENDER-32, T-SESSION-77 |
| An assembly with several painted boards gets slow | low | medium | Fewer triangles than the flat layers have; measured with six boards | T-RENDER-33 |
| A key does something to the board that cannot be seen in 3D | medium | medium | The keys of the tools rest in 3D | T-BOARDUI-11 |
| Changes that this design meets in code that is being built | medium | medium | B71 begins after B65, the slices after it when B66 is finished, and the table of shared places | T-SHELL-46, T-VIEW-25 |

**Rollout:** a portable build after each slice. A board opens in 2D as today, so nobody has to use the new view. B71 also names this design in `CLAUDE.md`, and B75 marks A139 and A163 of release 2 as changed by D101. **Migration:** none, no file changes. **Rollback:** any slice can be taken back without touching a project.

## 11. Test plan

52 test cases, in the [test spec](board-3d-view.tests.md): 40 unit, 8 integration, 4 e2e. By subsystem: Rendering 13, Boards 1, Session 10, Agent 3, Desktop 18, Cross-component 7. The commands stay those of the releases.

Highest-risk cases:
- T-FLAT-06: what 3D gets is what 2D draws.
- T-SURFACE-02: no place is painted twice at the same depth, and every size is right.
- T-SURFACE-04: a painted plate has the faces and edges of the plain one.
- T-SURFACE-06: a hostile board does no harm.
- T-SESSION-72: boards that nobody looks at cost nothing, and looking holds up no change.
- T-SESSION-76: the paint is worked out once, and anew when the board changes.
- T-RENDER-33: 60 fps with six painted boards.
- T-VIEW-27: the selection survives the switch in both directions.
- T-BOARDUI-11: no key changes the board unseen.
- T-BOARDUI-15: one undo step for assembly and board.

**Skeletons:** none in advance, because the exploded view works in the same test files. Each slice writes its tests.
