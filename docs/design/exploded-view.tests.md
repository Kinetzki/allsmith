# allsmith: test specification, exploded view

Companion to [exploded-view.md](exploded-view.md). One row per rule, numbered on from release 3. Probes are inputs that share the expected result; one parametrized test covers them. All tests of the three releases keep passing.

"The base" is a grounded plate of 100 x 60 x 10 mm, so that the gap of A463 is 5 mm. "Up" is along the direction in which the parts leave. Ways are right to within 0.2 % of the assembly's largest extent. The small assemblies are written as meshes in the tests, and their numbers follow from the rules by hand. Tests of the renderer and of the real window need what they needed before.

## AssemblyExploder
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-EXPLODE-01 | the base with a lid on it, a second lid on that one and a foot under the base | its ways are worked out | the lids go 5 and 10 mm up, the foot 5 mm down, the base has no way | without joints; one lid only; listed in another order; two foils of 0.1 mm on a plate of 500 mm: 25 and 50 mm; two upright sheets of 0.8 mm: 25 mm, and the roof on them 50 mm | unit | R51, R53, D85, A461, A463 |
| T-EXPLODE-02 | parts that are joined along several axes | their ways are worked out | they leave along the axis of the largest ones | a lid along Z and two screws along X: the lid goes up; everything tilted by 6°: along the tilted axis; two axes 0.5° apart count as one; no joints: Z; a joint without an axis does not count | unit | D85, A462 |
| T-EXPLODE-03 | a screw in a hole of the base | its way is worked out | it leaves on the side of its head, by its length and the gap | 8 mm long from above: 13 mm up; 25 mm long from below: 30 mm down; a thread 0.25 mm larger than the hole; a hole 0.1 mm larger than the screw; 40 mm long with a ring around its end under the base, although the middle of the ring is higher than that of the screw: 45 mm up, the ring 5 mm down | unit | D85, A463, A483 |
| T-EXPLODE-04 | a case 30 mm high with a board in it at 10 mm, a lid on it and four screws in the lid | their ways are worked out | the board goes 25 mm up, clear of the walls, the lid no less than the board, the screws 50 mm | upside down: the same downwards; a block at 4 mm in a wide tray or an open channel: 31 mm, also when a mast of 100 mm stands on one wall; beside a single wall or between two posts: 5 mm; a rail that is longer than its channel: 36 mm; a cable that only reaches over the end of a channel: 3.5 mm; walls of 0.5 mm in a case of 1 m: 330 mm; a board in a frame that is a part of its own: 5 mm, the frame 12 mm, or 11 mm when it begins 1 mm higher; a board between two halves: 6 mm, the upper half 12 mm | unit | A466, D85 |
| T-EXPLODE-05 | a part that is joined along another axis than the largest ones, or that stands beside the one it is joined to | its way is worked out | it leaves on its free side | screws from the left and the right in a body 64 mm wide: 13.2 mm outwards; a screw through an upright wall and a ring around its end on the other side: 35.1 mm out and 5.1 mm in; two halves of a part, joined along either axis: 5 mm apart; a block 0.5 mm beside the base; a post in the way: past it, 28.1 mm; a part beside a smaller one that it is joined to: the smaller one keeps its place | unit | A467, D85 |
| T-EXPLODE-06 | a ring on a shaft of 100 mm | its way is worked out | it leaves over the nearer end | at 70 to 80 mm: 35 mm; at 20 to 30 mm: 35 mm the other way; both at once; a lying shaft; two gears on a shaft in a housing of two halves: shaft 10 mm up, gears 33 and 45 mm along it, upper half 20 mm up; a mark on each gear goes along with it | unit | A467, A468 |
| T-EXPLODE-07 | a part that is free on no side | its way is worked out | it goes up or down to where its middle lies, until its box is clear | a core in a closed shell: 30 mm down; a pin in a through hole, its middle above or below that of the base: 13 mm up or down; a panel with the tab of a shelf in its slot: 38 mm up, the shelf 10 mm; two walls with finger joints: 5 and 40 mm up; a screw from the side in a wall without a hole | unit | A467 |
| T-EXPLODE-08 | four equal blocks at the same height, one of them between walls | their ways are worked out | all four go 31 mm up, like the one between walls | everything turned by 45°; one of them 1 mm higher: that one goes its own way, 4 mm; blocks of another part: their own way; equal blocks in the same place: one after the other | unit | A465 |
| T-EXPLODE-09 | three parts of which each lies on the next one, in a circle | their ways are worked out | each gets one, none lies in another at the end, and the work ends | with and without joints; two hooks in each other; twenty such circles in one assembly | unit | A483, Q1 |
| T-EXPLODE-10 | a nut under a plate that stands on a spacer | its way is worked out | it stays as near to the part that it is joined to as the others allow | joined to the plate, which goes 10 mm up: 5 mm; joined to the base: 0 mm; washer and nut under a plate that goes 15 mm up: 10 and 5 mm, both joined to the plate, one of them to the other, or only the nut | unit | A468 |
| T-EXPLODE-11 | parts that have nothing to do with each other | their ways are worked out | each group comes apart by itself and goes along with what it is joined to | two stacks side by side: both lids go up, both bases stay; a mark on a gear: along with the gear; a loose part in empty space stays; a block in the corner of an angle, and a neighbour that reaches 0.3 mm into another part: each goes its own way | unit | A468 |
| T-EXPLODE-12 | an assembly with several grounded parts, or none | its ways are worked out | the largest grounded one stays, without any the largest part | a small grounded part under a large one that is not grounded; all parts grounded: the others leave all the same; of two equal ones the lower, also when the last digits of their volumes differ; of three that are nearly equal, the one that stays has no way | unit | A461, R51 |
| T-EXPLODE-13 | one assembly in several forms | its ways are worked out | they are the same share of its size | 100 times as large; 100 times as small; four times the triangles; its parts in another order; the same once more | unit | A463, R53 |
| T-EXPLODE-14 | items that are empty or broken | the ways are worked out | these have no way, the others get theirs, no panic | no mesh; a triangle without area; NaN; infinity; no items; one item; a link to itself; a link to an item that does not exist | unit | Q1, D14 |
| T-EXPLODE-15 | 600 random stacks of 2 to 12 parts, always the same ones | they are fully apart | no part lies in another one by 1/40 of its volume or more, which is an edge narrower than the distance between two lines. What lay on another part and leaves in the same direction is clear of it by the gap | joints along Z; along any axis; none; blocks with holes; floors with up to two walls, and tables | unit | R51, A463, A467, A468 |
| T-EXPLODE-16 | 200 parts with 2 million triangles | their ways are worked out | they are there within 2 s, on one thread | | unit | Q26, A482 |
| T-EXPLODE-17 | a block that stands beside the base, with a cap on it and a foot under it | their ways are worked out | the block goes 6 mm sideways. Cap and foot go along with it and come off it, 6 mm up and down | a bracket with a screw from above and a nut, joined to the bracket or to the screw: 15 mm up and 6 mm down | unit | R51, A467, A468 |
| T-EXPLODE-18 | a gasket and a pump on the side of a housing | their ways are worked out | the gasket goes 6.75 mm sideways and the pump 13.5 mm | both joined to the housing; the pump to the gasket; the gasket to the pump; two axes 0.5° apart; a cover and its screw: 5.25 and 21.5 mm; a shaft in two blocks, joined to one of them: 90 mm, clear of both | unit | R51, A463, A467 |

## AssemblySolver
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-JOINT-06 | a joint between two parts | its axis is asked for | the direction along which the two sides meet, in the coordinates of the parent | flat face: its normal; round face: its axis; straight edge; round edge; origin: Z; a face or edge that is gone: none | unit | A462, D14 |

## DocModel
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DOC-24 | drawings saved by version 0.3.0 | opened and saved again | no view is exploded, and the files are the same to the letter | views of a part and of an assembly with a board; views that come from them; a distance between two parts | unit | R57, D19, A481 |
| T-DOC-25 | a base view with `exploded` | checked, written and read again | it is kept for an assembly, everything else is refused, naming `kind.exploded` | 0.4; 1; 0, which is left out of the file; refused, in a command and in a file: -0.01; 1.01; NaN; 0.4 for a part | unit | R57, A476, A480 |

## Session
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SESSION-49 | an assembly of a base and a lid | its ways are asked for | one for each instance, for the version that was asked: the lid goes 5 mm up | an assembly without parts: none; one that is gone: NOT_FOUND | unit | R51 |
| T-SESSION-50 | an assembly with joints | its ways are asked for | the direction follows the joints as the parts lie in the assembly | a parent turned by 90°; a joint at a hole of a board; a joint with a lost reference on either side links its parts, without an axis | unit | D85, A462, D14 |
| T-SESSION-51 | an assembly with a board, a part of two bodies and a part that is used four times | its ways are asked for | one way for the board with all its components, one for the part with both bodies, and the four count as equal | 3D shapes loaded, not loaded, missing: the boxes of the drawings count; a board that stands somewhere else takes its components along; an instance without a body has no way | unit | D88, A465, A469, A474 |
| T-SESSION-52 | ways that have been worked out | asked for again | they are only worked out anew when meshes, places, joints or what is grounded have changed | the same version; a change to a drawing; another assembly in between; a joint's value: new ones; a part's shape: new ones; a part that stays where it is but is not grounded any more: new ones; two ask at once: worked out once | unit | R54, Q26 |
| T-SESSION-53 | an assembly whose ways take long to work out | somebody changes the project meanwhile | the change is done at once, and the answer holds for the version that was asked; asking has changed neither documents nor revision, undo stack or the mark for unsaved changes | the user; an agent; undo | unit | R55, D86, Q26 |
| T-SESSION-54 | an assembly with a board | its bodies are asked for at a share | each is at its place plus that share of its instance's way | 0: the same as put together, without ways being worked out for it; 0.5; 1; the board stands upright; the assembly has changed since: bodies and ways of the version that was asked; -0.1, 1.1 and NaN: INVALID_ARGS; an assembly that is gone: NOT_FOUND; a script that is out of time: CANCELLED, for the ways alone, too | unit | R56, A480 |
| T-SESSION-55 | a drawing with an exploded view of an assembly | the drawing, interference, bill of materials, STEP and STL are asked for | only the view has the parts apart, all others are as without it | 0.5; 1; a second view of the same assembly that is put together; the assembly has changed since: the parts and ways of the version that was asked; an assembly that is gone: the view says so; a script that is out of time: CANCELLED | unit | R55, R57, A478 |

## DrawingEngine
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRAW-08 | a base view with `exploded` 0.5 | rendered, with the views that come from it | all of them show the parts at 0.5, and say where they show each instance | projected; isometric; a section cuts the parts where they are drawn; a board has one place for all its components; without `exploded`: as before | unit | R57, A476, A477 |
| T-DRAW-09 | dimensions in an exploded view | rendered | sizes within one part and all angles are as before; a distance between two parts has no number and says why | length, radius and diameter in one part; an angle between two parts; two parts that move alike; `exploded` 0: as before | unit | D94, A66 |

## Renderer
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-RENDER-11 | bodies of two instances, each with a way | the share changes | every body is drawn at its place plus that share of the way, all bodies of an instance together | 0: the same picture as without ways; 0.5; 1; a body without a way stays; `a/` is no beginning of `ab/1` | unit | R51, R52 |
| T-RENDER-12 | parts on their way | picked, framed, zoomed to, highlighted; a body is replaced or added | everything happens where the part is shown; highlights and camera stay; the new body is on its way at once | a click where the part was hits nothing; "Fit" at 0 and at 1 | integration | R59, R54, A471 |
| T-RENDER-13 | a share or ways that are not right | they are set | the share is limited to 0 to 1 or ignored, the ways are refused and the old ones kept, no panic | -1; 2; NaN; a way with infinity; ways for bodies that do not exist | unit | Q1 |
| T-RENDER-14 | 200 bodies with 2M triangles, each with a way | the share changes with every frame | at least 60 fps on the reference GPU | WebGPU; WebGL2 | integration | Q25, A9, A87 |

## AgentTools
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-TOOLS-38 | any host | render_view with `exploded` | the picture shows the parts at that share, and `from` shows all of them | left out and 0: as before; 0.5; 1; with a `camera`, which stays where it was put; refused, naming `exploded`: -0.1; 1.1; a part; a board: refused as a model, until B74 draws boards (T-TOOLS-58) | unit | R56, A480 |
| T-TOOLS-39 | a drawing with a view of an assembly | edit_drawing adds or changes a view with `exploded` | one change and one undo step | an old revision; refused: 1.5; a view of a part; the description has at most 2,000 characters | unit | R57, D7, A480 |

## AppShell
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SHELL-26 | an open assembly | its scene is asked for with ways | the header has one way for each instance, with the beginning that its bodies' names have in common, for the same revision as the bodies | without ways: as before; a part: none; an assembly that is gone: typed error | integration | R51, R54, A475 |

## ViewportUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-VIEW-05 | an open assembly | the switch is pressed | the scene is asked for with ways, and the assembly is shown fully apart and framed, with the slider at 100 % | pressed again: put together and framed, and nothing is asked; pressed once more after 40 %: framed as large as at 100 %, and shown at 40 %; pressed before the first picture is there | unit | R51, D93, A470, A471 |
| T-VIEW-06 | the exploded view | the slider is dragged | the parts follow every step and the percentage is shown; nothing is asked, and the camera stays | to 40 %; arrow keys: 1 % each; 0 %: the view is still on; "Fit" frames what is shown | unit | R52, D84, A470, A471, Q25 |
| T-VIEW-07 | the exploded view at 40 % | the assembly or a part changes | changed bodies and new ways reach the picture together; 40 % and the camera stay | a joint's value; a new part; a deleted part; undo; answers out of order; a change to something else asks nothing | unit | R54, D90, A471, A475 |
| T-VIEW-08 | the exploded view at 40 % | another document is opened in the pane, and then the assembly again | it is at 40 % again | another assembly has its own setting; a pane that is split off starts with 40 % and then goes its own way; after opening the project again: put together | unit | D86, A470, A472 |
| T-VIEW-09 | the exploded view | the pointer is on a part | its name from the list on the left stands beside the pointer | a component: "U3 on Flight controller"; at the edge of the view; no name beside the part, while the camera is moved, and when put together; a hostile name is shown as text | unit | R58, D89, A473 |
| T-VIEW-10 | a document that has nothing to pull apart | it is opened | an assembly with fewer than two parts to be seen: the switch is grey and says why; anything else: no switch | a second part is added: the switch can be used; it is deleted while the view is on: put together | unit | D93, A479 |
| T-VIEW-11 | an answer that takes long or fails | the switch is pressed | after 0.3 s the view says "Working out the order"; after a failure it shows the message and keeps the last picture | switched off meanwhile: nothing more is asked, and the late answer is not used; switched off after a failure; a change that cannot be followed while it is at 40 %; a change while waiting | unit | R51, Q26, Q1 |
| T-VIEW-12 | two panes with the same assembly | one of them is switched to the exploded view | the other one stays as it was | both on, at 20 % and at 100 % | unit | D93, A472 |
| T-VIEW-13 | the exploded view and the tool Joint | faces of two parts are clicked where they are shown | the joint is made between these faces, the view stays apart, and the parts take their new places | Insert part; Interference; a part is selected in the list on the left; a part is deleted | unit | R59, D90 |

## DrawingUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRAWUI-03 | an assembly and the form for a view of it | "Exploded" is set to 40 % and confirmed | the command carries 0.4 | a new view; the details of an existing one, with "Apply"; an error is shown in the form; not touched: 0 | unit | R57, D87 |
| T-DRAWUI-04 | the form for a new view | another model is chosen | "Exploded" is there only for an assembly, and begins at 0 each time | a part; another assembly; back to the first one; the details of an existing view | unit | A476 |
| T-DRAWUI-05 | a sheet with an exploded view of an assembly, and the tool Dimension | an edge is picked | it lies on the drawn line, not where the part stands in the assembly | a view that comes from it; not exploded: as before; an instance without a body has no edges | unit | R57, D12 |

## Cross-component
| ID | Seam / flow | Given | When | Then | Level | Covers |
|---|---|---|---|---|---|---|
| T-SEAM-71 | S4 | the real session and kernel | a drawing with an exploded view of an assembly with a board, whose component has a 3D shape that is no box, is drawn and exported | each part is as far from its place as its way says, on the sheet and in the PDF | integration | R57, D87, A474 |
| T-SEAM-72 | S15, S17 | the real session and renderer | render_view at 0 and at 1 | two valid pictures; at 1 there is background between the parts | integration | R56 |
| T-SEAM-73 | S24 | the WASM build with bodies and ways as the window hands them over | the share is set to 0.5, the pointer is over a part | the part is drawn halfway along its way, and picked there | integration | R51, R52 |
| T-E2E-29 | the real window in the real app | a project with an assembly of a base and a lid is open | exploded view on, slider to 40 %, off | the lid is far from the base, nearer, and in its place again; nothing is unsaved, and the console shows no error | e2e | R51, R52, R55 |
| T-E2E-30 | the real window in the real app | the exploded view is on | an agent changes the value of a joint, and the user undoes it | the picture follows both times, and the parts stay apart | e2e | R54, R59 |
| T-E2E-31 | headless agent | a saved project with an assembly | it asks for a picture at 0.5, puts an exploded view on a drawing and exports the PDF | picture and PDF show the parts apart, and the file of the assembly is the same as before | e2e | R55, R56, R57 |

## Coverage

Which tests cover which requirement, without the `T-` in front.

| | Modeling | Documents | Session | Drawings | Rendering | Agent | Desktop | Cross-component |
|---|---|---|---|---|---|---|---|---|
| R51 | EXPLODE-01, 12, 15, 17, 18 |  | SESSION-49 |  | RENDER-11 |  | SHELL-26, VIEW-05, 11 | SEAM-73, E2E-29 |
| R52 |  |  |  |  | RENDER-11 |  | VIEW-06 | SEAM-73, E2E-29 |
| R53 | EXPLODE-01, 13 |  |  |  |  |  |  |  |
| R54 |  |  | SESSION-52 |  | RENDER-12 |  | SHELL-26, VIEW-07 | E2E-30 |
| R55 |  |  | SESSION-53, 55 |  |  |  |  | E2E-29, 31 |
| R56 |  |  | SESSION-54 |  |  | TOOLS-38 |  | SEAM-72, E2E-31 |
| R57 |  | DOC-24, 25 | SESSION-55 | DRAW-08 |  | TOOLS-39 | DRAWUI-03, 05 | SEAM-71, E2E-31 |
| R58 |  |  |  |  |  |  | VIEW-09 |  |
| R59 |  |  |  |  | RENDER-12 |  | VIEW-13 | E2E-30 |
| Q25 |  |  |  |  | RENDER-14 |  | VIEW-06 |  |
| Q26 | EXPLODE-16 |  | SESSION-52, 53 |  |  |  | VIEW-11 |  |

The order in which parts leave (D85) is covered by EXPLODE-01 to EXPLODE-05, EXPLODE-17, EXPLODE-18, JOINT-06 and SESSION-50, and the owner's review after B64.
