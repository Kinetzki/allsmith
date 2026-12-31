# allsmith: more 3D shapes for the parts on boards (design)

**Status:** Agreed on 2026-12-30. Built so far: B91 to B96 · **Last updated:** 2026-12-31 · **Builds on:** [release 2](pcb-foundation.md), [boards in 3D](board-3d-view.md) · **Test spec:** [part-shapes.tests.md](part-shapes.tests.md) · **What can be downloaded:** [part-shapes.sources.md](part-shapes.sources.md)

Numbers begin where the work of other sessions leaves room (R81, Q41, F121, D131, A561, S151, P16, B91), so every ID means one thing in all documents. Defaults that came up while B94 was built begin at A621, those of B92 at A641, those of B93 at A651, those of B95 at A658, those of B96 at A663. What the earlier designs say still holds unless this document changes it.

## Decision brief

**What it is:** more components on a board are seen with a 3D shape that looks like them. Four ways lead there:

1. A STEP file from anywhere can be put on a footprint. allsmith proposes how it stands on the pads.
2. KiCad's shapes also serve footprints that differ little from the one they were made for.
3. Libraries and ZIP files that were downloaded bring their shapes along.
4. What still has none looks like a simple part, with its outline, height and pins, instead of a flat box.

**What the search found:** nothing on the web closes the gaps in bulk, because makers give out shapes one by one. Of the 15,468 footprints that come with allsmith, 7,337 name a shape that KiCad does not have. These are the gaps.

| Way | Closes how many of the 7,337 gaps | What it takes |
|---|---|---|
| All collections on the web together | 565, and 257 of them are only in a single one with a doubtful licence | downloading 109 collections |
| Those of them that allsmith could ship | 57 | |
| KiCad's own shapes, used for similar footprints | 883, of which 247 need no second look | nothing, they are on the computer |
| Simple bodies | up to 96 %, but simple | nothing |
| Single files from makers and part services | any part that is sold with a 3D file | a person, mostly a login, a few minutes for each |

**Open now:** nothing. The decisions D131 to D138 and the defaults A561 to A586, A621 to A628 and A641 to A657 are accepted since 2026-12-30, and A658 to A669, which came up while B95 and B96 were built, since 2026-12-31.

**Decisions that shaped the design most:**
- D131: allsmith still fetches nothing by itself. It opens the right page in the browser and reads what was downloaded.
- D133: a similar shape stands in by itself only where nothing but the pad below differs. All others are offered with their height.
- D134: simple bodies take the place of the flat boxes, and are always named as made up.
- D136: part files of KiCad 5 to 7 are read, because the big services and most free libraries still have them.

**Build or buy:** both, see [section 2](#2-verified-facts-and-findings). The shapes come from others. No tool that exists can put them on a footprint in allsmith.

**Top risks:**
- A shape stands wrong and nobody notices. allsmith proposes, and the user looks (A564).
- A similar shape has another height than the real part, and a collision is missed. Its height counts as not certain (A570).
- Somebody passes on a project with shapes whose licence forbids it. Source and licence stay with each shape (A580).

## 1. Requirements

A board shows real shapes for parts that KiCad has modelled, and boxes for all others. On the racing drone 12 of the 23 footprints without a shape are real parts, among them the motor drivers, the power transistors and the motion sensor. On the keyboard it is every switch and the USB socket. The owner asked for more shapes, and for a search of everything that can be downloaded.

| ID | Requirement | Source |
|---|---|---|
| R81 | A user can give a footprint a 3D shape from a STEP file, sees it on the board, and can correct its place, add another one or remove it | user |
| R82 | allsmith proposes how a new shape stands on the pads | follows from R81 |
| R83 | A footprint without a shape gets that of a similar one from KiCad, by itself or by choice (D133) | F125 |
| R84 | A component without any shape looks like a simple part instead of a flat box | F128 |
| R85 | Shapes stay with their footprints when a project is saved for KiCad and when a part goes into the own library | F130 |
| R86 | Libraries that the user has downloaded into the folder of the own library bring their shapes along | user |
| R87 | A part that was downloaded as a ZIP file becomes symbol, footprint and shape in one step | user |
| R88 | A user sees which components have no shape of their own, and gets from there to a file, a similar shape, or a page that may have one | user |
| R89 | A KiCad project that is opened brings its own shapes along | F133 |
| R90 | An agent can do the same as the user, within the limits of D62, and learns which sources it may fetch from by itself | D61 |

| ID | Quality attribute | Source |
|---|---|---|
| Q41 | A shape that was chosen stands on the board within 1 s, plus the time to read its file. Similar ones are offered within 0.2 s | A586 |
| Q42 | Starting, searching and opening take no longer than today | follows from Q8 |
| Q43 | No file from outside closes the app, fills the memory or writes anywhere but in its place | Q1, A578 |
| Q44 | allsmith sends nothing. A page opens in the browser only on a click, with nothing but the text that the user sees before | A10, A581 |

**Non-goals**
- Fetching shapes by program, keeping passwords, or working around a login (D131, D137).
- WRL, OBJ, IGES and STL files. They hold surfaces only, and the kernel, checks and STEP files need solids.
- Files of KiCad 11, which is not released yet, and whole projects of KiCad 5 to 7.
- A part drawn in the project as the shape of a footprint. Its STEP file can be exported and chosen, which is two steps.
- Pictures of single footprints in 3D. A shape is looked at on a board (A565).
- Colours and materials that a STEP file does not have.

**Constraints**
- No new version of the project's files. Projects without new shapes stay as they are, byte for byte. Two new dependencies (F136).
- Earlier rules that matter most here: allsmith is offline (A10); KiCad's shapes are read and never written (D36); used shapes are copies in the project (A138); agents add to the own library and replace nothing there (D62); a missing height is listed, not guessed (D47); broken shapes never close the app (Q1); one undo step for each change (D7).
- **Changes to what holds today:** D134 changes A137 (a box of 1 mm), A230 (orange boxes) and the smallest height of a box. D136 changes A151 for single parts. A585 changes A199, which lists shapes from elsewhere and drops them. A575 widens A244 and A149 by the 3D shapes in the folder of the own library.

## 2. Verified facts and findings

Measured on 2026-12-30 with KiCad 10.0.8. How each was done is in [section 9](#9-build-plan).

| ID | Fact | Consequence |
|---|---|---|
| F121 | Of 15,468 footprints, 7,519 have their shape in KiCad's folder, 612 name none, and 7,337 name one that is missing: a rule of KiCad wants a name in every footprint. Most are missing for Molex (724), QFN and DFN (504), JST (400), wire connectors (324), one series of Samtec (290) and flat cables (260) | The gaps are connectors first, chips second |
| F122 | Other versions of KiCad do not help. The newest one has none of the 7,337. Versions 5 and 6 had 154, which KiCad deleted because they were wrong or never checked | Old shapes of KiCad are not used |
| F123 | Of 2,352 repositories that were looked through, 109 have at least one of the missing shapes, together 565, counted by the names of the files. 257 of them are only in one whose licence is doubtful, 57 may be passed on, and similar shapes of KiCad (F125) close 90 as well | Downloads serve parts that KiCad does not have at all, such as radio modules, switches or parts of one maker |
| F124 | No maker lets others pass its shapes on. The three with the most gaps (Samtec, Molex, JST) ask for an address first. The part services need a login and forbid programs. [EasyEDA](https://easyeda.com/page/legal) forbids "automated means", and its addresses have stopped working for programs several times | A person downloads, and allsmith takes the file from there (D131, D137) |
| F125 | KiCad has the shape of a footprint with the same pins and the same body for 883 gaps, among them 343 QFN and DFN, 96 SO and 29 of 32 QFP. In 247 only the pad below or its vias differ. On the racing drone 7 of 12 parts get a shape that way, all the right way round | More than all downloads, and at once (R83) |
| F126 | How right a similar shape is, tried with parts whose own shape is known. Width and length fit within 0.3 mm for 91 % of the chips. The height fits within 0.25 mm for 81 %. Where only the pad below differs, it was never off by more than 0.5 mm (43 kinds). For heat sinks, spacers and LEDs it can be wrong by centimetres | By itself only where the pad below differs, otherwise by choice, and the height is never certain (D133, A570) |
| F127 | 450 shapes of KiCad were turned and shifted at random and put back by rules. 80 % stood right at once, 92 % after at most one click, and the measure did not tell which ones were wrong | allsmith proposes, the user looks (A564) |
| F128 | 96 % of the gaps have an outline of the body that can be extruded. The usual height of the same kind of part is within 50 % of the truth for 83 % of them, today's 1 mm for 27 %. 29 of 30 random connectors, relays and modules became bodies that are recognised as what they are | Simple bodies are worth more than any library (R84) |
| F129 | KiCad's shapes for 6 of 781 chip footprints have their mark for pin 1 in the wrong corner, among them the HVQFN-24 of the racing drone | They never stand in for others (A569) |
| F130 | [The writer for KiCad](../../crates/library/kicad-format/src/write/footprint/model.rs) left out every shape that the project has a copy of. Since every used shape is copied (A138), KiCad got none that it has: of 199 footprints on the drone's boards only 4 still named a shape, and KiCad lacks those four. The same happened in the own library | A fault, repaired first (B91) |
| F131 | The own library reads libraries that lie directly in its folder, symbols and footprints but no shapes. The names that such footprints give their shapes are dropped while reading, because they do not lead into KiCad's folder | Whole libraries need no new concept, only folders in folders and their shapes (R86) |
| F132 | ZIP files of SnapMagic, Ultra Librarian and SamacSys hold files of KiCad 5 or 6. Of 15 free libraries that were sampled, 10 have files of KiCad 5 to 7. allsmith reads 8 to 10 (A151) | Without D136 only their shapes could be used |
| F133 | KiCad's 18 sample projects name 2,112 shapes in KiCad's folder, 170 embedded in the board, 49 beside the project and 9 from the package manager. 1,200 more use folders that only their authors have | Three kinds can be brought along (R89) |
| F134 | allsmith's kernel read 23 of 25 random STEP files of nine sources, in 0.1 to 3.8 s. The other two hold surfaces only. That was so for none of 595 more | STEP is enough |
| F135 | In a copy of the keyboard, plug-in sockets and the USB socket from two open libraries stand right on the board, once their places were entered by hand in the project's files. Every library has its own origin | It works, and the place is the part that needs help (R82) |
| F136 | The packages that are missing exist under fitting licences: `tauri-plugin-opener` 2.7 opens a page in the browser (Apache-2.0 or MIT), `ruzstd` 0.9 unpacks what KiCad embeds (MIT). `zip` is in the project already | Two new dependencies, each in one place |

**Other findings**
- A shape that KiCad does not have is a box without a word to the user that a similar one would be there.
- Test pads and wire pads with a height of 0.05 mm are drawn as thin boxes on the racing drone.
- KiCad 11 will draw simple bodies as well, from the outline and a height. The idea here is the same, so a later version can read them.

**Build or buy:** for LCSC, EasyEDA and the package manager of KiCad there are tools that write libraries in KiCad's form, such as [easyeda2kicad](https://github.com/uPesy/easyeda2kicad.py). Whoever uses one can put its folder into the own library (R86), so allsmith does not have to do what they do. KiCad's own generator for shapes could make 548 of the gaps, but it needs Python and a second kernel. Similar shapes cover most of the same parts.

## 3. Architecture

A footprint has its shapes in the project already, each with a file, a copy and a place. New is where they can come from, which is noted with each. Three new crates work without files or windows: one proposes places, one makes simple bodies, one takes ZIP files apart. All else extends what is there.

| Subsystem | Component | Status | Tier | Responsibility | Serves | File | Tested alone with |
|---|---|---|---|---|---|---|---|
| Documents | ElectronicsModel | modified | Pure | Keeps with each shape where it comes from | R81, R83 | `crates/documents/electronics-model` | nothing, plain values |
| Boards | ShapePlacer | new | Pure | Proposes how a shape stands on the pads | R82, Q41 | `crates/boards/shape-placer` | footprints and blocks built in memory |
| Boards | StandIn | new | Pure | Makes up a simple body for a footprint | R84 | `crates/boards/stand-in` | footprints built in memory |
| Boards | BoardSolid | modified | Full | Puts simple bodies where it puts boxes today | R84 | `crates/boards/board-solid` | a kernel that notes what it is asked |
| Library | KicadFormat | modified | Pure | Reads and writes shapes wherever they lie, and older part files | R85, R86, R87, R89 | `crates/library/kicad-format` | text of KiCad files |
| Library | PartLibrary | modified | Full | Finds the shapes of libraries, and similar ones | R83, R85, R86, Q42 | `crates/library/part-library` | small libraries in a temporary folder |
| Library | PartArchive | new | Pure | Takes apart a ZIP file with parts | R87, Q43 | `crates/library/part-archive` | ZIP files built in memory |
| Session | Session | modified | Full | Puts shapes on footprints, and tells which lack one | R81, R83, R87, R88, R89 | `crates/session/session` | a kernel, a project folder and a library that live in memory |
| Agent | AgentTools | modified | Full | Offers shapes to agents | R90 | `crates/agent/agent-tools` | a session in memory |
| Desktop | AppShell | modified | Compact | Passes shapes on, and opens pages in the browser | R81, R88, Q44 | `apps/desktop/src-tauri` | the app without its window |
| Desktop | LibraryUI | modified | Compact | Shows and changes the shapes of a footprint | R81, R82, R83, R87 | `apps/desktop/src/features/library`, `apps/desktop/src/shared/shapes` | a backend that is played (`src/dev`) |
| Desktop | BoardUI | modified | Compact | Lists the components without a shape of their own | R88 | `apps/desktop/src/features/board`, `apps/desktop/src/shared/boxes` | a backend that is played (`src/dev`) |

```mermaid
flowchart LR
  subgraph Desktop
    L[LibraryUI] --> SH[AppShell]
    B[BoardUI] --> SH
  end
  subgraph Agent
    AT[AgentTools]
  end
  subgraph Boards
    SO[BoardSolid] --> SI[StandIn]
    PL[ShapePlacer]
  end
  subgraph Library
    PB[PartLibrary] --> KF[KicadFormat]
    PA[PartArchive]
  end
  SH --> W((browser))
  SH --> S[Session]
  AT --> S
  S --> SO
  S --> PL
  S --> PB
  S --> KF
  S --> PA
```

**Flows**
- R81, R82: user → LibraryUI (Choose a file…) → AppShell → Session (add_shape) → BoardSolid (reads the file in the kernel) → ShapePlacer (places) → copy in the project, one undo step → the board in 3D
- R83: footprint is added → Session → PartLibrary (its own shape, else a similar one) → copy. By choice: BoardUI or LibraryUI (Similar shapes) → AppShell → Session (use_similar)
- R84: Session → BoardSolid → StandIn → body in the scene
- R85: Session → KicadFormat (project) → ProjectStore. LibraryUI (Add to own library) → AppShell → PartLibrary → KicadFormat
- R86: search → PartLibrary → folder of the own library → KicadFormat → footprint with the shape of its library
- R87: user → LibraryUI (Import) → AppShell → Session (import_parts) → PartArchive → KicadFormat → ShapePlacer → one undo step
- R88: BoardUI (list) → AppShell → Session (missing_shapes) → PartLibrary; page → AppShell → browser
- R89: Session (open a KiCad project) → KicadFormat → ProjectStore or PartLibrary (files) → copies in the project
- R90: agent → AgentTools → Session, as above

**Seams**

S15 to S69 exist since releases 1 and 2. The table says what they carry in addition.

| ID | From → To | Mechanism | Contract | On failure | Test |
|---|---|---|---|---|---|
| S151 | Session → ShapePlacer | call | places(footprint, shape, thickness), and one place after a quarter turn | none, it always proposes at least one | T-SEAM-97 |
| S152 | Session → PartArchive | call | open(bytes) | IMPORT_FAILED with the reason, nothing changes | T-SEAM-98 |
| S153 | BoardSolid → StandIn | call | body(footprint) | none, where it makes up nothing, nothing stands on the board | T-SOLID-11 |
| S154 | AppShell → browser | call to Windows | open(address) | message with the address to copy | T-SHELL-51 |
| S15 | AgentTools → Session | call | add_shape, turn_shape, use_similar, missing_shapes | structured tool error | T-E2E-56 |
| S21 | AppShell → Session | call | the same as user actor | typed error to UI | T-SHELL-52 |
| S43 | Session → PartLibrary | call | shape(file), similar(footprint) | a simple body | T-SEAM-99 |
| S44 | PartLibrary → KicadFormat | call | older part files, names of shapes | item skipped and listed | T-LIB-29 |
| S45 | Session → KicadFormat | call | shapes of a project, both ways | shape listed, the rest arrives | T-SEAM-100 |
| S51 | Session → BoardSolid | call | simple bodies, a shape read before it is used | simple body with the reason | T-SEAM-97 |
| S63 | AppShell → PartLibrary | call | own library with shapes | error shown in the window | T-LIB-28 |
| S67 | BoardUI → AppShell | Tauri IPC | components without a shape, similar ones | error shown inline | T-BOARDUI-25 |
| S69 | LibraryUI → AppShell | Tauri IPC | add, turn, place, describe and remove a shape, open a page | error shown inline | T-E2E-55 |

**Repository layout**, with what this design adds or changes:

```
crates/
  boards/shape-placer/                      new
    src/lib.rs            places(…) and place_turned(…), all that others use
    src/turns.rs          24 ways to stand
    src/solid.rs          the shape as a surface: its lowest faces, and cuts through its pins
    src/contacts.rs       which pads and holes are there for feet and pins
    src/extent.rs         upright rectangles
    src/fit.rs            sets the shape down and rates how well it fits
  boards/stand-in/                          new
    src/lib.rs            body(footprint)
    src/outline.rs        which outline is that of the body
    src/outline/lines.rs  puts single lines together to closed outlines
    src/legs.rs           pins in holes, feet on pads, the dot at the first pin
    src/kinds.rs          usual height and colour of each kind of part
  boards/board-solid/src/component.rs, shapes.rs, solid.rs, prism/look.rs
  boards/board-solid/src/simple.rs          new: a simple body as a solid, with and without its pins and feet
  library/part-archive/                     new
    src/lib.rs            open(bytes), with the limits
    src/services.rs       how each service packs its files
  library/part-library/src/similar.rs       new: which footprints are alike
    src/similar/look.rs   compares pads and bodies, in four quarter turns
    src/similar/names.rs  what the names say: the same body, the same kind
  library/part-library/src/own/shapes.rs    new: shapes of the own library and of downloaded ones
  library/part-library/src/own/files.rs, own/writing.rs, shapes.rs, source.rs, packing/footprints.rs
  library/kicad-format/src/embedded.rs      new: files inside a KiCad file
  library/kicad-format/src/footprint/model.rs, write/footprint/model.rs, version.rs
  documents/electronics-model/src/footprint.rs, corrections.rs
  session/session/src/own_shapes.rs         new: a shape from a file
  session/session/src/similar_shapes.rs     new: KiCad's shape of a similar part
  session/session/src/project_view/similar.rs   new: what is missing, and what is similar
  session/session/src/shape_files.rs, kicad.rs, kicad_parts.rs
  agent/agent-tools/src/catalog/shapes.rs   new
apps/desktop/
  src-tauri/src/pages.rs                    new: the pages that can be opened
  src/shared/shapes/                        new: "3D shape" of a footprint, for library and board
  src/shared/boxes/                         the list of components, with what can be done
  src/features/library/project/FootprintDetails.tsx, ImportButton.tsx
  src/features/board/details/BoxInSpace.tsx
```

`tests/architecture` gets `shape-placer` with `electronics-model` and `mesh-data`, `stand-in` with `doc-model`, `electronics-model` and `sketch-outline`, and `part-archive` with nothing. `board-solid` may use `stand-in`, and `session` the other two.

**Wired together in:** Session, which calls each of them directly. The window's part for shapes lies in `shared`, because the library and the board use it, and features do not know each other.

**Where a change goes:**
- Another usual height or colour: `stand-in/src/kinds.rs`.
- Another service or a changed address: `pages.rs` for the page, `services.rs` for how its ZIP files look.
- Another rule for what is alike: `similar.rs`.

## 4. Components

**Words used everywhere**, in the window, the tools, the code and the files:

- **3D shape:** what a footprint shows in space. "Model" stands for simulation only.
- **Shape from a file:** one that a user or agent has added.
- **Similar shape:** KiCad's shape of another footprint.
- **Simple body:** made up by allsmith. The earlier designs and the code of the window call it a box. For drawings, checks and files it is a block with the drawn outline.
- **Place:** offset, turn and scale of a shape on its footprint, counted as KiCad does.

### ElectronicsModel (modified) · Pure
- **Data:** each shape of a footprint can say where it comes from:
  - nothing: KiCad's own for this footprint, as in all projects of today;
  - `similar`, with the name that the footprint itself gives, while `file` names the shape that stands in;
  - `file`, with source and licence as texts of up to 500 characters, while `file` is the name that the file had.
- **Edits of a footprint:** `place_shape` (which, place), `describe_shape` (which, source, licence) and `remove_shape` (which). A new shape needs its copy in the project first, so only Session can make the command for it.
- Pure: no I/O.

### ShapePlacer (new) · Pure
- **Interface:** `places(footprint, shape, thickness)` → up to 6 places, the best first. `place_turned(footprint, shape, thickness, from, about)` → the best place for a shape that is turned a quarter further about an axis. `shape` is its picture as triangles, `thickness` that of the board.
- **Rules:**
  1. From B98 on, a place that came with the file is the first, if the shape then stands on the board and over the pads.
  2. All 24 ways to stand are tried. In each the shape is set down: pins go through the holes, otherwise its lowest faces lie on the board. Only a pin that meets a hole brings a shape into the board. If the footprint has pads on its back, the shape is also set down there, below the board (A653).
  3. It is shifted so that pins meet holes, or feet meet pads, or else its outline lies on that of the footprint. A part that fits nowhere stands over the middle of the pads (A646).
  4. Better is what has more pins in holes, more feet on pads, and an outline nearer to the drawn one. A foot counts as far as it covers its pad. Each side of the outline counts by itself, so a part that sticks out on one side still lies on the other three. A pin without a hole is worse than a hole without a pin. Holes that share their number with a flat pad all have a pin, or none of them needs one (A654). What is as good is ordered with the fewest turns first.
- **Measured** on 2026-12-30 with 450 of KiCad's shapes that were turned and shifted at random (F127, now with their triangles): 88.4 % stand right at once, 94.9 % at one of the first two places, 96.0 % at one of the six. It takes 3 ms on average, and 37 ms for 47,000 triangles.
- **Measured with parts that KiCad did not draw**, 307 of seven other libraries, each on the footprint of its own library: 75.2 % stand right at once, 83.1 % at one of the first two places, 85.0 % at one of the six. In another 6 % the first place has the right spot and turn and only another height, mostly by 0.3 to 1.2 mm. Some libraries hold their parts a little above the board themselves. The rest are mostly parts for the edge of the board, and those with contacts on one side only.
- **Invariants:** always at least one place. The same input gives the same places.
- Pure: no I/O.

### StandIn (new) · Pure
- **Interface:** `body(footprint)` → a block, its pins and feet, their colours, its height and whether that is the usual one of its kind; or nothing.
- **Rules:** the outline is the one drawn for the body, without its leads (A621), else the courtyard, else the pads (A137, A571). The height is the entered one, else the usual one, else 1 mm (A572, A624). A flat body gets a dot in the corner next to pad 1 or A1 (A574, A626), or in the corner that its drawing cuts off as a mark, which is whole again then (A628). Kinds that have no body get none (A573, A623).
- **Limits:** an outline with more than 2,000 lines, or one that crosses itself, becomes the rectangle around it.
- Pure: no I/O.

### BoardSolid (modified) · Full
- A component that is a box today gets what StandIn makes up. For the kernel it is one extruded block. Pins and feet belong only to its picture (A571).
- Why it has no shape, and whether its height is known, is told as before. New is the usual height, if that was taken (A572).
- **New:** `read(shape)` → its picture before it is on a footprint, for ShapePlacer. It is kept for the component that uses it right after. `has_simple_body(footprint)` → whether anything stands on the board while no 3D shape can be used, for the preview in the library.
- **Data, invariants, failure behavior, concurrency, security, observability:** as before.
- Depends on: StandIn

### KicadFormat (modified) · Pure
- **Writing:** what a shape is called depends on where it comes from, no longer on whether the project has a copy. KiCad's own and similar ones are named in KiCad's folder. Shapes from files are given out as files, to be written beside the board or into the own library, and are named there (A583, A584). Hidden fields say where they come from (A658).
- **Reading:** names that lead elsewhere are given out with their place, together with embedded files. The caller finds them or lists them as left out.
- **Part files** of KiCad 5 to 7 (D136): symbols from version 20211014, footprints from `(module …` on. What has no counterpart today is listed. Projects of these versions are refused as before.
- **Embedded files:** unpacked up to 200 MB. One that does not fit its checksum is still read, because versions 9 and 10 of KiCad write wrong ones for some lengths, and the kernel checks the shape anyway.
- Pure: no I/O.

### PartLibrary (modified) · Full
- **Interface,** new:

  | Operation | Input | Output | Errors | Idempotent? |
  |---|---|---|---|---|
  | `similar` | footprint | up to 10 footprints of KiCad with their shape as it would stand here, and whether only the pad below differs | LIBRARY_UNAVAILABLE | yes, it only reads |
  | `add` | also the shapes of a footprint | as before | FILE_EXISTS, SAVE_FAILED | replaces only when asked |

- **Order:** the library that the footprint comes from, KiCad's folder, and then the shape of a footprint that differs only in the pad below or its vias (A567). Session goes by it, because only there is it known whether a height has been entered.
- **Data:** the packed library notes the shape and the size of the body of each footprint beside its number of pads, so only a few candidates have to be read (Q41). In the own library `Own.3dshapes` holds the shapes of own parts. Downloaded libraries stay as they are.
- **Invariants:** nothing but `Own.*` is ever written. Two files that could both be meant are none (A576).
- **Failure behavior:** a shape that cannot be read is left out with a line in the log. When adding a part fails halfway, none of its files stays.
- **Security:** names from files are only compared with what lies in the folder. Links that lead out of it are not followed.
- **Concurrency, observability:** as before.
- Depends on: KicadFormat

### PartArchive (new) · Pure
- **Interface:** `open(bytes)` → symbols, footprints and shapes with the names of their files, which service packed them, and the text of the licence; or why not.
- **Limits:** A578, checked while unpacking and not only by what the file says of itself.
- **Rules:** what counts is the ending of a name. Folders, pictures, scripts and files for other programs are passed over. Of files with one name in folders for several versions of KiCad, the newest is taken.
- Pure: no I/O.

### Session (modified) · Full
- **Interface,** new:

  | Operation | Input | Output | Errors | Idempotent? |
  |---|---|---|---|---|
  | `add_shape` | footprint, path of a STEP file, source, licence | the change, the place, other places | NOT_FOUND, IMPORT_FAILED, FILE_TOO_LARGE, PATH_OUTSIDE_PROJECT, LIMIT_REACHED, KERNEL_* | no, the revision keeps it from happening twice |
  | `turn_shape` | footprint, which of its shapes, and an axis or none | the change, the place, other places | NOT_FOUND, IMPORT_FAILED, KERNEL_* | no, as above |
  | `use_similar` | footprints, and which one stands in, or the one that differs only below | the change | NOT_FOUND, KERNEL_* | the second time nothing changes |
  | `missing_shapes` | a board | footprints without a shape of their own, with components, reason and similar ones | NOT_FOUND | yes, it only reads |
  | `similar_shapes`, `similar_height` | footprints, or one of them and which one stands in | similar ones, or how high one is | NOT_FOUND, KERNEL_* | yes, they only read |
  | `shape_in_sight` | a footprint of the library | its own shape, that of a similar one, none, or that nothing stands on the board for it | NOT_FOUND | yes, it only reads |
  | `import_parts` | now also a ZIP file | symbols, footprints and shapes, what was left out, whether the shape may be passed on | IMPORT_FAILED, KICAD_UNREADABLE | as before |

- All of them carry the revision and are one undo step.
- **Data owned:** none new.
- **Invariants:** a change that fails leaves no copy behind. A shape is read by the kernel before anything changes, so none that is broken gets onto a footprint.
- **Failure behavior:** a crash or timeout of the kernel refuses the change. In a ZIP file or a KiCad project a broken shape is listed, and the rest arrives.
- **Concurrency:** the file is read before the change begins, so nobody waits for it (A647). The same holds for a shape that is turned and has not been read since the project was opened. The shape is then placed on the footprint as it is by that time. If the project has changed meanwhile, agents are told so (D20).
- **Security:** agents name files inside the project only (A19). The user chooses in the system's dialog.
- **Observability:** duration, kind of source and outcome. No names.
- Depends on: ShapePlacer, PartArchive, PartLibrary, KicadFormat, BoardSolid

### AgentTools (modified) · Full
- **New tools:** `add_shape` (a file in the project, or a similar shape), `turn_shape` (the next place, or a quarter turn) and `find_shapes` (what `missing_shapes` says, with pages to look at and whether a program may fetch there). A place in numbers, source and licence, and removing are edits of `edit_electronic_part`. `get_library_item` shows the shapes of a footprint that the project uses. `import_kicad` takes ZIP files.
- **Failure behavior, security, concurrency, observability:** as before. An agent cannot name a copy in the project, only a file.
- Depends on: Session

### AppShell (modified) · Compact
- **New:** `add_shape`, `turn_shape`, `use_similar`, `similar_shapes`, `similar_height` and `shape_in_sight` as in Session, and `open_page(service, text)`.
- **Failure behavior:** if no browser opens, the window shows the address to copy.
- **Security:** the window names a service and a text, never an address. The addresses are fixed, start with `https://`, and take the text encoded, at most 100 characters. Agents cannot open pages.
- Depends on: Session, PartLibrary

### LibraryUI (modified) · Compact
- **"3D shape"** in the details of a footprint says what stands there: KiCad's, one from a file with source and licence, a similar one and whose it is, or a simple body. Beside it: "Choose a file…", "Similar shapes…" and "Find online…". Each shape has "Next place", three buttons to turn it, and one to remove it. Its place in numbers, its source and its licence are in a fold (A655, A656).
- The preview in the search says which shape a footprint would get.
- **Failure behavior:** what is refused is shown there, and nothing changes.
- **Security:** names, sources and licences are shown as text.
- Depends on: AppShell

### BoardUI (modified) · Compact
- The details of a component have "3D shape" with the same buttons and fields, on a board in 3D and in an assembly (A648, A655). With a simple body it stands below the height.
- The list of boxes becomes the list of components without a shape of their own, by footprint, with the same buttons. Above it stands "Use similar shapes" for all where only the pad below differs.
- **Failure behavior, security:** as before.
- Depends on: AppShell

## 5. Key flows

A shape from a file, and what can go wrong:

```mermaid
sequenceDiagram
  actor User
  User->>LibraryUI: Choose a file…
  LibraryUI->>AppShell: add_shape(footprint, path)
  AppShell->>Session: add_shape, revision 7
  Session->>BoardSolid: read(shape)
  alt no solid in it, too large, or the kernel fails
    BoardSolid-->>Session: reason
    Session-->>LibraryUI: IMPORT_FAILED, nothing has changed
  else
    BoardSolid-->>Session: its picture
    Session->>ShapePlacer: places(footprint, picture)
    ShapePlacer-->>Session: up to 6 places
    Session->>Session: copy into the project, one change
    Session-->>LibraryUI: revision 8, and the other places
    LibraryUI->>User: seen on the board
    User->>LibraryUI: Next place
    LibraryUI->>AppShell: turn_shape(footprint, which)
    AppShell->>Session: turn_shape, revision 8
    Session->>ShapePlacer: places(footprint, picture)
    Session-->>LibraryUI: revision 9, at the next of them
  end
```

## 6. Security and errors

- **STEP files** are read only in the kernel's process, with the limits of today.
- **ZIP files** are unpacked in memory. Number and size are counted while unpacking. Nothing is written under a name from the file: copies in the project are called by their content.
- **KiCad files** of any age go through the same reader with the same limits. Embedded files are counted like those in a ZIP file.
- **Downloaded libraries** are read where they lie and never run.
- **Pages:** only fixed addresses, only on a click, and the text is seen before it is sent (Q44).
- **Errors** are the codes that exist.

## 7. Decisions

Each follows the recommendation, and the owner accepted all of them on 2026-12-30.

| ID | Question | Answer | Consequence, and what else was possible | Status |
|---|---|---|---|---|
| D131 | How do downloaded shapes get into allsmith? | A person downloads them in the browser, or an agent with web access of its own. allsmith reads the files | A10 stays. Instead, a button could fetch from a fixed list of free sources. It would need a part for the network and close few gaps (F123) | accepted |
| D132 | Does allsmith ship shapes? | No. They come from an installed KiCad, or from the folder that KiCad's ZIP file unpacks to | For an installer one could add those of usual SMD parts, about 10 MB, or with chip packages about 60 MB. That helps people without KiCad. The 57 of F123 could come along, once somebody has looked at each | accepted |
| D133 | When does the shape of a similar footprint stand in? | By itself where only the pad below or its vias differ. All others are offered with their height | 247 at once, 636 by choice. More at once would mean wrong heights without a word (F126) | accepted |
| D134 | What does a component without a shape look like? | Like a simple part in usual colours. Lists, details and answers to agents say that it is made up | Changes A137 and A230. Instead, orange could stay for unknown heights, or the boxes as they are | accepted |
| D135 | How is a shape kept for other projects? | With its footprint, by "Add to own library" as today | No second list to look after. Instead, allsmith could remember a shape for the name of a footprint, also for KiCad's own | accepted |
| D136 | Which older files of KiCad are read? | Symbols of KiCad 6 and 7, footprints of KiCad 5 to 7. No projects | Changes A151. Without it, ZIP files of the services and many libraries give their shapes only (F132) | accepted |
| D137 | Does allsmith fetch from EasyEDA or LCSC, as some tools do? | No | Their terms forbid it. EasyEDA Pro exports STEP by hand, and what such tools have written can be read (R86) | accepted |
| D138 | In which order is it built? | The repair, then shapes from files, with simple bodies beside it. Then what keeps them, similar shapes, libraries, ZIP files, and KiCad's projects | Each slice is useful by itself, so it can end after any of them | accepted |

## 8. Assumptions

The owner accepted A561 to A628 on 2026-12-30, and the same day A641 to A650, which came up while B92 was built, and A651 to A657, which came up while B93 was built. On 2026-12-31 followed A658 to A662, which came up while B95 was built, and A663 to A669, which came up while B96 was built.

| ID | Default | If it is wrong |
|---|---|---|
| A561 | A shape from a file is a STEP file (`.step`, `.stp`) of at most 200 MB (A18), within the limits of A231. One that holds only surfaces is refused with that reason | Another format needs another reader |
| A562 | A footprint has at most 10 shapes, each with its own place, such as a switch and its socket. A new one is added to those that are there | One number |
| A563 | What is added or corrected holds for all components with the footprint (A227). Each correction is an undo step | Shapes for single components |
| A564 | A new shape stands at the best proposal, "Next place" goes through the others. allsmith never says that a place is right | A mark for places that nobody has looked at |
| A565 | Places are corrected with buttons that turn by 90° and with fields for offset, turn and scale. The result is seen on the board. A footprint that is on no board yet has no picture of its shape | A 3D picture for footprints |
| A566 | A similar shape stands in by itself when a footprint is added to a project. Footprints that are in a project already are offered it in the list, with one button for all | Old projects look different without a change |
| A567 | "Only the pad below differs" is told by the names of KiCad's files, with the same body. It stands in by itself only if the footprint has no height, or one that fits within 0.25 mm | One number |
| A568 | Similar means: the same pads apart from the one below and vias, a body equal within 0.11 mm, each pad within 0.06 mm along its row and 0.5 mm outwards, in one of four quarter turns. Those of the same kind come first | Numbers in one file |
| A569 | The five shapes of KiCad with a wrong mark for pin 1 (F129) never stand in for others. Where a footprint names one itself, it stays | A list in one file |
| A570 | A similar shape is compared in the interference check, and listed there as "height not certain" until someone enters a height | It counts as known |
| A571 | A simple body has pins in its holes and feet on its pads. They are only seen. Checks, drawings and STEP files know its block | More bodies for the kernel |
| A572 | The usual height is the median of KiCad's shapes in the same library and direction, otherwise of its group, otherwise 1 mm. It is shown as "about 8.5 mm, usual for this kind" | A table in one file |
| A573 | Nothing lower than 0.1 mm gets a body, instead of 0.01 mm today. Test points, antennas, logos and net ties get none | One number |
| A574 | Simple bodies are black, those of connectors light, of terminal blocks green, pins and feet the colour of metal. A flat body has a dot in the corner of pad 1 | Colours in one file |
| A575 | A downloaded library lies in the folder of the own library as it was unpacked. allsmith looks four folders deep. At most 5,000 files are read, as before (A248), so of a very large library the user takes what they need | One number, and a slower search |
| A576 | The shape of such a footprint is found by the last two parts of its name, such as `espressif.3dshapes/ESP32-S3.step`, otherwise by the name of the file alone if there is only one | More rules for special folders |
| A577 | What older part files have and allsmith does not is listed. Symbols of KiCad 5 (`.lib`) are refused with the reason | A reader for them |
| A578 | A ZIP file has at most 2,000 entries, 200 MB in one and 500 MB in all when unpacked, no password, and no ZIP file inside is opened | Three numbers |
| A579 | All symbols and footprints of a ZIP file arrive. One shape serves all its footprints. The user deletes what they do not need | A choice before importing |
| A580 | Source and licence can be entered with each shape. Files of SnapMagic, Ultra Librarian and SamacSys are recognised, and their shapes are marked "may not be passed on" | The mark is missing |
| A581 | "Find online" offers SnapMagic, Ultra Librarian, SamacSys, DigiKey, Mouser and the [list of sources](part-shapes.sources.md). The text is the part number, otherwise the value, and can be changed before | Addresses in one file |
| A582 | Agents are told the pages, but allsmith opens none for them. What an agent has fetched lies in the project's folder, and it says from where | Agents without web access are no help here |
| A583 | "Save as KiCad project" puts shapes from files into `<name>.3dshapes` beside the board and names them with `${KIPRJMOD}` | Another folder |
| A584 | Shapes of own parts lie in `Own.3dshapes` and are named with their whole path, as simulation models are (A328) | KiCad does not find them |
| A585 | A KiCad project brings the shapes that lie in its folder, that are embedded, and that KiCad's package manager has put into the user's documents: 200 MB for one, 500 MB in all. Others are listed as before | Two numbers |
| A586 | 1 s until a chosen shape is seen, plus about 1 s for each MB of its file (F23). 0.2 s until similar ones are offered, their heights may follow | The goals of Q41 |
| A621 | The outline of a body is the largest closed one in its drawing, if it goes around at least half of all that is drawn. A smaller one, down to a tenth, counts if only leads are drawn beside it, which are narrower than half of the body. Sides may end on each other, and ends within 0.06 mm of each other meet | Numbers in one file |
| A622 | Where several equal things are drawn side by side, such as the wires of a cable, one block goes around all of them | A block for each |
| A623 | Marks for assembly machines (fiducials) get no body either. A footprint of such a kind gets one if it names a 3D shape, as real antennas do, or if somebody enters a height of 0.1 mm or more | One list |
| A624 | Usual heights are rounded to two digits, and a single shape of a kind is enough for one. Libraries that begin with the same word are a group, and its other directions come before 1 mm. If nothing is known about a kind, allsmith says that instead | A table in one file |
| A625 | Pins are square and reach from 0.3 mm above the surface of the board to 3 mm below it. Holes narrower than 0.6 mm that share their number with another pad are vias and get none. Feet lie on pads with a number, as high as a quarter of the body and at most 0.2 mm | Numbers in one file |
| A626 | A dot needs three different pads and a body at most half as high as it is wide | Dots on more parts |
| A627 | A usual height is only for looking. The interference check still lists such a component instead of passing it, and STEP and STL files leave it out, as before (D47). Agents are told that the height is unknown but not which one is usual, because they could enter it as the real one | Usual heights count as known |
| A628 | KiCad marks the first pin in its drawings by cutting off a corner of the body at 45°, as with 1,214 of the 2,077 flat gaps that have a dot. If no other side is slanted, the dot stands in this corner, and the corner is whole again. A body without a dot keeps the cut, because it has no other mark | Chips with a cut corner |
| A641 | KiCad's shape that a footprint names, but that is not there, is passed over as soon as somebody has chosen another one. The component then counts as one with a 3D shape. A chosen shape that is gone is told, as before | The component stays a simple body until KiCad's name is removed |
| A642 | At most 10 shapes, and no scale of 0: that holds for what is added or corrected. Projects and parts that have it otherwise keep it | Projects that could be opened before are refused |
| A643 | In each of the six places the shape stands another way. Where it could only be shifted, the best place counts, in whole micrometres | Several of the six look alike |
| A644 | The outline to compare with is the one drawn for the body, else the courtyard. Pins belong into plated holes with a number, except vias as in A625. Holes without copper are for pegs, and a part need not have those | Rules in one file |
| A645 | A part with pins is set down on its lowest corner that is not in a hole. A kink that holds a pin in its hole, a peg that reaches at most 0.2 mm beyond the edge of its hole and the head of a screw below the board do not count. If its leads have no shoulder, the body lies on the board | The part stands a little too high or too low until somebody corrects it |
| A646 | A part that is far larger than what its footprint draws lies on the board, over the middle of the pads | It lies with a side on a side of the drawing |
| A647 | While a file is read, everything else can be changed. If the file is refused after the user has gone on to something else, they are told so, but not once the project is closed | The window waits for each file |
| A648 | "Choose a file…" is in the details of a footprint and at each component with a simple body, on a board in 3D and in an assembly, but not while its shape is still loading (A655 changes that) | Only in the details of a footprint |
| A649 | In the window a shape is added without a question about source and licence. Fields for both come with B93 (A580). Agents can name them at once | A dialog before each file |
| A650 | A footprint with chosen shapes still counts as the one of the library. Another component with it gets the same shapes | Each new component brings a second footprint with KiCad's shape |
| A651 | A button to turn means an axis of the footprint, as seen on the board: X to the right, Y up, Z towards the viewer. It turns by 90° against the clock and sets the shape down again, with its pins in the holes or its feet on the pads. An offset that was typed before is gone then | It turns on the spot, and the user moves it |
| A652 | "Next place" goes on from where the shape stands. If that is none of the proposed places, it takes the best one. The scale stays, also when the shape is turned | allsmith remembers for each shape how far the user has gone |
| A653 | If a footprint has pads on its back, its shape can hang below the board, as the socket of a plug-in switch does. The first board with the footprint says how thick it is, otherwise 1.6 mm | On a board of another thickness it hangs too high or too low |
| A654 | Where holes share their numbers with flat pads, as on radio modules, either all of them have a pin or none needs one | Such modules stand above the board, or lie on it without their pins |
| A655 | The shapes with their buttons are also at a component that is seen with its real shape, and while one is loading, because that is where their place is seen. At a component with a simple body they are listed only if one of them is from a file. The buttons for KiCad's shapes are in a fold, because these stand right already | Only in the details of a footprint |
| A656 | Source and licence are for shapes from files only | Fields for KiCad's shapes as well |
| A657 | When an agent turns a shape and does not say which, the last one of the footprint is meant | It has to say so each time |
| A658 | For KiCad and in the own library a footprint says in two hidden fields where a shape from a file comes from: `Source of <file>` and `License of <file>`. KiCad keeps them, and its checks say nothing about them | Whoever gets the folder does not see what may be passed on, and a part from the own library comes back without both |
| A659 | A circuit without a board is saved for KiCad with the folder of shapes too, because the library beside it names them | The board that KiCad makes from it lacks these shapes |
| A660 | In `Own.3dshapes` nothing is ever overwritten or removed, because another part could name it. A file with the same content is used again, another one with the same name gets a number | The folder does not grow, but replacing a part can take the shape of another |
| A661 | A component that is added to the own library takes its footprint along if that has a shape from a file. If the own library has the footprint with the same shapes, that one is used. With other shapes it becomes another part with a number, but not if only source or licence were corrected | The component comes back with the library's footprint, without the shape |
| A662 | If the project's copy of a shape is gone, saving for KiCad lists it as left out, and adding the part to the own library is refused | Nothing can be saved for KiCad any more, or the own library gets a part without its shape |
| A663 | A footprint with an entered height gets no similar shape by itself when it is added, because the file would have to be read first. "Use similar shapes" compares the height, within 0.25 mm | Adding a part takes up to a second longer, and fails when the kernel does |
| A664 | If the entered height differs from the similar shape by more than 0.25 mm, the component stays in the list of those whose height is not certain, because it is compared with a shape that is too low or too high | It counts as known |
| A665 | A similar shape comes in the place of the one that KiCad does not have, or of another similar one. All other shapes of the footprint stay | The missing one stays beside it, and is listed as missing for ever |
| A666 | In the own library and in files for KiCad a similar shape is an ordinary shape of KiCad's folder. That it belongs to a similar part is only noted in the project | Another hidden field |
| A667 | What is missing is listed for one board at a time. In an assembly the window lists all of its boards, as before | A list for the whole project |
| A668 | For each footprint of a board agents see the three best similar ones and how many more there are. Asked for one footprint they see all, with heights | Longer replies |
| A669 | Footprints that name no shape at all get none by itself, but are offered similar ones. KiCad leaves the name out where nothing stands on the board, such as test points | Those with the same pads and body get one by themselves too |

## 9. Build plan

**Prototypes**

| Proto | Proves | Pass | If it fails |
|---|---|---|---|
| P16 | Places can be proposed | **Done on 2026-12-30:** F127. Only corner points of the files were used, so triangles can only do better | Places by hand only |
| P17 | KiCad's shapes fit other footprints | **Done on 2026-12-30:** F125, F126, F129. All 7,337 are compared in 0.7 s | No R83 |
| P18 | Usual heights are better than 1 mm | **Done on 2026-12-30:** F128 | A571 with 1 mm |
| P19 | Simple bodies look like parts | **Done on 2026-12-30:** F128, on the racing drone and with 30 random missing parts. The pictures are for the owner to judge | Boxes stay |
| P20 | The reader understands older part files once it accepts their version | 200 random footprints and 50 symbols of KiCad 5 to 7 are the same as after KiCad's own `fp upgrade` and `sym upgrade` | Only their shapes are used |

| ID | Slice | Components | Depends on | Done when |
|---|---|---|---|---|
| B91 | Repair: KiCad's shapes stay with their footprints on the way to KiCad and into the own library | KicadFormat (writing) | none | T-KICAD-31 |
| B92 | Walking skeleton: a STEP file on a footprint, seen on the board | ElectronicsModel (where it comes from), ShapePlacer, BoardSolid (read), KicadFormat (lists them), Session (add_shape), AgentTools (add_shape), AppShell, LibraryUI (3D shape) | none | T-ELEC-35, T-ELEC-36, T-SEAT-01, T-SEAT-06, T-SOLID-12, T-SESSION-95, T-TOOLS-85, T-SHELL-52, T-LIBRARYUI-07, T-SEAM-97, T-E2E-55 |
| B93 | Any file, any place: refusals, corrections, source and licence, several shapes | ElectronicsModel (describe_shape), ShapePlacer, Session (turn_shape), AgentTools (turn_shape, edits), AppShell (turn_shape), LibraryUI (place) | B92 | T-ELEC-37, T-SEAT-02, T-SEAT-04, T-SEAT-05, T-SEAT-07, T-SESSION-96, T-SESSION-125, T-TOOLS-86, T-TOOLS-123, T-SHELL-63, T-LIBRARYUI-08, T-E2E-56 |
| B94 | Simple bodies instead of boxes | StandIn, BoardSolid, BoardUI (details) | none | T-BODY-01, T-BODY-02, T-BODY-03, T-BODY-04, T-BODY-05, T-BODY-06, T-SOLID-11, T-BOARDUI-26 |
| B95 | Shapes from files stay with their parts, in the own library and for KiCad | KicadFormat (writing), PartLibrary (own shapes), Session (save) | B91, B92 | T-KICAD-32, T-LIB-28, T-SESSION-101, T-SEAM-100 |
| B96 | Similar shapes of KiCad, and the list of what is missing | PartLibrary (similar), Session (use_similar, missing_shapes), AgentTools (find_shapes), LibraryUI (Similar shapes), BoardUI (list) | B95 | T-LIB-25, T-LIB-26, T-LIB-27, T-SESSION-97, T-SESSION-98, T-SESSION-102, T-TOOLS-87, T-LIBRARYUI-09, T-BOARDUI-25, T-SEAM-99 |
| B97 | Downloaded libraries in the folder of the own library, also older ones | KicadFormat (older part files, names), PartLibrary (folders) | B96 | T-KICAD-33, T-KICAD-34, T-LIB-29 |
| B98 | A downloaded part in one step, and pages to find one | PartArchive, ShapePlacer (a place that came along), Session (import_parts), AgentTools (import_kicad, pages), AppShell (pages), LibraryUI (Import, Find online) | B97 | T-SEAT-03, T-PARTZIP-01, T-PARTZIP-02, T-PARTZIP-03, T-SESSION-99, T-TOOLS-88, T-TOOLS-89, T-SHELL-51, T-LIBRARYUI-10, T-SEAM-98 |
| B99 | KiCad projects bring their own shapes | KicadFormat (embedded files), Session (open) | B97 | T-KICAD-35, T-SESSION-100 |

**B91 is built** (2026-12-30). A copy in the project is no reason to leave a shape out any more, because until B92 every shape in a project is KiCad's own. On the drone's three boards KiCad 10 now finds all 154 shapes that it has, and nothing else in the files has changed. Left for B95: names that end in `.wrl`, as boards of KiCad 8 have them, are written as they came. KiCad 10 shows these shapes, but leaves them out of its STEP files.

**B92 is built** (2026-12-30). A STEP file can be put on a footprint in the window and by agents, and stands on the board at the best proposal. Until B95 shapes from files are not kept in the own library, and "Save as KiCad project" lists them as left out.

**B93 is built** (2026-12-30). A shape that stands wrong is put right with "Next place", with quarter turns or with numbers, in the window and by agents. Shapes can now also belong below the board. T-SEAT-03 went to B98, because before that no shape brings its place along.

**B94 is built** (2026-12-30). Of the 7,337 gaps, 6,999 have a body with the outline that is drawn for them (95.4 %), and of all footprints that name a shape 97.7 %. Most of the others are 270 rows of soldered wires, which get one block, and coils of which only the corners are drawn. Making up a body takes 0.15 ms on average. What looks least like the real part: such wires, flat coils of a kind that usually stands, and kinds of which KiCad has no shape at all, such as rotary encoders, which stay 1 mm high until somebody enters their height.

**B95 is built** (2026-12-31). A shape from a file goes along when a part is added to the own library and when a project is saved for KiCad, with its place, its source and its licence. Names that end in `.wrl` stay as they came: whoever wants them in a STEP file has KiCad's own option for it (`--subst-models` of `kicad-cli`).

**B96 is built** (2026-12-31). Of the footprints that name a shape KiCad does not have, 241 get that of a similar one by themselves, where only the pad below or its vias differ, and 892 have at least one to choose from. An answer takes at most 27 ms. The packed library has a new format for that, so `scripts/fetch-libraries.ps1` packs it once more. KiCad's shapes for chips with a pad below serve most of them: 4 x 4 mm with 24 pins on the racing drone, for instance, but its QFN with 28 pins and its shunt have none that fits.

**B94 touches none of the files of B92 and B93,** so another session can build it at the same time. Between B92 and B95, saving for KiCad lists shapes from files as left out. The writer learns that with B92, because KiCad's folder does not have them.

**Not planned, but prepared:** real heights for 1,697 of the gaps from the size tables of [KiCad's generator](https://gitlab.com/kicad/libraries/kicad-footprint-generator) (GPL-3 or later), and finer bodies for the three largest kinds: connector housings, flat packages and terminal blocks. The owner decides after looking at B94.

After every slice there is a portable build when the owner wants one (D33).

## 10. Risks and rollout

| Risk | Likelihood | Impact | Mitigation | Test |
|---|---|---|---|---|
| A shape stands wrong and nobody notices | medium | medium | The view goes to the component, "Next place" is beside it, and nothing says that it is right | T-SEAT-02, T-LIBRARYUI-08 |
| A collision is missed because a similar shape is lower than the real part | medium | high | By itself only where heights never differed by more than 0.5 mm. The check lists it as not certain | T-SESSION-102, T-LIB-25 |
| A simple body is taken for the real part | medium | medium | List, details and answers to agents say that it is made up | T-SOLID-11, T-BOARDUI-26 |
| Older files are read wrongly | medium | high | P20 compares with KiCad itself before B97 begins | T-KICAD-33 |
| A hostile ZIP file or library | low | high | Limits while unpacking, no names from outside on the disk | T-PARTZIP-02, T-LIB-29 |
| A project is published with shapes that may not be passed on | medium | medium | The mark of A580, in the details and in the answer to the import | T-SESSION-99 |
| A service changes its pages | high | low | Addresses in one file, and the user sees and corrects the text | T-SHELL-51 |

**Rollout:** nothing changes for a project until someone adds a shape, except that boxes become simple bodies (B94). **Migration:** none. A project with a shape from a file or a similar one is refused by older versions of allsmith, which name the field, as with the earlier additions. **Rollback:** any slice can be taken back. Projects that use its shapes then lose only those.

## 11. Test plan

61 test cases: 50 unit, 9 integration, 2 e2e, in the [test spec](part-shapes.tests.md). The commands stay those of the releases.

Highest-risk cases:
- T-SEAT-02: shapes of KiCad, turned and shifted, are put back.
- T-SESSION-102: what is not certain never passes the interference check without a word.
- T-KICAD-33: older part files mean what KiCad says they mean.
- T-PARTZIP-02: a hostile ZIP file does no harm.
- T-SESSION-96: a shape that is refused leaves nothing behind.
- T-SEAM-100: KiCad finds every shape of a project that allsmith has saved.
- T-LIB-29: a downloaded library is found with its shapes, and no file outside of its folder is read.
