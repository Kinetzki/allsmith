# allsmith: test specification, more tools for parts, drawings and boards

Companion to [more-tools.md](more-tools.md). One row per rule. The numbers leave room for those of other sessions. Probes are inputs that share the expected result; one parametrized test covers them. All tests of the earlier designs keep passing.

Bodies are compared by volume and by place, to 1e-6 of their size. "Refused" means: with the field or thing that is wrong, and nothing has changed. A test whose level is integration and that takes a second or more carries `slow`.

## Formula
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-FORMULA-01 | the list of cases that the window's tests read too | each is worked out | the result of the list, to 1e-9 | `2 + 3 * 4` = 14; `-2^2` = -4; `2^3^2` = 512; `10 mm` and `10mm`; `1 in + 2` = 27.4; `2 in * 2` = 101.6; `sin(30)` = 0.5; `round(2.5)` = 3; `min(3, 1, 2)` = 1; `2 * pi`; names with umlauts and digits | unit | R91, A701, A703, A704 |
| T-FORMULA-02 | texts that are no formulas | each is worked out | an error with place and reason, never a panic | empty; `2 +`; `(1`; `1)`; `wall wall`; `3 ft`; `1/0`; `sqrt(-1)`; `1e999`; 501 characters; 51 parentheses inside one another; `min()`; `open("x")`; a NUL character | unit | Q50, A702 |
| T-FORMULA-03 | formulas and names | a name is changed or checked | whole names are changed, everything else stays as it was typed, spaces too | `wall` in `wall_2 + wall`; `mm`, `sin` and `pi` are taken; `2wall`; 65 characters; two that differ in capital letters only | unit | R91, A701 |

## Lettering
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-LETTER-01 | a text and a height | its outlines are asked for | closed outlines, holes of letters among them, a capital H exactly as high as asked, and the same widths as in a PDF | umlauts; digits; `Ø`, `%`, `B`; a space has a width only; a letter that the font lacks is named; an empty text; 100 letters | unit | R98, A734, A735 |

## Fasteners
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-FASTEN-01 | the table of screws | its numbers are compared with one another and with the file for the window | fine, medium and coarse holes grow; the hole for cutting a thread is smaller than the screw; heads fit into their counterbores; an insert is wider than its hole; the file is up to date; `recognized` finds each size, fit and head again | a number that differs by 0.01 is not recognized; what a norm does not have is missing | unit | R99, A738, A739, A740 |

## DocModel
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DOC-41 | numbers that use one another | one is changed | all that depend on it are worked out in the right order, and only the steps that got another number are told | a circle is refused and names its members; one that uses itself; an unknown name; 1,000 numbers work, 1,001 are refused | unit | R91, D139, A702 |
| T-DOC-42 | formulas in the distance of an extrusion, the depth of a hole, the count of a pattern and a rule of a sketch | a number they use is changed | each plain number has the new result | a count that is not whole; a distance that becomes 0; a field that does not exist; a field that holds a word: refused with part, step and field | unit | R91, D140, A705 |
| T-DOC-43 | a step and a rule with formulas | they are edited | a formula stays when its number was not changed, ends when another number was given, and is replaced when formulas are given | a hole that now goes through loses the formula of its depth | unit | A706 |
| T-DOC-44 | projects of before this design with every kind of step, sketch, assembly, drawing and board | read and saved | byte for byte the same; with one new thing used, only its file changes | a number that was changed by hand in a file: the formula wins | unit | Q45, A708 |
| T-DOC-45 | numbers in use | renamed or deleted | formulas of numbers, steps and sketches follow the new name; deleting is refused and names up to five users | a name that is taken; one that nothing uses is deleted | unit | R91, A707 |
| T-DOC-46 | the new planes, ends, chamfers and shells, and a diameter | they are checked | accepted, or refused with the field | an angle of 361°; a plane turned from a turned one; "through all" for a new body; a second side together with a face as end; a second size of 0; the diameter of a line | unit | R92, R93, A711, A712, A713, A716 |
| T-DOC-47 | the new steps, and patterns of several steps | they are checked | accepted, or refused with the field | 21 steps; a fillet among them; a pattern that repeats itself; 40 × 30 copies; a factor of 0; 101 copies of a body; two mirrored copies; a body that is not there; a file of before with one step | unit | R94, A717, A718, A719, A720, A838 |
| T-DOC-48 | a part with ten steps | one is switched off, one is moved, the part is duplicated | only that has changed; moving across a step that it uses, or that uses it, is refused and names it; the copy shares no ID with the original and is equal otherwise | to the front, to the end; an extrusion before its sketch; formulas and look of the copy; a copy of a copy | unit | R95, A723, A724 |
| T-DOC-49 | a sketch with rules | a line, an arc, a circle is reshaped | its ID, its rules and everything else stay | into another kind; one that follows an edge; a point that is not there: refused | unit | R96 |
| T-DOC-50 | texts and threads | they are checked | accepted, or refused with the field | 101 letters; a line break; 0.9 mm and 1,001 mm high; a pitch of 0.19 and of 10.1; play below 0 | unit | R98, A734, A736, A737 |
| T-DOC-51 | a part | it gets a colour and a material, and loses them again | both are kept, and afterwards the file is as before | `#12345g`; a density of 0; a name of 101 characters: refused | unit | R100, A744, A745, Q45 |
| T-DOC-52 | an assembly with joints | the part of an instance is exchanged | the instance keeps its ID, its place and a name of its own; a name that was made from that of the part follows; joints keep their old shapes | a part that is not there, the same part, a board: refused; the old part was deleted | unit | R103, A881 |
| T-DOC-53 | lines of views, callouts, tolerances and fits | they are checked | accepted, or refused with the field; a fit gives the deviations of the table | every fit at both ends of each step of the table, such as H7 at 3 mm and at 3.001 mm; none above 120 mm; an upper value below the lower one; a fit for an angle or a radius | unit | R104, A758, A761, A888 |
| T-DOC-54 | notes, surface marks, part numbers and a parts list | they are checked | accepted, or refused with the field | 501 characters; 11 lines; a view that is not there; Ra 0; part numbers on a view of a part | unit | R104, A763, A764, A765 |

## ElectronicsModel
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-ELEC-51 | the rules of a board | a net class gets a current and asks for ground, and the board says how much warmer copper may get | all are kept; without them the file is as before; saved for KiCad they are listed as left out | 0 A; 101 A; 9 K; 101 K: refused with the field | unit | R109, Q45, A791, A792 |

## KernelWorker
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-WORKER-21 | a box | a sketch lies at a distance from a face, midway between two faces, turned around an edge | what is made there has the right place | a negative distance; around an axis; by 30° and -90°; faces that are not parallel: refused | integration | R92, D142, A710, A711, A831, A833 |
| T-WORKER-22 | a body with a step in it | an extrusion goes through all, or up to a face, before or behind it, or has a second side | it ends there, also after the face has moved, and its faces have the names of today | through two bodies; past the face and before it; a slanted face; a round face; a face behind the sketch; no body in the way: refused | integration | R93, D143, A712, A713, A832 |
| T-WORKER-23 | a box | it gets a chamfer of 1 × 3 mm, or walls outward | volumes are right, the 3 mm lie on the named face, and the inside of the walls is the old surface | a face that is not at one of the edges, and no opening: refused | integration | R93, A714, A715, A834 |
| T-WORKER-24 | a body with names on its faces | it is moved, turned, mirrored, scaled, with and without copies | the names are kept, copies have their own, volumes and places are right | mirrored twice is as before; factor 2 is eight times the volume; three copies, each further on; a fillet on a moved edge; a pattern after a move | integration | R94, D144, A719, A720, A838, A839 |
| T-WORKER-25 | a hollow body | a plane splits it | the halves add up to it, the front one keeps name and faces, and the cut faces can be used | only the front, only the back; a fillet at the cut; a plane beside the body: refused | integration | R94, D144, A721, A840 |
| T-WORKER-26 | an extrusion, a hole and a cut | they are repeated together, in a row, in two directions, around an axis, mirrored | each copy has all three, with names that tell the place | 10 × 10; a longer row keeps all names; a hole through each copy; a file of before with one step gives the names of before | integration | R94, A717, A718, A836, A837 |
| T-WORKER-27 | a body with straight, round and free edges | the outline of edges or of a face is asked for in a plane | lines, arcs and circles in the coordinates of the plane, loops in order | a tilted circle, a free curve, an edge that is seen as a point: named with the reason; a face with two holes | integration | R97, R105, A731 |
| T-WORKER-28 | a plate | text is raised on it and engraved in it | the body is valid and has the area of the letters times the depth more or less, within 5 s for 20 letters | `Ø8 %B`; turned by 90°; in the middle and to the right; overlapping outlines; repeated; beside the plate: a body of its own; a letter that the font lacks | integration | R98, D148, S159 |
| T-WORKER-29 | a shaft and a nut | both get a real thread, M6, with 0.1 mm play | both are valid, the bolt fits into the nut without sharing space, within 10 s | left-handed; only a part of the length; from the other end; a shoulder and a floor; with a cross hole; 151 turns, half a cylinder, a flat face and a pitch larger than the radius: refused | integration | R98, D148, A736, A737 |
| T-WORKER-30 | bodies whose centre of gravity is known | it is asked for | it is right | half a ball; a box with a hole at one side; two bodies; a mirrored one | integration | R100 |
| T-WORKER-31 | two bodies, one with a colour | they are written as STEP | the file has that colour at that body, and reads as before | none has a colour: the same file as before | integration | R100, A748 |
| T-WORKER-32 | pairs of shapes at known distances | they are measured | smallest distance and its points, angle, distance of axes, centres and planes, and which of them apply; within 1 s for bodies with 500 faces | two balls; parallel and crossed cylinders; a face and an edge; touching: 0; one in the other: 0, and it says that they share space | integration | R101, Q47, D152 |
| T-WORKER-33 | an assembly with gaps of 0, 0.3 and 0.6 mm | parts closer than 0.5 mm are asked for | one pair, with 0.3 mm and the two points | what shares space is listed as today; a value of 0 is the check of today; 100 parts stay within its limits | integration | R101, Q47, A750 |
| T-WORKER-34 | 250 bodies in a view | the view is drawn from triangles | within 5 s, and lines lie within 0.1 mm of the exact ones | with and without hidden and smooth lines; a cut view; turned components that bring their triangles along; the pieces of a round edge are one line | integration | R104, Q48, D154, A758, A759 |
| T-WORKER-35 | parts in a view | it is asked where each can be seen | points on what shows of it, spread over all of it and away from its edges, and none for what is hidden | a pin in a hole; a cut view; several bodies as one thing; what shows only through a hairline; a group that is not there | integration | R104, A765 |

## SketchSolver
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SKETCH-21 | a circle and an arc | they get a diameter | the radius is half of it | together with another radius: the conflict names both rules | unit | R93, A716 |
| T-SKETCH-22 | lines that follow edges, and own ones tied to them | the edges have moved by 10 mm | the own ones follow through their rules, the given ones are exactly where the edges are | a rule that contradicts given points is named; nothing but given points | unit | R97, A732 |

## AssemblySolver
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-JOINT-07 | joints of an instance, and the shapes of its old and its new part | the new part takes them over | a joint goes over to the only shape of the same kind at the same place, and each of the others is named with the reason | 0.009 and 0.02 mm beside it; tilted by 0.05° and 0.2°; of two rims the one with the same radius, of two faces the one as large as before; joints at the origin and of other instances stay; the old part was deleted | unit | R103, D153, A756, A882, A883 |
| T-JOINT-08 | a hole that holds something, and all shapes of the part | equal places are looked for and sorted | each other one with the same radius and direction at the same level, once, and where one more stands there | another size or level; the two halves of a hole; a flat face: refused; one that hangs there or stands there turned: taken; the part that is repeated is either side of its joint | unit | R103, A757, A885 |

## Rebuilder
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-REBUILD-21 | a part with 12 steps of which three are edited at once | it is rebuilt | the kernel builds each step once, from the first edited one on | an edited one fails: refused with its name; a later one fails: flagged; one that was broken before: does not count | unit | R91, Q46, D141, A709 |
| T-REBUILD-22 | a pattern of three steps, a moved and a split body | a step before them is edited or deleted | what needs it is known, as with the steps of today | the second of three; the body that was split | unit | R94 |
| T-REBUILD-23 | a part with ten steps | one is switched off, and on again | it and what needs it are off and say because of what, the rest is built; afterwards everything is as before | a sketch; a body used by a later step; a fillet on its face; all of them; none of it is a problem or keeps a change back | unit | R95, D145, A722 |
| T-REBUILD-24 | a sketch that follows three edges | the body under it changes | the kernel is asked for the outline before the sketch is solved, and the step stands on the new one | an edge is gone, is there twice, is no longer straight: the sketch is flagged and names it; without such lines nothing is asked | unit | R97, A731, A733 |

## SketchTools
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SKTOOL-01 | an empty sketch, and one with points | a slot and a polygon are drawn | sizes are right and stand as numbers, only place and angle are free, of a level one only the place | slanted; 3, 6 and 50 sides, measured across the flats; around points of the sketch, on which they stay; as construction lines; 2 and 51 sides, a slot without a length: refused | unit | R96, A725, A726, A846 |
| T-SKTOOL-02 | two curves that meet | their corner is rounded or bevelled | the arc touches both, both are shorter, and distances measured to the corner hold | 90°, 30°, 170°; a line and an arc; too large: the largest that fits is named; a point where three meet, lines that follow: refused | unit | R96, A727 |
| T-SKTOOL-03 | curves that cross | one is trimmed | the piece under the click is gone up to the next crossings | a circle becomes an arc; the end of a line; a piece in the middle leaves two; no crossing: all of it; rules that lose their point go and are named | unit | R96, A728 |
| T-SKTOOL-04 | a closed outline and an open chain | they are offset | corners are sharp, arcs stay arcs, and the area is right | inward and outward; a wall from an open chain; too far inward, or into itself: refused | unit | R96, A729 |
| T-SKTOOL-05 | an outline beside a line | it is mirrored | the copy follows when the original changes | points on the line are shared; arcs and circles | unit | R96, A730 |
| T-SKTOOL-06 | the result of each tool | the real solver solves it, and again with its size times 1.5 | it holds its form, nothing is over-determined, and nothing is free that was not free before | each tool in three sketches | unit | R96, A726 |

## PartTemplates
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-TEMPLATE-01 | every kind of standard part in every size | its steps are asked for | they are valid steps with the numbers of the table | a length of 0 and of 1,001; a size that the norm does not have: refused | unit | R99, D149, A741 |
| T-TEMPLATE-02 | a standard part | its name and look are asked for | `Cap screw M3 × 10 (ISO 4762)`, steel | an insert is brass; a nut has no length in its name | unit | R99, A743 |
| T-TEMPLATE-03 | a board of 50 × 30 mm with four holes | a case is asked for | the steps of case and lid are valid, and follow the case's numbers: with another wall everything still fits | an L-shaped, a round and a rounded outline; without openings; the gap of the lip | unit | R106, D156, A772, A773 |
| T-TEMPLATE-04 | outlines with notches | a case is asked for | the wall has the same thickness everywhere | a notch that is narrower than two walls: a box around the board, or refused with its place if the walls have to follow it | unit | R106, A729 |
| T-TEMPLATE-05 | boards with holes and components | a wish is suggested | screws by the size of their holes, openings for what reaches the edge, heights from the parts | holes of 2.9 and 5.3 mm; no holes: a ledge; a component where a post would stand: no screw there, with its name | unit | R106, A774, A775, A776 |

## FlatFiles
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-FLATFILE-01 | outlines of lines, arcs and circles | they are written as a cutting file | read again they are the same; circles are circles, outlines closed, everything on one layer, in millimetres | two holes; free curves within 0.01 mm; an open outline: refused with its place; nothing: refused | unit | R105, D155, A767 |
| T-FLATFILE-02 | DXF files with every kind of A768 | they are read | the curves are where they belong, and what was left out is counted by kind | inches; no unit; a chosen unit; blocks that are nested, scaled and mirrored; ends 0.01 mm apart are joined, 0.05 mm are not; doubles count once | unit | R105, A768, A769 |
| T-FLATFILE-03 | files that are broken or hostile | they are read | an error, never a panic, within 1 s each | random bytes; cut off at every hundredth byte; a block that contains itself; `1e308`; not a number; 20 MB and one byte; 4,001 curves | unit | Q50, A770 |
| T-FLATFILE-04 | meshes with names | they are written as 3MF | a ZIP file with three texts, equal points once, each edge in two triangles, millimetres | two parts of the same name; `<&"` in a name; a mesh with a gap: refused with its name | unit | R105, A771 |

## DrawingEngine
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRAW-21 | parts with holes | callouts are worked out | `4× ⌀6.6 ↧10` and below it `⌴ ⌀11 ↧6.4`, with an arrow that points at the middle | through; a thread; a countersink; one hole; repeats and copies count, the halves of a split body once, other sizes apart; a hole that no hole step made and the chamfer of one: their own diameter; a straight edge, or one that is gone: marked | unit | R104, A760, A886, A887 |
| T-DRAW-22 | dimensions with tolerances | the sheet is worked out | one value with ±, two values above each other, or a fit with its values in brackets, and the dimension line leaves room for them | 0 has no sign; inches; an angle; at a callout; at a thread: marked; a dimension that is broken | unit | R104, A761, A888, A890 |
| T-DRAW-23 | views | the kernel is asked for them | hidden and smooth lines only where they are wanted, triangles for more than 60 bodies or a real thread | 60 and 61; a section view; an exploded one; one turn of a thread; a curve that goes around once: exact | unit | R104, D154, A758 |
| T-DRAW-24 | notes and surface marks on edges and faces | the sheet is worked out | text and mark with a leader that ends at the shape, and moves with its view | ten lines; without an arrow; the three forms of the mark, also right on its line; an edge, a face, a hole and a free curve; the note is in the way of its own leader; the shape is gone: marked | unit | R104, A763, A764, A891, A892 |
| T-DRAW-25 | a view of an assembly with part numbers | the sheet is worked out | equal parts have the number of the bill of materials, circles stand outside of the view, leaders do not cross | 1, 12 and 40 instances; one that was dragged stays; one that cannot be seen is named; two views; each kind of thing that circles keep clear of; a sheet that is too full | unit | R104, A765, A893 |
| T-DRAW-26 | a sheet with a parts list | it is worked out | a line for each part above the title block, with the heading at the bottom | 40 and 41 lines; a long name; no material; a small sheet | unit | R104, A766, A894 |

## DrawingExporter
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRAWEXP-11 | a sheet of before this design | written as PDF and DXF, with the font in its new place | the same bytes as before | | unit | R98, Q45, S160 |
| T-DRAWEXP-12 | a sheet with callouts, tolerances, smooth edges and a general tolerance | written as PDF and DXF | everything is there, and texts are texts | the signs ⌀ ↧ ⌴ ⌵ ± ×; two values above each other; without a general tolerance | unit | R104, F148, A889, A890 |
| T-DRAWEXP-13 | a sheet with notes, surface marks, part numbers and a parts list | written as PDF and DXF | everything is there, and texts are texts | brackets and backslashes in a note; ten lines; the three forms of the mark | unit | R104, A763, A764, A766 |

## BoardTools
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-BTOOL-01 | six components | they are aligned and spread | courtyards touch one line, and gaps are equal | each edge and both middles; turned by 45°; on the back; a locked one gives the line; two of them; a chosen gap | unit | R107, A778, A779 |
| T-BTOOL-02 | ten components | they are set in a grid and on a circle | rows in the order of their names, R2 before R10; equal angles | three columns; the spacing that is offered; with and without turning along; one component: refused | unit | R107, A780, A781 |
| T-BTOOL-03 | a small board | its figures are asked for | size, area, counts, lengths, holes by size, finest track, and what costs extra, with the date | a cut-out; no outline; a net that goes through an area says so | unit | R107, A784, A785 |
| T-BTOOL-04 | components of which some are locked | a tool moves the rest | locked ones are where they were and are named, and so is what overlaps now | all are locked, or all stand right already: no edit, and it says so | unit | R107, R113, A782 |
| T-BTOOL-05 | a ground area on both sides, with tracks and parts in it | it is stitched | no via breaks a rule, they stand 3 mm apart, and places that were left out are counted by reason | 2 mm; vias of 1.8 mm; vias that are there already; the only way of another area: left free; the edge of the board; a net with copper on one layer: refused; 2,000 at most | unit | R108, A786, Q49 |
| T-BTOOL-06 | a track and a large pad | vias are set along the track and under the pad | on both sides of the track; in the pad with holes of 0.3 mm, 1 mm apart, and a word about solder | a bend; a round pad; a pad that has holes; the only way of another area: left free; a pad that is too small: refused | unit | R108, A787, A788 |
| T-BTOOL-07 | a routed board with doubled pieces, loose ends and useless vias | it is cleaned up | they are gone, pieces in one line are one, and every net joins what it joined before | loops and vias between two areas stay; boards with pieces laid at random; a second time nothing is found | unit | R108, A789 |
| T-BTOOL-08 | tracks with and without room beside them | they are widened to 2 mm | each as wide as the rules allow in steps of 0.05 mm, and those that stay narrower are named with their width | tracks that are wider already; between two pads; the only way of a copper area stays open | unit | R108, A790 |
| T-BTOOL-09 | nets with and without a current | they are widened for their current | to the width that the check asks for | 5 A; 25 A and no current: not judged, and it says so; no room for all of it; more than 10 mm: left out with the advice to lay an area | unit | R108, R109, A791, A793 |
| T-BTOOL-10 | a board whose names lie on pads and on one another | they are placed | each stands free beside its part, at least 1 mm high with lines of 0.15 mm, 0.15 mm from pads | the back; a turned part; at the edge of the board; upright; one that can be read already stays; one that has to make room; no name below another part; only the chosen ones; hidden and locked names stay as they are | unit | R110, A797, A921, A922, A923, A924 |
| T-BTOOL-11 | a board with 150 components | its names are placed | at least 90 % find a place within 10 s, the others stay and are named | | unit | R110, Q49 |
| T-BTOOL-12 | four motor channels with 12 components each, numbered at will | one of them is chosen | the other three are found, component by component | nets that all share; two equal resistors in parallel; of equal ones the nearest; one that tracks join with something else: left alone; one that tracks join with its group; an incomplete choice; a value that differs: named | unit | R111, D159, A798, A926 |
| T-BTOOL-13 | groups that are not alike | one of them is chosen | none is found, and the first difference is named | one component more or less; another net; other footprints; each group once; the last one in a row; a mounting hole: refused; 64 components within 10 s | unit | R111, Q49, D159, A926, A930 |
| T-BTOOL-14 | a finished channel and three bare ones | its layout is repeated | components, tracks, vias and areas lie the same way on the nets of each channel, and nothing breaks a rule | turned by 90°; on the back; around another component; a second time nothing changes; after a change of the first one; no place yet, a locked component elsewhere, beyond the edge of the board, and beside a track of another net: left out and named | unit | R111, A799, A927, A928, A929 |

## BoardChecker
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRC-21 | the worked example of the sources | the needed width is worked out | 2.49, 0.300 and 2.85 mm, to 1 % | wider for more current, for less warmth and for thinner copper; 2 % less is enough; 21 A and more than 10 mm: not judged | unit | R109, D157, A792, A793 |
| T-DRC-22 | a net with 5 A | its board is checked | one warning at its narrowest track, with the width that is needed and how many more there are; one for vias if their walls are too little | no current: none; within a pad or area of its net: none; five and six vias; vias 6 mm apart do not help one another, but between two areas they do; accepted once, it stays accepted | unit | R109, A791, A794, A795 |
| T-DRC-23 | a track over a slot in the ground of the next layer | the board is checked | a warning with the place, the width of the slot and the way around it | a way of less than 5 mm; around its own pads and vias; the end of the area with no way back; ground on the other side; no ground area at all: none; two pieces of ground; two layers with and without a class that asks for it; nets called `AGND`, `/GND` and `VSS` | unit | R109, A796 |
| T-DRC-24 | a board with 4 layers and 150 components | it is checked | within the time of today's check plus a fifth; the report names what was not judged, and no text says that something is safe | nets that run through areas only | unit | R109, R113, Q49, D157 |

## CircuitDrafter
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRAFT-11 | a circuit of two pages with names out of order | it is renumbered | R1, R2 and so on by place, page after page, with a list of old and new | in rows and in columns; a little lower is still the same row; only the ones that are named; a component with several units has one name; names without a number stay; the names in texts and simulations follow; supplies are untouched; nothing to do: no edit | unit | R112, A800, A931 |
| T-DRAFT-12 | a block with wires, labels and supplies | it is duplicated | the same connections among the copies, new names, named nets stay one net, others are new | units on several pages; the copies in the order of the old names, on one page and across several; a component with a simulation model; what is drawn for others as well: joined by names; without room: a new page; onto something that is there already: moved further, or refused if the place was given; random blocks, compared net by net | unit | R112, A801, A932, A933 |

## CircuitChecker
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-ERC-11 | two plugs of two boards | they are compared | for each pin both nets and whether they fit | in reverse; six and eight pins; a pin without a net, or on one that nobody has named; a supply that meets ground is an error; pins called A1; what counts as a plug | unit | R112, A802, A935 |

## Renderer
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-RENDER-41 | a box in a box | a section is set | nothing in front of the plane is drawn or can be picked, and what is cut is filled in the part's colour, darker | the three axes; turned round; beside the bodies; glass, lines and labels; set, changed, taken away | integration | R102, D151, A754, A755 |
| T-RENDER-42 | three bodies | one is hidden | it is not drawn, cannot be picked and does not count for the whole view, also after the scene was loaded again | all of them; a name that is not there | integration | R102, A752 |
| T-RENDER-43 | the picture of a board or page | some of its items are lit | they are drawn as before, above the rest, which is dimmed in the colour of the background | the next picture of the same board; items that are lifted; another board: nothing is lit | integration | R107 |

## FlatView
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-FLAT-08 | a board with vias and open connections | it is drawn | the hole of a via has the name of its via, and an open connection that of its net | two nets; between layers, where a cross marks the place | unit | R107 |

## Session
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SESSION-111 | two parts, an assembly and a board that follow one number | it is changed | all of them have changed in one undo step, and the answer names them | a step that breaks: document, revision and undo are as before; an old revision; a number that nothing uses: nothing is built | unit | R91, Q46, D141, S155 |
| T-SESSION-112 | a part in an assembly | a step is switched off, moved, the part is duplicated | one undo step each; a joint on a face that is gone is flagged and named; an export says that steps are off | on again: the joint works again | unit | R95, D145, A722, A724 |
| T-SESSION-113 | a sketch with a step on it | a sketch tool is used | all its edits are one undo step, and the step is built on the result | refused by the tool, also when there is nothing to do; a step that breaks later is flagged; points that come in the same step | unit | R96, D146, S156 |
| T-SESSION-114 | a body with a sketch on it | edges are taken over | lines with common corners that follow them, in one undo step | all edges of a face; the same edge twice: once; an edge that is made after the sketch: refused; let go: ordinary lines at the same place | unit | R97, A731, A732, A733 |
| T-SESSION-115 | a project | the same screw is added twice | the second time it is the first one | another length; one that the user has changed since: a new one | unit | R99, A742 |
| T-SESSION-116 | an assembly with materials | its weight is asked for | the sum, and the centre with all parts in their places; parts without a material and boards are named as not counted | hidden parts count; colours are in the scene and in STEP files | unit | R100, D150, A746, A747 |
| T-SESSION-117 | shapes of two instances | they are measured, and gaps are looked for | as the assembly stands, and nothing has changed | a shape that is gone; twice the same; a component on a board; two of the same board are not compared | unit | R101, D152, A749, A751 |
| T-SESSION-118 | an instance with three joints | its part is exchanged | a joint goes over if exactly one fitting shape lies at the same place, and the others are named | two at the same place; 0.02 mm beside it; undo brings all back | unit | R103, D153, A756 |
| T-SESSION-119 | a screw in one of four equal holes | it is repeated at all equal ones | three more, each with its joint, in one undo step | a hole of another size, or at another level: not; a hole that has one already: named | unit | R103, A757 |
| T-SESSION-120 | a flat face, a sketch, two parts | they are written as cutting file and as 3MF | the files are there, under the rules of every export | a round face; an open outline; a file that exists; a path outside of the project | unit | R105, D155, S161 |
| T-SESSION-121 | a DXF file and a sketch | it is inserted | its curves are in the sketch in one undo step, with their size and what was left out | too many curves; a broken file; for an agent a file outside of the project; nothing moves when the sketch is solved; in a script | unit | R105, A768, A770, A899 |
| T-SESSION-123 | a board with components | a case is suggested and made | the suggestion changes nothing; the case, its lid and an assembly with the board come in one undo step | names that are taken; an old revision; refused: nothing is left behind | unit | R106, D156, A777 |
| T-SESSION-124 | a board | a board tool is used | one undo step, and the answer says what was done, left out and not judged | an old revision; a board that the router works on; nothing to do: no undo step | unit | R107, R113, D146, S162 |

## AgentTools
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-TOOLS-101 | a project | `edit_numbers` adds, changes, renames and deletes | the answer names parts and steps that have changed, and `get_model` shows numbers and formulas | an old revision; a mistake in a formula, with its place | unit | R91, R113, D147 |
| T-TOOLS-102 | a part | planes, ends, uneven chamfers and diameters come in `add_feature`, `edit_feature` and `edit_sketch` | they are made as asked, and the tool's text has an example for each | a word that is not known: refused with those that are; an offset of 0 and other values that hold anyway: accepted | unit | R92, R93, R113 |
| T-TOOLS-103 | a part | bodies are moved and split, steps are repeated together | as asked, and the answer names the new bodies | a list with one step; what cannot be repeated or moved: refused with its place | unit | R94, R113, A836, A838 |
| T-TOOLS-104 | a part | `edit_feature` switches a step off or moves it, `make_part` copies the part | the answer names what is off because of it, and the new part | | unit | R95, R113 |
| T-TOOLS-105 | a sketch | `use_sketch_tool` is called with each kind | the answer names the new lines and points | a tool that is refused says why | unit | R96, R113 |
| T-TOOLS-106 | a sketch on a body | edges are taken over by their references | as asked, and those that cannot be are named | an old reference | unit | R97, R113 |
| T-TOOLS-107 | a part | text and a thread are added | as asked, and the answer says that threads take time | | unit | R98, R113 |
| T-TOOLS-108 | a project | `make_part` is asked for a screw, and `add_feature` for a hole by screw size | the part is there, or named if it was there before; the hole has the numbers of the table | a size that is not in the table: refused with those that are | unit | R99, R113, A738 |
| T-TOOLS-109 | a part | `set_look` gives it a colour and a material | pictures show the colour, and `measure` tells the weight | a material by name from the list, or by its density | unit | R100, R113, A745 |
| T-TOOLS-110 | an assembly | `measure` and `check_interference` with a gap are called | numbers in millimetres with four decimals, with both points | a reference that is gone | unit | R101, R113, A803 |
| T-TOOLS-111 | an assembly | `render_view` hides parts, shows only some, or cuts | the picture shows it, and the window is as before | a part that is not there: refused; a cut that shows nothing: said | contract | R102, R113 |
| T-TOOLS-112 | an assembly | `edit_assembly` exchanges and repeats | the answer names joints that went over and those that did not | | unit | R103, R113 |
| T-TOOLS-113 | a drawing | `edit_drawing` sets lines, callouts and tolerances | as asked, and `get_drawing` tells their texts | an edge that is no hole; a fit that is not known: refused with those that are | unit | R104, R113 |
| T-TOOLS-114 | a drawing | `edit_drawing` adds notes, marks, part numbers and the list | as asked, and `get_drawing` tells them | | unit | R104, R113 |
| T-TOOLS-115 | a part | `export_file` writes `.3mf` and a cutting file, and a DXF file goes into a sketch | the files are there, and the answer tells their size | an ending that does not fit; a file outside of the project; a drawing that is too large for one answer | unit | R105, R113, A936 |
| T-TOOLS-116 | a board | `make_part` makes a case with the suggested values and with own ones | the answer names the parts, screws, openings and what was not done | | unit | R106, R113 |
| T-TOOLS-117 | a board | `use_board_tool` arranges components, and `get_board` tells the figures | places, what overlaps, what was locked; counts, lengths and what costs extra | a component that is not there; several calls in a script: one undo step | unit | R107, R113 |
| T-TOOLS-118 | a board | it stitches, cleans up and widens | counts, and what was left out by reason, at most 50 of a kind | an old revision | unit | R108, R113 |
| T-TOOLS-119 | a board | `edit_board` sets currents, and `get_problems` tells the new warnings | each with the width that is there and the one that is needed; the answer says what was not judged | widened without a width; an empty current; 101 A and 9 K: refused | unit | R109, R113, A793 |
| T-TOOLS-120 | a board | it places names | how many found a place, and which did not | | unit | R110, R113 |
| T-TOOLS-121 | a board | it looks for equal channels and repeats one | the groups with their pairs; then what was laid and left out | no components given; components with another list; a second time nothing changes | unit | R111, R113 |
| T-TOOLS-122 | circuits | `edit_circuit` renumbers and duplicates, `check_cable` compares two plugs | old and new names; a table of pins | plugs of the same board; a component that is no plug: compared, and said | unit | R112, R113, A935 |

## AppShell
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SHELL-61 | the app without its window | it is asked to measure, and for each tool that is there | the session's answer comes back, and its errors with their kind | a request with a field that is missing | integration | R101, R113 |
| T-SHELL-62 | the window for files | a DXF file is chosen, or the window is closed | its size and curves are told; nothing happens | a file that cannot be read; one that nobody has picked | integration | R105 |

## PanelsUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-PANEL-61 | a project with numbers | the list is used | adding, changing, renaming and deleting in place, each with its result | an empty list says what numbers are for; what is refused is shown at its line; a double click deletes one | unit | R91 |
| T-PANEL-62 | a number field of a step | something is typed that begins with `=` | the result stands beside it, a mistake below it, and Enter saves the formula; the cases of T-FORMULA-01 give the same results | a plain number ends the formula; Escape brings the old one back; names are offered while typing | unit | R91, A703, A706 |
| T-PANEL-64 | the forms for planes, extrusions, chamfers and shells | they are filled in | the request has what was chosen, and fields that do not count are not shown | a face picked in the view; from "distance" to "up to a face" and back; formulas; what was refused stands at its field | unit | R92, R93, A835 |
| T-PANEL-65 | the forms for repeating, moving and splitting | they are filled in | the request has what was chosen | several steps picked in the list; a second direction added and taken away; every motion, with and without copies; the only body is chosen already; what was refused stands at its field | unit | R94, A837, A838 |
| T-PANEL-66 | the menu of a step and of a part | off, on, up, down and duplicate are chosen | the request goes out; steps that are off are grey and say because of what | a step that cannot move further | unit | R95 |
| T-PANEL-67 | the forms for text and threads | they are filled in | the request has what was chosen; usual play for printing is offered | an empty text cannot be saved | unit | R98, A737 |
| T-PANEL-68 | the form of a hole | a screw, a fit and a head are chosen | the numbers of the table are in the fields, and the step stays an ordinary hole | a number is changed: "Own size"; an old hole of 3.4 mm shows M3, medium | unit | R99, A739 |
| T-PANEL-69 | "Standard part" | kind, size and length are chosen | the part is added and selected | sizes that a kind does not have are not offered; usual lengths, and an own one | unit | R99, A741 |
| T-PANEL-70 | a part and an assembly | a colour and a material are chosen | the weight and the centre are shown, or which parts have no material | a material of one's own; taken away | unit | R100, D150, A746 |
| T-PANEL-71 | two selected shapes | the selection is shown | their distance, the distance of axes, and the angle, each with its name | three shapes: none of it; "closer than" lists pairs, and a click shows them | unit | R101, A749, A750 |
| T-PANEL-72 | an instance | it is exchanged and repeated | joints that did not go over are listed and lead to their place; more of it stand at all equal places, or only at those that were picked | the same part is not offered; nothing picked, or on another part: said; what is selected already is taken | unit | R103, A882, A884 |
| T-PANEL-74 | the export of a part | a cutting file and 3MF are chosen | the request has the face, or the parts | no flat face is selected: it says what to select | unit | R105 |
| T-PANEL-75 | "Case for a board" | the form is opened and saved | it begins with the suggested values, openings can be ticked, and the case is shown | another gap; what was not done is listed | unit | R106, A776 |

## SketchUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SKETCHUI-21 | a rule with a number | a formula is typed | it is saved, and the sketch shows the result with a sign for the formula | a mistake is shown at the field | unit | R91 |
| T-SKETCHUI-22 | the tools of the sketch | each is used by mouse | it shows what it will do, and the click sends one request | a number typed in its box; a click that sticks to a point, a middle or a line; Escape; a refusal is shown beside the tool | unit | R96, A846, A848, A850 |
| T-SKETCHUI-23 | a sketch on a body | "Take edges" is used | the edges are lines of their own colour that cannot be dragged | a face takes all its edges; "Let go" | unit | R97, A732, A733 |
| T-SKETCHUI-24 | a DXF file | it is chosen for the sketch | size, unit and what is left out are shown before it is inserted at the click | another unit changes the size; the place that the file has; a double click; a refusal | unit | R105, A769, A900 |
| T-SKETCHUI-25 | a circle and an arc | they get a dimension | a diameter for the circle and a radius for the arc, and each can be changed into the other | | unit | R93, A716 |

## ViewportUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-VIEW-41 | an assembly | H, Shift+H and I are pressed, and the eye in the tree | the viewport gets the hidden bodies, and the tree shows them | another assembly and back: still hidden; typing an H in a field hides nothing | unit | R102, A752, A753 |
| T-VIEW-42 | "Section" | axis, slider and direction are changed | the viewport gets the plane | off again; after a change of the model it is still there | unit | R102, A754 |

## DrawingUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRAWUI-11 | a view, a dimension and an edge of a hole | lines, a tolerance and a callout are set | the requests have what was chosen, and the sheet shows what the session answers | a new isometric view has no hidden lines, nor one that is turned; views that come from another one; fits are offered by name; inches and degrees; a value that is refused; the general tolerance offers two texts; arcs, and edges that are still on their way | unit | R104, A758, A762, A889 |
| T-DRAWUI-12 | a sheet | notes, marks, part numbers and the list are added | they can be typed, dragged and deleted | a note of ten lines; a mark right on its edge; a number that was dragged; a change by someone else | unit | R104, A763, A765, A891, A892, A895 |

## BoardUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-BOARDUI-41 | several selected components | they are aligned, spread, set in a grid and on a circle | one request each, and what was left out stands there until it is closed and leads to its place | one component: the menu says how many are needed | unit | R107 |
| T-BOARDUI-42 | "Measure" | two places are clicked | the distance, and how far across and up; clicks catch pads, vias, ends and corners | with Shift nothing is caught; Escape; nothing is saved | unit | R107, A783 |
| T-BOARDUI-43 | a net | it is selected | all of it lights up, the rest is dimmed, its length and vias are told | Escape; the board's figures beside its rules | unit | R107, A785 |
| T-BOARDUI-44 | a net, a track and a pad | stitching, clean-up, widening and vias under the pad are chosen | one request each, with what was left out | | unit | R108 |
| T-BOARDUI-45 | the rules of a board | a current, how much warmer and a wish for ground are typed | they are saved, warnings show the width that is there and the one that is needed, and the list names what nobody has checked | an empty field takes the current away; four layers: nothing to wish; tracks are widened for the current | unit | R109 |
| T-BOARDUI-46 | the print of a board | "Move names to free places" is chosen | those without a place are listed, and each entry leads to its part | only for selected components; nothing to do | unit | R110, A925 |
| T-BOARDUI-47 | a selected group | "Repeat layout for equal groups" is chosen | the groups that were found, with a tick each; those that differ with the reason | another component stays; a group without a place to go by; what was not selected; nothing selected; the question fails | unit | R111, A930 |
| T-BOARDUI-48 | a component and a net | "Show in the circuit" is chosen | the circuit opens at them and they are selected | on another page; beside the board in a second pane; a part that is only on the board: not offered | unit | R112, A934 |

## CircuitUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-CIRCUITUI-31 | a circuit | it is renumbered, and a block duplicated | old and new names are shown first; the copies hang at the pointer until the click | only the selected ones; nothing to do is said; another copy after each click; turned; a place that is taken; refused; while the board is routed | unit | R112, A800, A931, A933 |
| T-CIRCUITUI-32 | a component, a net and two plugs | "Show on the board" and "Compare plugs" are chosen | the board opens at them; a table of pins, with those that do not fit first | no board; several boards; what does not belong on the board; a net that nothing on the board belongs to: said; the plug of another board; in reverse; no plugs | unit | R112, A802, A934, A935 |

## Cross-component
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SEAM-111 | a box and its lid that follow the number `wall`, with the real kernel | it goes from 2 to 3 | both have the volumes that belong to 3, and undo brings both back | a value that leaves no room inside: refused, and both are as before | integration | R91, D141 |
| T-SEAM-112 | a lid whose sketch took over the edges of a box, with the real kernel | the box gets 10 mm longer | so does the lid | the edge gets a round corner: the sketch is flagged and names it | integration | R97, A733 |
| T-SEAM-113 | an assembly of two parts, with the real kernel | two faces are measured, and gaps are looked for | the distances by construction | after one part was moved | integration | R101, Q47 |
| T-SEAM-114 | the viewport in a browser | a body is hidden and the view is cut | the picture changes there and nowhere else, and a click goes through to what lies behind | | integration | R102, S24 |
| T-SEAM-116 | a board of 50 × 30 mm with a plug, with the real kernel | its case is made | all bodies are valid, and nothing shares space with the board or its components | the volume worked out by hand; other values for seven of its numbers; screws in the holes and cables in the openings; an opening that is too narrow is noticed; an L-shaped and a round board | integration | R106, D156, S157 |
| T-SEAM-117 | a plate with four counterbored holes, with the real kernel | a drawing with callout, tolerance and hidden lines is worked out | the callout has the numbers of the hole step | the step is edited; it gets a thread: marked | integration | R104, A760, A888 |
| T-E2E-61 | an agent at `cad-mcp` | it makes a part that follows two numbers, changes one, and undoes it | the size of the part follows, and the project on the disk too | | e2e | R91, R113 |
| T-E2E-62 | an agent and a plate with a slot and holes | it writes a cutting file and reads it into a new sketch | the extruded sketch has the volume of the plate | | e2e | R105, R113 |
| T-E2E-63 | an agent and a board with a plug and holes | it makes a case, checks it for collisions and writes a 3MF file | none is found, and the file has the case and the lid | | e2e | R106, R113 |
