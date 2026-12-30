# allsmith: more tools for parts, drawings and boards (components)

Design: [more-tools.md](more-tools.md) · Tests: [more-tools.tests.md](more-tools.tests.md) · Evidence: [more-tools.sources.md](more-tools.sources.md)

For whoever builds a slice: chapters 4 to 6 of the design. For modified components only what this design adds to their earlier cards.

## 4. Components

**Words used everywhere**, in the window, the tools, the code and the files:

- **Named number:** a number of the project with a name, such as `wall = 2`. In the window "Numbers". Never "parameter" or "variable".
- **Formula:** the text that a number follows, such as `wall + 0.3`. **Result:** what it gives.
- **Switched off:** a step that is kept but not built. Never "suppressed".
- **Follows:** a line in a sketch that is an edge of the body. **Let go:** make it an ordinary line.
- **Real thread:** a groove in the body. **Thread note:** the text at a hole, as today.
- **Standard part:** a screw, nut, washer, insert or standoff made from the table.
- **Look:** colour and material of a part.
- **Hidden:** not shown in the 3D view, but still there. **Section in the 3D view:** cut for looking only. A **section view** is on a drawing, as before.
- **Exchange:** put another part in the place of one in an assembly.
- **Hole callout:** the line at a hole on a drawing. **Note:** text on a drawing.
- **Cutting file:** a DXF file of one flat face or sketch at 1:1.
- **Board tool:** something that makes several edits of a board from one wish. **Left out:** what it did not do, each with a reason. **Not judged:** what it cannot tell.
- **Channel:** a group of components that is there several times with the same wiring.
- **Current of a net class:** what the user says that its nets carry.

### Formula (new) · Pure
- **Interface:** `value(text, numbers)` → number, or an error with the place in the text: unknown name, unknown unit, missing parenthesis, division by zero, not a finite number, too long, too deep. `names(text)` → the names it uses. `renamed(text, from, to)` → the same text with one name changed and nothing else touched. `is_name(text)`, `is_reserved(text)`.
- What it understands: A701 to A704 and A821. `-2^2` is -4, `2^3^2` is 512, `10 mm` and `10mm` are the same, `1 in + 2` is 27.4. A unit follows a number or a parenthesis and binds more tightly than `*`.
- The cases stand in one file, `cases.json`, which the tests of the window read too. It does not have to give the same errors, only the same results and refusals.
- Pure: no I/O.

### Lettering (new) · Pure
- **Interface:** `outlines(text, height)` → for each letter its areas, each with an edge and holes of lines and quadratic curves, in millimetres, baseline at 0, or the letters that the font does not have. `width(text, height)`, `advance`, `size_for` and `metrics` for what is written on paper. `DATA` → the bytes for the PDF writer.
- The font is the one of the drawings, DejaVu Sans Condensed, which moves here from DrawingExporter with its licence. `height` is that of a capital letter.
- Pure: no I/O.

### Fasteners (new) · Pure
- **Interface:** `SIZES`, or `ScrewSize::named("M3")` → pitch, holes (fine, medium, coarse, for cutting a thread), cap, button and countersunk head, hexagon, nut, washer, counterbore, countersink, insert with its hole and wall, standoff. A field is missing where the norm has none for that size. `hole(size, fit, head)` → numbers for the hole step, or nothing if there is no such hole. `StandardKind` → title, norm, the sizes it is made in, and their usual lengths.
- Its test writes all holes and kinds of parts to `apps/desktop/src/generated/screws.json`. So the hole form fills in numbers without asking, and finds the screw that an old hole is for: `recognized(numbers)` in `src/shared/model/screws.ts` → size, fit and head, if all numbers are those of the table (A863).
- Each number has two sources, listed in [more-tools.sources.md](more-tools.sources.md). Heads have their largest size by the norm.
- Pure: no I/O.

### DocModel (modified) · Pure
Everything new is left out of a file as long as it is not used, so version 3 of the files stays (Q45).

- **Named numbers.** `Project.numbers: [NamedNumber{name, formula, note, value}]`. A step gets `formulas: {field: formula}`, where the field is the path of the number inside the step, such as `distance`, `depth.depth`, `plane.offset` or `holes_diameter`. A rule in a sketch gets `formula`. The plain number stands where it always stood.
  - `EditNumbers{edits}` takes a list of `Set{name, formula, note}`, which adds or changes one, `Rename{name, to}`, which rewrites every formula, and `Delete{name}`, which is refused while something uses the number. `EditFeature` and `AddFeature` take `formulas`; when `EditFeature` leaves them out, a formula stays as long as the number at its place is unchanged (A706). `SetConstraintFormula` gives a rule a formula, `SetConstraintValue` ends it.
  - Which numbers of a step can follow a formula stands in one function, `slots` in `formulas.rs`. A new kind of step or field adds its numbers there.
  - After every command all numbers are worked out in the order in which they need each other, then all formulas. Fields that count, such as the number of copies, need a whole number. Reading a project does the same once. `builds_like` tells whether a step has to be built again: texts of formulas alone change nothing.
  - Errors are `InvalidArgs{field, reason}` with the place, such as `numbers.wall`, `kind.depth.depth` or "distance of Extrude 1 in Box", and `InUse{what, by}` with up to five users.
- **Planes.** `PlaneRef::Face{face, offset}`, `Middle{first, second, offset}`, `Turned{from, around, angle, offset}`, where `from` is one of the three standard planes or a face, and `around` an axis as in a pattern. The offset goes along the plane's normal.
- **Ends of an extrusion.** `until: None | ThroughAll | Face{face, offset}` and `other_side: distance`. With an end that is not a distance, `distance` can be left out, and the window leaves it out (A835). A712, A713.
- **Chamfer** gets `second: {distance, on}`, **shell** gets `outward`.
- **Rule `Diameter{curve, value}`** for circles and arcs.
- **Patterns and mirror** repeat `source`, one step or a list of up to 20. A single one is written without a list, as in the files of before (A836). A row gets `second: {axis, spacing, count}`.
- **New steps:** `MoveBodies{bodies, motion, copies}` with motion `Move{x, y, z}`, `Turn{axis, angle}`, `Mirror{plane}` or `Scale{factor}`, where no copies means that the bodies themselves are moved (A838); `SplitBody{body, plane, keep: Both | Front | Back}`; `Text{plane, text, height, depth, x, y, align, angle, reverse, operation}`; `Thread{face, pitch, length, from_end, left_handed, play}`.
- **Steps.** `Feature.off`, `SwitchFeature{part, feature, off}`, `MoveFeature{part, feature, before}`; `before` is a step or the end. A refusal names the step that it would have to cross (A723).
- **Whole parts.** `DuplicatePart{part, id, name}` adds a copy with new IDs everywhere, right behind the original (A842). `AddPart` takes the steps, look and formulas a part begins with.
- **Sketches.** `Reshape{entity, geometry}` changes a line, arc or circle and keeps its ID, so that rules and the names of faces hold. `SketchEntity.follows: ShapeRef`, with `LetGo{entity}`. An entity that follows can be construction or not, but cannot be reshaped or moved. `settle(project, part, sketch, points, radii)` writes down where a sketch lies after the body under it has changed (A855).
- **Look.** `Part.color` as `#rrggbb`, `Part.material{name, density in kg/m³}`, `SetPartLook{part, color, material}`.
- **Assemblies.** `ExchangePart{assembly, instance, part}`. The joints get their new shapes with `EditJoint` in the same change, and what is repeated comes as `AddInstance` and `AddJoint`.
- **Drawings.** `DrawingView.lines{hidden, smooth}`; `Dimension.tolerance: Both(value) | Limits{upper, lower} | Fit(code)`; the kind `Hole{edge}`; `TitleBlock.tolerances`; `Drawing.notes: [Note{id, view, on, at, kind: Text{text} | Surface{removal, ra}}]`, where a note without `view` stands on the sheet and one without `on` has no arrow; `DrawingView.part_numbers: {instance: place}`, where `{}` shows them all where there is room (A893); `Drawing.parts_list: true`.
- `fits.rs`: `deviations(code, size)` → upper and lower, for A761.
- Pure: no I/O.

### ElectronicsModel (modified) · Pure
- NetClass gets `current` in ampere, above 0 and at most 100, and `needs_ground` for nets whose cuts in the ground count on two layers, too (A916). The rules get `warmer_by` in kelvin, 10 by default, from 10 to 100. All of them are left out of the file when they are not set. KiCad has no place for them, so saving for KiCad lists them as left out.
- A net tells whether it is ground (A796).
- Pure: no I/O.

### OcctBridge (modified) · Compact
- New calls: chamfer with two sizes and the face of the first; walls outward; a body moved, mirrored or scaled by a matrix; smallest distance with both points, for bodies, faces and edges; centre of gravity; a face or edge as line, arc or circle; hidden lines from triangles; smooth edges; colours in a STEP file; `coil`, which sweeps a profile along a spiral with a curve of its own for each turn; `round_face`, which tells of the side of a shaft or a hole where it begins, its radius and length, and whether it goes all the way around; `is_solid_around`, which looks for material on a circle. The quadratic curves of letters join lines, arcs and circles as a kind of segment.
- **Failure behavior:** every call that can throw returns `Result`. No further library is linked or packed.
- **Security:** counts are checked before OCCT is called, so that no request can ask for a spiral with a million turns.

### KernelWorker (modified) · Full
- **Steps:**
  - *Ends:* an extrusion through all goes beyond the body that it changes. One up to a face is cut at the face's plane, shifted by the offset along the extrusion (A832). The face has to be flat and lie in front of the whole sketch, otherwise the step is refused with the reason. The end is named `<step>/cap/end` as always.
  - *Walls outward* have new faces `<step>/outer/<name>`. The inside keeps the names that the surface had (A834).
  - *Moving:* a moved body keeps its ID and the names of its faces, and the solids that a later step repeats go along with it (A839). Copies are bodies of the step, with faces `<step>/copy/<n>/<name>`.
  - *Splitting:* two cuts against a half space. The half in front keeps the ID (A721), the other one is a body of the step, with faces `<step>/back/<name>` (A840). Cut faces are `<step>/cut/front` and `<step>/cut/back`. A plane that misses the body is refused.
  - *Repeating* several steps applies them in the order of the part, each at all places before the next one (A836). Copies are `<step>/copy/<i>/…`, and `<step>/copy/<i>x<j>/…` in the second direction (A837).
  - *Text* is one tool of all letters, and one body if it is a body of its own. Faces are `<step>/<letter>/<area>/side/<line>/<piece>` and `<step>/<letter>/<area>/cap/start` and `…/end`, counted from 1. Outlines that overlap, such as a letter and its cedilla, become one piece first.
  - *Thread:* a groove along a spiral, begun and ended outside of the body, cut from a round face that is a shaft or a hole. More than 150 turns, a pitch that is too large for the diameter, or a face that is not round are refused. Faces are `<step>/flank/start/<turn>`, `<step>/root/<turn>`, `<step>/flank/end/<turn>` and `<step>/cap/start` and `…/end`. With play, a ring takes away what is too much between the turns first, and the round face keeps its name (A857).
  - *Planes* are worked out in one place, `datum.rs`, for sketches, mirrors and splits. A turned plane goes through its axis (A831), a middle one looks where its first face looks (A833).
- **Answers:** `Measure{a, b}` → smallest distance and its two points; the angle between two directions; the distance of axes, centres or parallel planes; which of them apply. `Outline{state, plane, shapes}` → for each edge or face its edges in order, as lines, arcs and circles in the coordinates of a plane with their ends in space, or why one cannot be drawn: gone, ambiguous, seen as a point, tilted, neither straight nor round. `Borders{state, face, within}` → each border of a flat face, all the way around, in the plane of the face and seen from outside. What is neither straight nor round becomes lines at most `within` mm away from it. `Interference` gets `gap`: pairs that are closer than it, with distance and both points, besides those that share space. Volume, area, centre of gravity.
- **Where parts can be seen:** `Sightings{items, groups, view}` → for each group points in the view that lie on what shows of it, spread over all of it and away from its edges, and none if it is hidden. For that the triangles are drawn into a picture of 2,048 pixels in which every pixel knows its group.
- **Views:** lines from triangles, hidden lines and smooth ones only when asked. The triangles are those that the parts keep, without normals: OCCT would use normals without the turn of a component. Pieces that belong to one edge are joined.
- **Files:** STEP with a colour for each body.
- **State:** as before, one part or assembly for each request. **Failure behavior:** the step's error with its reason; a request over 30 s ends the process, as before.

### SketchSolver (modified) · Pure
- `Diameter` becomes a radius of half the value. What follows an edge is given: `solve_on_edges(sketch, placed, edges)` puts it exactly there, and nothing moves it. The sketch still holds the old places, which tell on which side of an edge everything belongs. Rules that contradict the edges are named, with the hint that edges are part of it.
- Pure: no I/O.

### AssemblySolver (modified) · Pure
- `carry_over(assembly, instance, old, new)` takes the shapes of the old and the new part → the joints that go over, with their new shapes, and the others with the reason (A756, A883).
- `equal_places(shape, shapes)` → the other places that are like this one (A757). `sort_places(assembly, placements, (instance, joint), places, shapes)` → the free ones, with where one more would stand, and the instances at the others (A885).
- `displaced(before, after)` → the instances that would stand somewhere else.
- Pure: no I/O.

### Rebuilder (modified) · Full
- `rebuild(part, previous, edits)` takes several edited steps and starts at the first. If one of them cannot be built, the change is refused (D141). If a later one cannot, it is flagged (D23).
- A step that is switched off, and what needs it, is `Off{because_of}`: not built, not a problem, and not a failure for a change. DocModel's `needs(features, index)` says what that is, by references, bodies, sketches and operations on "the latest body".
- Before a sketch with entities that follow is solved, their outline is asked from the kernel, from the body as it is at that step, and only when the sketch or that body has changed. If an edge is gone, ambiguous or no longer straight or round, or two edges no longer meet in their corner (A851), the sketch fails, and `strays` names all curves that have lost their edge.
- **Failure behavior:** a kernel that is gone → the change is refused as today. **Concurrency:** one rebuild at a time, by Session.
- Depends on: KernelClient, SketchSolver

### SketchTools (new) · Pure
- **Interface:** `draw(sketch, tool)` → `Drawn{sketch, dropped}`: the sketch as it is afterwards, and the rules that had to go. Or why not: `Invalid{field}`, `NotACorner`, `TooLarge{at most}`, `NothingToTrim`, `NotOneChain`, `Crosses{at}`, and `FollowsEdge` for cutting a line that follows the body (A854). `Drawn::edits(before)` → the edits that make this of the sketch as it was, for the caller to apply in order.
- Tools: `Slot{from, to, width, construction}`, `Polygon{center, sides, across, angle, construction}`, `RoundCorner{point, radius}`, `BevelCorner{point, size}`, `Trim{curve, at}`, `Offset{curves, distance, closed}`, `Mirror{entities, line}`. What a slot or polygon goes around is a place, or a point of the sketch, on which it stays (A846). `closed` makes a wall from an open chain.
- `outline_offset(outline, distance)` is the same for a bare outline, for PartTemplates. Edges that vanish by it are left out (A901). Where it is too narrow, `TooNarrow{at, at most}` names the place.
- What it makes carries rules, so that it holds its shape (A726), and as few as are needed: the result has no freedom that the sketch did not have, apart from the size that was entered.
- Pure: no I/O.

### PartTemplates (new) · Pure
- **Interface:** `standard(kind, size, length)` → `Template{name, color, material, features}`, or the field that is wrong with the reason. `Template::is(part)` → whether a part is the same one, whatever its IDs are (A742).
- `plan_case(board, choices)` → `CasePlan{sizes, follows_outline, screws, openings, parts, not_done}`, for the form. Whatever is not chosen gets a value that suits the board (A772 to A776). `case(board, choices, prefix)` → `CaseParts{case, lid, numbers, plan}`: the steps of both parts, and the numbers that have to be in the project before them.
- A board is handed in as plain values, `BoardShape{outline, thickness, holes, components}`. A component has its name, its place, its angle, and a box above and below the board. So this crate knows nothing of electronics.
- Both parts are drawn where the board lies, with z = 0 at its underside. So they stand right in an assembly as they are, whatever numbers they get later.
- The numbers are `<prefix>_gap`, `_wall`, `_floor`, `_below`, `_board`, `_above`, `_lip`, `_play`, `_opening` and `_corner`, as far as a step uses them. The steps follow them by formulas, and have names such as "Posts" and "Opening for J1".
- It refuses, and names the field: walls for which the outline has no room, a component that stands in the wall and has no opening, sizes without room for a component, an insert or the lip. What the case can do without is `not_done`, in whole sentences: a hole that gets no screw and why, a screw that has no usual length, heights that are guesses.
- Depends on: Fasteners, SketchTools, Formula, SketchOutline
- Pure: no I/O.

### FlatFiles (new) · Pure
- **Interface:** `cutting(outlines)` → bytes of a DXF file and its corners, or `Open{at}`, `Nothing`. `read(bytes, unit)` → curves in millimetres, their corners, joined ends, and what was left out by kind; or `NotDxf{reason}`, `TooLarge`, `TooManyCurves{count}`, `Nothing`. `printing([(name, meshes)])` → bytes of a 3MF file, or `NotClosed{name}`.
- `dxf` is the frame of a DXF file: head, tables, blocks, and a number for each object. Cutting files and sheets both use it.
- A cutting file is DXF of 2000 with `$INSUNITS` 4, everything on layer `CUT`, circles as CIRCLE, closed outlines of lines and arcs as one closed LWPOLYLINE with bulges.
- Reading: A768 to A770. Blocks are nested at most 8 deep. Ellipses and splines become lines within 0.01 mm. Curves that lie on each other count once.
- A 3MF file is written with the library `zip`, and points of equal place are one point.
- **Security:** input from outside. Size, count and nesting are limited before anything is built from it, and numbers that are not finite are refused.
- Pure: no I/O.

### DrawingEngine (modified) · Full
- Works out: which lines a view shows, and whether they come from triangles: with more than 60 bodies, or with a curve that is over five times as long as its ends are apart, as only threads and springs have (D154); the text of a hole callout from the step that made the hole (A760), or from the measured diameter if no hole step did; tolerances under or behind a value; where notes and surface marks point (`pointing.rs`); numbers in circles from the bill of materials, placed around the view without crossing leaders (`part_numbers.rs`) and clear of everything else on the sheet (`room.rs`); the parts list as lines and texts.
- `ModelSource.listed_parts(assembly)` gives the lines of the bill of materials: name, material and instances.
- A note or callout whose edge is gone is marked, as a dimension is. A view whose numbers cannot be worked out has the reason beside it, and is drawn all the same.
- **Failure behavior:** a view that the kernel cannot draw is marked with the reason, the rest of the sheet is there.
- Depends on: KernelClient, Lettering

### DrawingExporter (modified) · Pure
- Draws them in PDF and DXF. In DXF, notes and callouts are text, so that they can be edited.
- Depends on: Lettering, FlatFiles
- Pure: no I/O.

### BoardTools (new) · Pure
- **Interface:** `work_out(board state, copper, tool)` → `Outcome{edits, done, summary, left_out, to_check, not_judged}`, or why nothing can be done. `summary` says in sentences what was done to copper, because one clean-up does several kinds of things. Each remark is `{items, what, reason}`: where to look, and two parts of one sentence. `figures(board state, copper)`. `channels(board state, copper, components)` → groups that are wired in the same way, each with its pairs of components and the values that differ, the first difference of those that are not alike, and components that every group has but nobody chose.
- Tools: `Align{components, to}`, `Spread{components, along, gap}`, `Grid{components, columns, across, down, at}`, `Circle{components, center, radius, start, clockwise, turn}`, `Stitch{net, area, spacing}`, `LineWithVias{net, tracks, spacing}`, `HeatVias{pad, spacing}`, `CleanUp{nets}`, `Widen{nets, width}`, which goes by the current without a width (A920), `PlaceNames{components}`, `RepeatChannel{components, to}`.
- Nothing new may break a rule: each via, wider track, text and copied piece is checked before it is among the edits, against the board as it will be then. Components are the exception (A782).
- Locked components are never moved, and are named in `left_out`. Tracks and vias cannot be locked (A915).
- Places for names: first every name gets one where it touches nothing, and those that can be read already stay. Then a name without a place takes the one that the least speaks against, and whatever name is in its way there looks for another one in turn. The state in which the most names have a place is kept, and at last each looks for a better one as long as any finds it (A921 to A923).
- Equal groups: the search begins with the component that the fewest others can stand for, and goes on from net to net. Where several are wired in the same way it tries one after the other. It stops after a fixed number of tries (A930). A group that differs is named by its component that is most like the main one.
- A layout is repeated in two steps. First the components are checked at their new places, and a group that cannot stand there is left out as a whole. Then its new copper is checked piece by piece (A928).
- Copper areas draw back from new copper. So they are filled once more with it, and a via or width that would cut something off from an area is given up: the nearest to the lost connection first, until none is lost. Up to 16 that were given up are then tried again one by one.
- Everything happens within 10 s for a board as in Q49. It gives up as soon as nobody waits for it any more.
- Depends on: BoardChecker, CopperFiller, CopperGeometry
- Pure: no I/O.

### BoardChecker (modified) · Pure
- New rules, all warnings: `track_too_narrow_for_current`, `vias_too_few_for_current`, `track_crosses_ground_cut`. They can be accepted like the others.
- `Currents::too_narrow(net)` → the tracks of the net that are too narrow, the worst first, each with the width that it needs, or why the tables cannot tell. The widening asks it as well.
- `not_judged(board)` → what the checks leave out, in words. It reads the document alone, so nothing flickers while the areas of a board are filled.
- `LeadingNowhere` finds tracks and vias that lead nowhere, also as if others were gone already. The clean-up asks it again and again.
- The formulas and the worked example are in [more-tools.sources.md](more-tools.sources.md#currents).
- Pure: no I/O.

### CircuitDrafter (modified) · Pure
- `renumbered(circuit, order, only)` → which component gets which name (A800, A931), also for those who only want to know. The step `renumber` gives them.
- The step `duplicate{items, by, turn, mirrored, page}` → the same components, wires, labels and supplies, moved, with new names (A801, A932). A component that is named by its reference brings along what is drawn only for it, and its pins stay on their nets if those have names. The new components stand in the order of the old names, `R2` before `R10`, also when the originals are on several pages.
- A copy never connects with what is there. Without a wish it goes to the nearest free place, or to a new page, and with one it is refused if it would touch something (A933).
- Pure: no I/O.

### CircuitChecker (modified) · Pure
- `compare_plugs(one, other, reversed)` → for each pin the two nets and whether they fit, first those that do not: a supply that meets ground, different nets, a net without a name, connected on one side only, equal, connected nowhere (A802, A935). The two may be of different circuits and boards.
- `is_plug(component, symbol)` → whether the window offers it. Any two components can be compared.
- Pure: no I/O.

### Renderer (modified) · Full
- **Interface:** `set_hidden(bodies)`, `set_section(None | {normal, distance})`. Both hold until they are changed, also when a scene is loaded again. Neither changes the scene.
- With a section, what lies in front of the plane is not drawn and cannot be picked, and the back sides that become visible are drawn in one flat, darker colour of the part (A754, A755). Glass, lines and plates are cut as well.
- Hidden bodies do not count for "Fit".
- For pages and boards, `set_lit(items)`: everything else is dimmed until no item is meant any more. It holds over updates of the picture and ends with another page or board. Names that the picture does not have light nothing.
- **State:** hidden bodies, the plane, and the names of what is lit. **Failure behavior:** as before.

### FlatView (modified) · Pure
- In the picture of a board, the hole of a via has the name of its via, and an open connection the name `open:<net>`. So a whole net can be lit. A click on an open connection still finds what lies below it.
- Pure: no I/O.

### Session (modified) · Full
- **New operations**, each one change, one undo step and with a revision for agents:
  - `edit_numbers(edits)` → which numbers have another result, and which steps follow them.
  - Switching and moving steps and duplicating parts are commands, and go through `apply`. An export names the steps that are off (A844).
  - `use_sketch_tool(sketch, points, tool)` → what is new, and which rules had to go. `points` are edits that come first in the same step, such as points for the tool to go around; `take_edges(sketch, edges or faces, construction)` → what is new, and what was left out and why; `insert_dxf(sketch, {path, unit, center, construction})` → the new points and curves, their size and unit, how many gaps were closed, and what was left out by kind. Also in scripts.
  - `add_standard_part(kind, size, length)` → an existing one if there is one (A742).
  - `make_case(board, choices)` → case, lid, an assembly of both with the board, and the plan with what was not done. Also in scripts, as part of their one undo step.
  - `set_look`; `exchange_part(assembly, instances, part)` → which joints went over, and which did not and why; `repeat_instance(assembly, {instance, joint, places or all equal, on_every_copy})` → which instances are new, and which were at such a place already.
  - `use_board_tool(board, tool)` → what was done, left out, should be looked at, and was not judged. Also in scripts, as part of their one undo step.
- **Questions without a change:** `preview_sketch_tool(sketch, tool)` → what would be new, go or lose its rule; `measure(a, b)` in a part or an assembly as it stands; `weights(part or assembly)`; `figures(board)`; `plan_case(board, choices)`, which waits for the 3D shapes of the board; `channels(board, components)`, also for those who only want to know what is alike; `compare_plugs`; `read_dxf(path, unit)`, what a sketch would get from the file.
- `check_interference` takes `gap`. `problems(board)` also names what nobody has checked.
- **Files for machines:** `write_cutting(face or sketch, path)` → width and height; `write_printing(parts, path)` → each part with its name and size. A cutting file is refused when the face is not flat, or when lines are open or cross each other, naming the place. `check_cutting` and `check_printing` say beforehand what would be refused, so that nobody chooses a file in vain.
- **Invariants:** a tool that would make no edit makes no undo step, and says so. An answer names at most 50 things of a kind, and how many there are.
- **Failure behavior:** whatever a tool refuses leaves everything unchanged. **Security:** files for reading come from the user's file window, or from inside the project for agents.
- Depends on: DocModel, AssemblySolver, Rebuilder, KernelClient, DrawingEngine, SketchOutline, SketchTools, PartTemplates, FlatFiles, BoardTools, CircuitDrafter

### AgentTools (modified) · Full
- **New tools:** `edit_numbers`, `measure` (two things, or weights), `use_sketch_tool` (also edges and DXF files), `make_part` (standard part, copy, case), `set_look`, `use_board_tool`, `check_cable`.
- **New fields and kinds in tools that exist:** steps and planes in `add_feature` and `edit_feature`, also `off`, `before` and `formulas`; formulas for rules in `edit_sketch`; `gap` in `check_interference`; exchanging and repeating in `edit_assembly`; the lists `figures` and `channels` in `get_board`, and the length and vias of each net in its list `nets`; `hide`, `only` and `section` in `render_view`; lines, tolerances, callouts, notes, part numbers and the list in `edit_drawing`; `.3mf` and cutting files in `export_file`; renumbering and duplicating in `edit_circuit`; currents, warmth and the wish for ground in the rules of `edit_board`; `not_judged` in `get_problems`.
- Each answer says what was done, what was left out and why, and what was not judged. `get_model` shows named numbers and formulas. Of a part that is too large for one answer it shows the largest sketches as counts, and reads one of them in pages (A936). What a DXF file has brought is not listed as movable, because nothing holds any of it.
- A field that is not known is refused with its place. One that says what holds anyway, such as `offset: 0` or `outward: false`, is known, although the step leaves it out when it is written.
- **Security:** the rules for paths, revisions and permissions are those of all tools.
- Depends on: Session, Renderer

### AppShell (modified) · Compact
- Passes each request of the window on, and opens the windows for choosing a DXF file and for saving. New requests stand in `src/tools.rs`, those for DXF files in `src/dxf.rs`.
- **Failure behavior:** the typed error of Session. **Security:** a path comes only from the file window: the web view can name no file that the user has not picked there.

### PanelsUI (modified) · Compact
- **Numbers:** a list in the project's tree with name, formula and result; adding, changing, renaming and deleting in place. In every number field `=` begins a formula; the result stands beside it, and an error below it while typing.
- **Forms** for each new step, end and plane. A form shows only what says something for the chosen end or plane, and sends only that. What was entered for another one comes back as long as the form is open. Faces that a plane needs are picked one after the other. The hole form begins with "Screw", "Fit" and "Head", which fill in the numbers; they show what they recognize, otherwise "Own size".
- **Menus:** switch off, move up and down, duplicate, colour and material, save as cutting file, standard part, case for a board, exchange, repeat.
- **Selection:** with two shapes, their distance, the distance of axes or centres, and the angle. For a part: weight and centre of gravity, or that it has no material.
- **Repeat:** at all equal places, or at those that are picked in the 3D view.
- **Files for machines:** the File menu writes the open sketch, the selected flat face or the selected sketch as a cutting file, and otherwise says what to select. The message tells the size and the unit. A 3MF file has the same list of parts as the STL files, with the same ticks.
- **Case for a board:** a button in the list of the parts, and one in the menu of a board. The form shows the plan and asks for it again after every change, so whatever the user has not touched goes on following the board.
- **Interference:** "Also list parts closer than … mm".
- **Failure behavior:** what the session refuses is shown at its field.

### SketchUI (modified) · Compact
- Tools in the bar: slot, polygon, round corner, bevel, trim, offset, mirror, take edges, DXF. A tool shows what it will do before the click. Its numbers stand in a box over the picture (A850).
- "Take edges" lets clicks through to the model as long as it is chosen, and names what was left out. Lines that follow the body are purple and stay where they are when dragged. The panel lets go of the selected ones, or of all lost ones at once while the sketch cannot be drawn on.
- "Insert DXF file" asks for the file. A box over the picture then shows its size, its unit, which can be changed, the gaps that were closed and what is left out. The drawing goes with the pointer until a click puts it down (A900). After a refusal it can be put elsewhere.
- Round shapes are drawn in as many pieces as one can see, and nothing is worked out again while only the pointer moves. So a sketch with thousands of curves stays quick.

### ViewportUI (modified) · Compact
- Hide, show all, show only this: keys (A753), menu, and an eye in the tree. "Section" beside "Fit": axis, slider, flip.
- Depends on: Renderer

### DrawingUI (modified) · Compact
- For a view: hidden and smooth lines, part numbers. Turning a view to isometric or back switches its hidden lines (A889). For a dimension: tolerance. New tools: hole callout, note, surface mark. For the sheet: parts list and general tolerance. Notes, marks and numbers are dragged on the sheet, and what points to nothing or was left out stands under "Needs attention".

### BoardUI (modified) · Compact
- With several components selected, "Arrange" offers: align, spread, grid, circle, and free places for their names. Without a selection it offers them for all names. With a net: length and vias, stitch, widen, clean up. With a copper area: stitch it. With tracks: vias along them. With a pad: vias under it. With one or more components: repeat their layout, with a tick for each group that was found. The router's panel cleans up the whole board.
- "Measure" beside the tools. The net that is selected lights up, the rest is dimmed, until Escape. It is one of the things that can be selected, as `net:<name>`, but cannot be moved or deleted. The app names the nets of all pads in one request.
- The board's figures stand beside its rules. They are counted only while somebody looks at them, and each net in them leads to its place on the board.
- What a tool did, left out and did not check stays until it is closed, and each entry leads to its place.
- Each net class has a current, and on boards with two layers a wish for unbroken ground. Below the problems, folded, stands what nobody has checked.
- "Show in the circuit" for a component or net, wherever a net has its button. Not for what is only on the board (A934).

### CircuitUI (modified) · Compact
- Renumber with order and a list of old and new names. Duplicate what is selected: the copies hang at the pointer, and each click puts down another one, until Escape. Compare two plugs, with a table that begins with what does not fit.
- "Show on the board" for a component or net, if there is a board. The way to a net in the circuit selects all that a page shows of it, and opens another page if need be.
- Circuits and boards do not know each other: the app hands each of them the way to the other.

## 5. Key flows

**A named number changes**

```mermaid
sequenceDiagram
  actor U as User or agent
  participant S as Session
  participant D as DocModel
  participant R as Rebuilder
  participant K as KernelWorker
  U->>S: set_number(wall, "3")
  S->>D: SetNumber, then recalculate
  D-->>S: steps with another number, by part
  loop each part that has one
    S->>R: rebuild(part, edited steps)
    R->>K: build from the first edited step
    K-->>R: bodies, or why not
  end
  alt one of the edited steps cannot be built
    S-->>U: refused, naming part and step. Nothing has changed
  else
    S->>S: assemblies, boards that follow a sketch, one undo step
    S-->>U: what has changed, and which later steps are broken now
  end
```

**A sketch that follows edges**

```mermaid
sequenceDiagram
  participant R as Rebuilder
  participant K as KernelWorker
  participant P as SketchSolver
  R->>K: outline(edges, plane), from the body before this sketch
  alt an edge is gone or no longer straight or round
    K-->>R: which one
    R-->>R: the sketch is flagged, what stands on it is blocked
  else
    K-->>R: lines, arcs and circles
    R->>P: solve, with these points given
    P-->>R: points
    R->>K: build the step on it
  end
```

**A tool for a board**

```mermaid
sequenceDiagram
  actor A as Agent
  participant S as Session
  participant B as BoardTools
  participant C as BoardChecker
  A->>S: use_board_tool(stitch GND, revision)
  S->>B: edits(board state, tool)
  loop each via
    B->>C: does it break a rule there?
    C-->>B: no, or which
  end
  B-->>S: edits, left out with reasons
  S->>S: one change, one undo step
  S-->>A: 214 vias, 31 places left out: too close to a track (22), outside of the ground on the bottom (9)
```

**Exchanging a part:** Session knows the faces and edges of both parts already. For every joint of the instance, AssemblySolver looks for faces or edges of the same kind at the same place (A756), measured in the coordinates of the parts. One hit: the joint goes over. None or several: the joint keeps its old shape, is broken, and is named in the answer. What a broken joint held gets the place where it stood, so nothing moves.

## 6. Security and errors

- **What comes from outside:** formulas, names, notes and text for engraving; DXF files; everything that an agent sends. Each has a limit of length or count that is checked before any work: A701, A702, A734, A763, A770.
- **Formulas** are read by our own parser, which knows numbers, names and the functions of A704 and nothing else. They cannot call anything, and nesting is limited so that no text can use up the stack.
- **DXF files** are read by our own reader. It takes at most 20 MB, limits count and nesting before anything is built from the file, refuses numbers that are not finite, and answers a broken file with a reason, not with a panic.
- **Files are written** only through ProjectStore, as before. The names of parts in a 3MF file are escaped.
- **Agents** can do nothing with the new tools that the user could not do in the window. Reading a DXF file is limited to the project's folder for them.
- **Too large, too long:** the kernel stops after 30 s as before. Board tools stop after 10 s and keep what is done, with "stopped after …" in `left_out`.
- **Errors** have the kinds that the window and agents know already: INVALID_ARGS with field and reason, STALE, IN_USE, KERNEL, EXPORT_FAILED, IMPORT_FAILED. New is FORMULA with the place in the text.
- **Observability:** what a tool did is one line in the log with its kind, count and time. No text of the user is logged.
