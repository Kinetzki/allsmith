# allsmith: test specification, boards in 3D

Companion to [board-3d-view.md](board-3d-view.md). One row per rule. The numbers leave room for those of the [exploded view](exploded-view.tests.md). Probes are inputs that share the expected result; one parametrized test covers them. All tests of the earlier designs keep passing.

"The small board" has a plate of 40 x 30 x 1.6 mm. On each side it has a track, a pad with its opening, a via and a text, and one plated hole goes through it. Places are compared to within 0.01 mm, areas to within 0.1 %. Tests of the renderer and of the real window need what they needed before.

## BoardSurface
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SURFACE-01 | the small board | painted | at each place of a side lies what is seen there on the finished board: lighter green over the track, gold on the pad, the board itself beside the pad in its opening, white on the text, green elsewhere | front; back, seen from below; a board with nothing on it: green only | unit | R76, D101, A518, A519 |
| T-SURFACE-02 | copper, openings and printing that lie over each other | painted | no place of a side has two surfaces at the same depth, and each kind has the right area | a track that ends in a pad; two texts over each other; a text over a pad, which ends at the opening; an opening without copper; an area with a cut-out and a track in it | unit | R76, A521, A522 |
| T-SURFACE-03 | things that reach over the edge, a cut-out or a hole | painted | their paint ends there | half a pad beyond the edge; a text across a cut-out; a slot; a component that lies beside the board; a hole that the plate leaves out: painted over; on a large board, corners of the edge that are closer together than the picture can tell | unit | A521, A217 |
| T-SURFACE-04 | a painted plate and the plain one | compared | faces and edges have the same numbers; all paint of a side belongs to its one face, lies at the height of that face or up to 0.02 mm below, and faces outwards; everything else is the same | 0.4 mm and 1.6 mm thick; cut-outs and slots | unit | A523, A229 |
| T-SURFACE-05 | vias | painted | a dark dot where an opening leaves the hole free, nothing where the solder mask covers it | covered on one side only; a via in a pad; one that ends inside the board | unit | A520 |
| T-SURFACE-06 | boards that make no sense or would take too long | painted | no panic; above a limit the plate stays as it is, and the log says so | decided within 1 s each: 10,000 tracks that cross 10,000 others, 1,999 wide ones from one point, 1,900 discs with one centre that cross at their corners, outlines of more than 2 million lines; more than a million triangles; a pad whose outline crosses itself; lines without a width; nothing at all | unit | Q1, A526, A536 |
| T-SURFACE-07 | a board of D39's size with 5,000 track pieces, and texts on both sides | painted | within 0.5 s on the reference computer | | unit | Q31, Q32, A530 |

## FlatView
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-FLAT-06 | the small board, and a real one with four layers | `outside` is asked for | at each of 2,000 places of a side, copper, openings and printing are where `board` draws them, and nowhere else | turned and flipped footprints; a text on the back; openings larger and smaller than their pads; filled areas with cut-outs | unit | R76, A522 |
| T-FLAT-07 | a board with everything that cannot be seen on a finished one | `outside` is asked for | none of it is in the answer | inner layers; solder paste; courtyards and other layers for people; outlines of areas; keep-outs; open connections; numbers of pads; the edge as a line; a component that waits beside the board; the ring of a via that has none on this side | unit | A519 |

## Renderer
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-RENDER-31 | a view that was turned, moved and zoomed | its camera is given out and set in another view of the same size | both show the same picture | both projections; refused, and nothing changes: a value too few; NaN; a height of 0 | unit | A502 |
| T-RENDER-32 | a shape of which one face has several colours | drawn, clicked, lit | each run of triangles has its colour, a click anywhere gives that one face, and lighting it lights all that is seen of it | no colours; one for all; refused: runs that do not add up to the triangles | integration | R76, A523, Q1 |
| T-RENDER-33 | an assembly of 200 bodies with 2M triangles, six of them painted plates | orbited | at least 60 fps on the reference GPU | WebGPU; WebGL2 | integration | Q33, A9, A87 |
| T-RENDER-34 | a painted plate | seen from 10 mm and from 3 m away, and from 3° above its surface | no deeper layer shines through | parallel; perspective; front; back | integration | A523 |

## BoardSolid
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SOLID-07 | a board with a cut-out, a plain hole and a plated one | built | the faces of its plate have their colours: green above and below, that of the board itself at edge, cut-out and plain hole, gold in the plated hole; names, volume and the kernel's solid are as before | a slot; two pads with the same hole, one of them plated | unit | A518, A525 |

## Session
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SESSION-69 | a board that stands in no assembly | its scene is asked for | plate and components, the same bodies as in an assembly, called as in 2D; documents, revision, undo steps and the mark for unsaved changes are as before | a component on the back; a footprint without a component; the board also stands in an assembly; a board that is gone: NOT_FOUND | unit | R71, D103, A517 |
| T-SESSION-70 | a board that cannot be a body | its scene is asked for | no bodies, and the reason | no edge; its sketch is broken; more than 20,000 sides; undo brings the edge back | unit | A509, D14 |
| T-SESSION-71 | a board that is shown in 3D | it changes | the next scene has the change, and each body that looks as before has the same shape as before | a component is moved, flipped, deleted; another edge; another thickness; undo; the board is deleted: NOT_FOUND | unit | R72, Q32 |
| T-SESSION-72 | a project with boards in no assembly | opened and changed | no bodies are made and no 3D shapes asked for; for a board that somebody looks at, nothing is worked out before the next scene is asked for | boards in assemblies: as before, and nothing is painted before somebody looks | unit | Q34, Q32, A517 |
| T-SESSION-73 | a board that is looked at by itself | its 3D shapes are loaded | one after the other, each announced with the board; after a change also those that came with it | inside an agent's transaction; two boards; the board is deleted meanwhile | unit | R72, A512 |
| T-SESSION-74 | a board by itself with a component without a 3D shape | the boxes are asked for | that component with the reason and whether its height is known, and without an instance; after a height was entered, the next scene has a box as high as that | still loading; a board without boxes: none | unit | R73, A507 |
| T-SESSION-75 | a board whose 3D shapes and copper areas are still being worked out | `loaded_board_scene` is asked for | it waits for both, and goes on after 45 s with what is there | a board without a body: INVALID_ARGS with the reason; a cancelled transaction ends the waiting | unit | R77, A528 |
| T-SESSION-76 | a board that is looked at by itself and in an assembly, also exploded | the scenes are asked for | all show the same painted plate, which is worked out once and kept until something on the board changes | two ask at once; a change to something else: kept; a new track, copper areas that have caught up: new paint; a board over the limit: plain | unit | R76, A524, A526 |
| T-SESSION-77 | an assembly with a painted board | joints, interference, bill of materials, a drawing, STEP and STL are asked for | all as without paint | a joint at a hole of the board; the ways of the exploded view | unit | A525 |
| T-SESSION-78 | a board of D39's size with 5,000 track pieces | its scene is asked for, the first time and after a change | each time within 1 s, with boxes for shapes that are still loading | | unit | Q31, Q32, A530 |

## AgentTools
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-TOOLS-58 | any host | render_view with a board | a picture of it in 3D, and `from` shows all of it | from below; with a camera; refused, naming field or reason: `exploded`; a board without an edge; one that is gone | unit | R77, A528 |
| T-TOOLS-59 | a window that is played | show_in_app with a board and `view` | the window is asked for that view with these components selected; left out: 2D | refused before the window is asked: another word; `at` in 3D; a track in 3D; `view` for a part | unit | R77, A529 |
| T-TOOLS-60 | a window that is played, with several panes | app_info | it says for each board whether it is shown in 2D or in 3D, and nothing of that kind for other documents | | unit | R77, A529 |

## AppShell
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SHELL-46 | an open project with a board | its scene is asked for, and again after a change | the header has the revision, all bodies and no ways, and only bodies that are new come along | the same board in an assembly, where its bodies have other names; a board that is gone: typed error | integration | R71, R72, Q32 |
| T-SHELL-47 | a board without an edge, and one with boxes | their scenes and their boxes are asked for | no bodies, and the reason in the header; the boxes with their reasons | | integration | A509, R73 |
| T-SHELL-48 | the window with a board | an agent wants it in 3D with a component, asks what is open, and wants it without saying how | 3D with the component selected; the answer says 3D; then 2D | another pane stays as it is; while the user is busy nothing happens | unit | R77, A529, A273 |

## ViewportUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-VIEW-25 | a board | shown | its scene is asked for, drawn and framed from the corner; it is asked for again when the board changes or its 3D shapes are loaded, and for nothing else | answers out of order; a question that fails: message, and the last picture stays; the board is deleted | unit | R71, R72 |
| T-VIEW-26 | a board that is shown | clicked | the component is selected, and all its bodies are lit | Ctrl and Shift; a component on the back; a footprint without a component; the plate, or beside the board: nothing is selected; a component that was deleted meanwhile; a drag selects nothing | unit | R73, A506 |
| T-VIEW-27 | things that are selected in 2D | the pane goes to 3D and back | they stay selected, and components are lit in both | one; several; a track, for which nothing is lit in 3D; one chosen in the list; one selected in 3D | unit | R73, D103, A506 |
| T-VIEW-28 | a board that was turned in 3D | left and shown again in the same pane | it is seen as before | 2D and back; another document and back; a new pane, and the project opened again: framed | unit | A502 |
| T-VIEW-29 | a board without a body | shown | the hint with the button that 2D has, or the reason | the edge is set: the board appears, framed; the edge is lost again | unit | A509, D14 |
| T-VIEW-30 | a board in 3D, by itself and in an assembly | its copper areas have caught up | the scene is asked for once more | a board that is not shown: nothing is asked; the news comes while the window is still reading the change before it, which also changed a part: the faces of that part are read again, too | unit | A524, R72 |

## BoardUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-BOARDUI-10 | an open board | "3D" is pressed, then "2D" | the picture of this pane changes, and the switch says which one it is | Alt+3 to and fro; a second pane with the same board stays; a pane that is split off begins alike; another board and back; the project opened again: 2D | unit | R71, D102, A501, A503 |
| T-BOARDUI-11 | a board in 3D | tools are pressed, by mouse and by key | those for drawing, moving, suggesting and routing are grey and say why, and no key changes the board; "Board setup" and "Put into an assembly…" open | X, V, Z, A, T, M, R, F, L, Del; a track in the hand is put away when switching; back in 2D all work again | unit | D103, A504 |
| T-BOARDUI-12 | a board in 3D | a component is chosen in the list, and its position typed on the right | it is lit, and the command is the one of 2D | "Locked"; the other side; a refused value is shown at its field; there is no list of layers; while the router works: locked, with progress and "Stop" | unit | A505, A510, A511 |
| T-BOARDUI-13 | a board in 3D | a problem in the list is clicked | 2D, with the place of the problem | "Show on the board" in an assembly; "Draw the edge" in the setup | unit | A508 |
| T-BOARDUI-14 | a board in 3D with a box | the box is selected, and a height typed | its details say why it is a box, and one command sets the height for all with this footprint | the line above the view and its list; still loading; no boxes: neither line nor field; in 2D: neither | unit | R73, A507 |
| T-BOARDUI-15 | an open board | "Put into an assembly…" is confirmed | one change adds the board at the origin, and the assembly is open | no assembly yet, or "New assembly": both in one undo step; the last one that was open is offered first; already in there: the form says so; an empty one: "Fixed in place" is on; refused: the reason in the form; cancelled: nothing | unit | R75, D104, A514, A515, A516 |
| T-BOARDUI-16 | 2D, zoomed in on a component | the pane goes to 3D and back | the same place, equally large | another board and back; a new pane: all of the board | unit | A502 |

## PanelsUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-PANEL-43 | an assembly in a project with parts and boards | "Insert board" is pressed and confirmed | only boards are offered, and one change adds the chosen one | in the toolbar; above the list; "Insert part" offers parts only; the first instance is fixed in place; cancelled | unit | R74, D104, A513, A516 |
| T-PANEL-44 | projects without boards, without parts, and without both | an empty assembly is open | what cannot be inserted is grey and says why, and heading and hint name parts and boards | | unit | A513 |

## Cross-component
| ID | Seam / flow | Given | When | Then | Level | Covers |
|---|---|---|---|---|---|---|
| T-SEAM-91 | S51 | the real session and kernel, and a board with real 3D shapes in no assembly | its scene is asked for until all shapes are loaded | boxes at first, then each shape where its footprint puts it | integration | R71, R72, A512 |
| T-SEAM-92 | S15, S17 | the real session and renderer | render_view of a board, from above and from below | two valid pictures, each with the components of its side | integration | R77 |
| T-SEAM-93 | S24 | the WASM build, a painted board as the app sends it, and a scene as the window's own demo writes it | drawn and clicked; the camera is given out and set | both are drawn in their colours, a click gives the face of the plate, and the camera comes back | integration | R76, A502 |
| T-E2E-49 | the real window in the real app | a project with a board is open | "3D" is pressed, then "2D" | the board is seen in 3D within a second, then flat as before; nothing is unsaved, and the console shows no error | e2e | R71, Q31 |
| T-E2E-50 | the real window in the real app | a project with a board and without an assembly is open | the board is put into a new one from the Boards tab, then this is undone | the assembly is open and shows the board; then both are as before | e2e | R75 |
| T-E2E-51 | headless agent | a saved project with a board | it asks for a picture of the board | the picture has green, gold and white, and no file has changed | e2e | R76, R77 |
| T-E2E-52 | the real window in the real app | a project with a board is open | an agent shows a component of it in 3D and asks what is open | the window shows the board in 3D with this component selected, and the answer says so | e2e | R77 |

## Coverage

Which tests cover which requirement, without the `T-` in front.

| | Rendering | Boards | Session | Agent | Desktop | Cross-component |
|---|---|---|---|---|---|---|
| R71 |  |  | SESSION-69 |  | SHELL-46, VIEW-25, BOARDUI-10 | SEAM-91, E2E-49 |
| R72 |  |  | SESSION-71, 73 |  | SHELL-46, VIEW-25, 30 | SEAM-91 |
| R73 |  |  | SESSION-74 |  | SHELL-47, VIEW-26, 27, BOARDUI-14 |  |
| R74 |  |  |  |  | PANEL-43 |  |
| R75 |  |  |  |  | BOARDUI-15 | E2E-50 |
| R76 | SURFACE-01, 02, FLAT-06, RENDER-32 |  | SESSION-76 |  |  | SEAM-93, E2E-51 |
| R77 |  |  | SESSION-75 | TOOLS-58, 59, 60 | SHELL-48 | SEAM-92, E2E-51, 52 |
| Q31 | SURFACE-07 |  | SESSION-78 |  |  | E2E-49 |
| Q32 | SURFACE-07 |  | SESSION-71, 72, 78 |  | SHELL-46 |  |
| Q33 | RENDER-33 |  |  |  |  |  |
| Q34 |  |  | SESSION-72 |  |  |  |

SOLID-07 stands for the colours of the plate (A518). Whether the real look is right is also for the owner to say, after B75.
