# allsmith: test specification, more 3D shapes for parts

Companion to [part-shapes.md](part-shapes.md). One row per rule. The numbers leave room for those of other sessions. Probes are inputs that share the expected result; one parametrized test covers them. All tests of the earlier designs keep passing.

"The switch" is a STEP file that the tests make with allsmith's own kernel: a block of 14 x 14 x 11.6 mm with two pins below that fit the holes of a footprint, and a third one that tells its sides apart. Places are compared to within 0.01 mm and 0.01°. Tests marked "needs KiCad" use its folder of 3D shapes or its command line. Nothing from KiCad or from any other library is copied into the repository.

## ElectronicsModel
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-ELEC-35 | a footprint with two shapes | one is placed anew, one removed | only that shape has changed, in one step that undo takes back | refused, naming the field, and nothing changes: a shape that is not there; a scale of 0; an offset that is no length; an eleventh shape; a footprint that has eleven: kept | unit | R81, A562, A563, A642, D7 |
| T-ELEC-36 | projects whose shapes come from KiCad, from a file, and from a similar footprint | saved and read | equal; the first is byte for byte as before this design | source and licence of 500 characters: kept; of 501: refused; a word for the origin that nobody knows: refused, naming the field | unit | R81, R83, A580 |
| T-ELEC-37 | a footprint with a shape from a file and one of KiCad's | source and licence are corrected | only those of that shape have changed | refused, naming the field, and nothing changes: KiCad's own shape; one that is not there; a text of 501 characters | unit | R81, A580, A656 |

## ShapePlacer
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SEAT-01 | the switch, turned and shifted, and its footprint | places are asked for | in the first one the pins stand in their holes and the block lies on the board | all 24 turns; with a peg that is a little wider than its hole | unit | R82, A564 |
| T-SEAT-02 | every 50th of KiCad's footprints that has one shape, which was turned and shifted | places are asked for | the first place is right for at least 80 %, one of the six for at least 92 %; each within 0.2 s | needs KiCad | integration | R82, F127, A564 |
| T-SEAT-03 | a shape that brings its place along | places are asked for | that place is the first if the shape stands on the board and over the pads with it; otherwise it is not among them | an offset in inches, as KiCad 4 wrote it and one service still does; one that hangs 5 mm above the board | unit | R82, R87 |
| T-SEAT-04 | shapes without pins for holes | places are asked for | feet lie on their pads, the outline on the drawn one, and nothing reaches into the board | a chip with feet on two and on four sides; two pads; a round body; a socket that belongs below the board, which is 1.6 mm or 1 mm thick; a module with holes of its own, as well as with pins in them | unit | R82, A653, A654 |
| T-SEAT-05 | shapes and footprints that say little | places are asked for | at least one place and no panic, within 0.2 s | no triangles; a flat sheet; 200,000 triangles; a footprint without pads, without an outline, without both; a shape a thousand times too large | unit | Q41, Q43 |
| T-SEAT-06 | a part that is far larger than what its footprint draws | places are asked for | in the first one its middle stands over that of the pads, and it lies on the board | pads with holes; pads without | unit | R82, A646 |
| T-SEAT-07 | a shape at its place on a footprint | it is turned by a quarter about an axis of the footprint | it has turned against the clock, and stands with its pins in the holes or its lowest faces on the board | four times about each axis: the first place again; each side up | unit | R82, A565, A651 |

## StandIn
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-BODY-01 | a footprint with a drawn body | its body is asked for | a block with that outline, its area right to 1 %, pins in the holes and feet on the pads, all in the colours of its kind | lines and arcs; a notch; lines in any order and direction; sides that end on each other; leads longer than the body: not part of it; several closed outlines: the largest; several equal ones in a row: around all; no closed one: the courtyard; none: the pads; a chip: a dot in the corner of pad 1 or A1, also on the back; one corner cut off at 45°: whole, with the dot in it; the same without a dot, two such corners, another angle: as drawn | unit | R84, A571, A574, A621, A622, A625, A626, A628 |
| T-BODY-02 | the same footprint with a height | its body is asked for | it is as high as that, and not called usual | 0.1 mm: a body; 0.09 mm: nothing; 0: nothing, as before | unit | R84, A572, A573 |
| T-BODY-03 | footprints of kinds that have no body | their body is asked for | nothing | a test point; an antenna; a logo; a net tie; a fiducial; any of them that names a 3D shape: a body | unit | A573, A623 |
| T-BODY-04 | footprints without a height | their body is asked for | the usual height of the kind, and it says so | a library and direction from the table; a direction that is not in it: that of its group; a part of one's own: 1 mm, and it says that nothing is known | unit | A572, A624 |
| T-BODY-05 | outlines that make no sense | their body is asked for | the rectangle around them, or nothing, within 0.1 s and without a panic | one that crosses itself; 100,000 lines; no area; a gap of 0.02 mm: closed; one of 1 mm: not closed | unit | Q43, A571, A621 |
| T-BODY-06 | the 7,337 footprints of the shipped library whose shape KiCad does not have | their bodies are asked for | at least 95 % of those that need one get a body with the drawn outline, all together within 10 s | needs the shipped library; the test counts all footprints that name a 3D shape, of which 97.5 % is as much | integration | R84, Q42, F128 |

## BoardSolid
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SOLID-11 | a board with a component without a shape | its bodies are asked for | a simple body, with the reason and whether its height is known; the kernel is asked for one block, and pins and feet are only in the picture | on the back; a shape that is still loading; one that cannot be read; a component without a place: none; the interference check lists it as it lists a box | unit | R84, D134, A571, A627 |
| T-SOLID-12 | a chip that names a shape of KiCad, and has one that somebody chose | its bodies are asked for | the chosen one is seen at its place, and the component counts as one with a 3D shape | KiCad does not have the other one: only the chosen one is seen; KiCad has it: both; the chosen one is gone: a simple body with that reason; a file that was read beforehand: not read again | unit | R81, A641 |

## KicadFormat
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-KICAD-31 | a footprint with a shape of KiCad that the project has a copy of | written | it names the shape in KiCad's folder with its place, and nothing is listed as left out | in a board; as a part of the own library; without a copy: the same; several shapes | unit | R85, F130 |
| T-KICAD-32 | a footprint with a shape from a file | written | the file is given out to lie beside it, and the footprint names it there | for a project: `${KIPRJMOD}` and `<name>.3dshapes`; for the own library: the whole path; two files with one name: two names; the same file twice: once; a name that Windows does not allow; a similar shape: named in KiCad's folder, and no file; source and licence: written, and read again | unit | R85, A583, A584, A658 |
| T-KICAD-33 | part files of KiCad 5 to 7 | read | the same parts as KiCad 10 makes of them, and what allsmith has no place for is listed | `(module`; pads, holes, lines, arcs, texts and courtyards of each version; an offset in inches; symbols with several units and with a parent; a `.lib` file: refused with the reason; a project of KiCad 7: refused as before; expected results come from KiCad's own `fp upgrade` and `sym upgrade` | unit | D136, A577 |
| T-KICAD-34 | footprints that name shapes outside of KiCad's folder | read | each name is given out with its place and the line it stands in | `${KIPRJMOD}`; relative; the package manager's folder; a variable of its own; embedded; absolute; hidden ones: listed as before | unit | R86, R89 |
| T-KICAD-35 | KiCad files with embedded files | read | each shape is what was put in | the checksums of KiCad 9 and 10, right and wrong; in a board and in a footprint; listed, and the rest still arrives: text that is not packed, one that unpacks to more than 200 MB, a type that is no shape | unit | R89, Q43 |

## PartLibrary
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-LIB-25 | a folder of KiCad without the shape that a footprint names, but with others | its shapes are asked for | the one that differs only in the pad below or its vias, the nearest size first, marked as similar | another body or number of pins: none; one with a wrong mark for pin 1: none; no KiCad: none | unit | R83, D133, A567, A569 |
| T-LIB-26 | a footprint and others with the same pads | similar ones are asked for | at most 10 that have a shape, those of its kind first, each with the turn that brings the pads onto each other | a quarter turn; a pad off by 0.1 mm along the row: not among them; one of the user's own and one that an agent has defined; pad numbers in the other direction: not among them | unit | R83, A568 |
| T-LIB-27 | the shipped library and an installed KiCad | started, searched, and asked for similar ones | each answer for similar ones within 0.2 s; start and search as fast as before | needs KiCad; a footprint with 2 pads, which has the most candidates; one with 1,000 | integration | Q41, Q42 |
| T-LIB-28 | a footprint with a shape from a file | added to the own library, and read again | footprint, shape and place are the same, and the shape lies in `Own.3dshapes` | the library was moved; an existing part: FILE_EXISTS, or replaced when asked; the disk fails after the first file: nothing stays; two shapes; replaced by another shape of the same name; a component whose footprint has one, in another project; a copy that is gone: refused | unit | R85, D135, A584, A658, A660, A661, A662 |
| T-LIB-29 | libraries in the folder of the own library, laid out like those of five sources | searched | their symbols and footprints are found, and each footprint has the shape of its library | in folders up to four deep, and not in the fifth; the last two parts of a name; the name of the file alone; two files with that name: none; a link that leads out of the folder: none; more than 5,000 files: listed | unit | R86, Q43, A575, A576 |

## PartArchive
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-PARTZIP-01 | ZIP files made like those of the services | opened | symbols, footprints and shapes, the service, and the licence that lies in it | SnapMagic: all in the first folder; Ultra Librarian: folders for each version of KiCad, the newest counts; SamacSys: folders for each program; any other ZIP file with such files | unit | R87, A579, A580 |
| T-PARTZIP-02 | ZIP files that mean harm | opened | refused with the reason, or without the bad entry; never more than 500 MB of memory for what is in it | 2,001 entries; a file that unpacks to more than it says; many small ones to more than 500 MB; `..` and absolute names; a password; cut off in the middle; two entries with one name; a ZIP file inside: passed over | unit | Q43, A578 |
| T-PARTZIP-03 | a ZIP file without anything for allsmith | opened | refused, and the reason says what was looked for | empty; pictures only; a STEP file alone: opened, with only a shape | unit | R87 |

## Session
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SESSION-95 | a board with three components of one footprint | the switch is added to it | all three show it at the proposed place; one revision, one undo step, one copy in the project, and the answer names the other places | undo and redo; a second shape beside the first; KiCad's shape is not there: only the switch; the same file for another footprint: no second copy; the footprint is added from the library again: the one with the switch; something else is changed while the file is read | unit | R81, R82, A562, A563, A641, A647, A650 |
| T-SESSION-96 | the same board | a shape is added that cannot be used | refused with the reason; project, revision, undo steps and the folder of the project are as before | surfaces only; not a STEP file; over 200 MB; the kernel crashes; it takes over 30 s; a path outside the project from an agent; a revision that is out of date; a footprint that is gone, or has ten shapes; a licence of 501 characters; the change cannot be saved | unit | R81, Q43, A561, D20 |
| T-SESSION-125 | a shape on a footprint with three components | it goes to its next place, or is turned about an axis | all three show it at the expected place, in one undo step, and the answer names the other places; the file is not read again | after the last place: the first; from numbers that were typed: the best; four quarters; a shape of KiCad; a scale: kept; leaves everything as it was: a shape that is not there or cannot be read, a footprint that is gone, a revision that is out of date, a kernel that does not start | unit | R81, R82, A564, A565, A651, A652, D20 |
| T-SESSION-97 | a library in which a footprint has no shape of its own | the footprint is added to a project | with the similar shape that differs only below, its copy, and where it comes from; others get none | one with a height: none; its own is there: that one; a change that is refused: no copy stays; the library says beforehand what a footprint gets, also that nothing stands on the board for it | unit | R83, A566, A567, A663 |
| T-SESSION-98 | a board with components without shapes | the list is asked for, and similar shapes are used for all | by footprint: components, reason, similar ones; then one undo step for all that differ only below | those that need no body are not in it; one that is chosen from the others; a height that is 0.3 mm off: only by choice; a shape that cannot be read: nothing stays | unit | R83, R88, A566, A567, A665 |
| T-SESSION-99 | ZIP files with a part | imported | symbols, footprints and shapes in one undo step, with source, licence and the mark that they may not be passed on | two footprints and one shape: both have it; no shape in it; a shape that is broken: listed, the rest arrives; only a shape: refused, and the message says how to add it | unit | R87, A579, A580 |
| T-SESSION-100 | a KiCad project with shapes of its own | opened | footprints have them, with copies in the project | beside the project; embedded; from the package manager; the same one 50 times: one copy; an absolute path, a variable of its own, more than 500 MB: listed as before | unit | R89, A585 |
| T-SESSION-101 | a project with shapes from files | saved for KiCad | they lie in `<name>.3dshapes`, and none is listed as left out | a second save in the same place; a circuit without a board: they lie there too, because its library names them; a project without shapes from files: no such folder; a copy that is gone: listed | unit | R85, A583, A659, A662 |
| T-SESSION-102 | an assembly in which a housing cuts into a component with a similar shape | interference is checked | the overlap is reported, and the component is listed as one whose height is not certain | no overlap: listed as well; after a height is entered: not listed, unless it is another one | unit | D47, A570, A664 |

## AgentTools
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-TOOLS-85 | any host | add_shape with a file of the project | the new revision, the place, the other places and the components that show it | without a revision, with an unknown field, without a file: INVALID_ARGS | unit | R90 |
| T-TOOLS-86 | a footprint with shapes | edit_electronic_part places, describes or removes them | as T-ELEC-35 and T-ELEC-37, and get_library_item shows what is left | numbers and texts that are not named: kept; the project's copies: never shown; one named as if it were a file: refused | unit | R90, A582 |
| T-TOOLS-123 | a footprint with a shape from a file | turn_shape | as T-SESSION-125, and the reply lists the components that show it | no number: the last shape; refused: a footprint without a shape; a number that is not there; another axis than x, y and z; an unknown field | unit | R82, R90, A657 |
| T-TOOLS-87 | a project with components without shapes | find_shapes, then add_shape with a similar one | what is missing and why, and similar ones; then the similar shape is used | one footprint, with heights; a whole board; at most 100 at once, and how many more there are | unit | R88, R90, A582, A668 |
| T-TOOLS-88 | a ZIP file in the project's folder | import_kicad | as T-SESSION-99, with the names of the parts | outside of the project: PATH_OUTSIDE_PROJECT | unit | R87, R90 |
| T-TOOLS-89 | a component with a part number | find_shapes | also the pages where its shape may be found, each with a word on whether a program may fetch there | no part number: the value | unit | R88, R90, A582 |

## AppShell
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SHELL-51 | the window asks for a page | it is opened | one of the fixed `https` addresses with the text encoded in it, and only then | refused: a service that is not in the list, more than 100 characters, control characters; kept as text: `&`, `#`, `%`, quotes, `../`, letters outside of ASCII; no browser: the address to copy; an agent has no way to ask | unit | R88, Q44, A581 |
| T-SHELL-52 | an open project | the window adds a shape | Session does it as the user, and errors arrive typed | the user closes the dialog without a choice: nothing happens; no project is open: nobody is asked for a file | integration | R81 |
| T-SHELL-63 | a footprint with a shape | the window asks for its next place, or turns it | Session does it as the user, in one step, and refusals arrive typed | | integration | R82 |

## LibraryUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-LIBRARYUI-07 | the details of a footprint | they are shown, and a file is chosen | they say where each shape comes from; then the new one, or the reason at the button | KiCad's; from a file, with source and licence as text; none; several; at a component on a board in 3D and in an assembly, with a simple body, with its real shape, and while that is loading; while a file is read: the button waits and the rest does not; refused after the user has gone on: a note; the project was closed: none | unit | R81, A562, A580, A647, A648, A655 |
| T-LIBRARYUI-08 | the shapes of a footprint | "Next place", a button to turn, a field or "Remove" is used | the matching command, one for each click; what is refused is shown at its button or field | the last place: the first again; quick clicks: one after the other; numbers typed right after each other: both count; a double click on "Remove": one shape; another shape has the number by then: nothing is sent; KiCad's: its buttons are in the fold, and nothing asks for a source; at a component on a board in 3D; refused after the user has gone on: a note | unit | R82, A564, A565, A655, A656 |
| T-LIBRARYUI-09 | a footprint with similar ones | "Similar shapes…" is opened and one chosen | their names, those of the same kind first, with heights as they become known; the matching command | none: it says so; one that stands in by itself: whose it is; the preview in the search says which shape a footprint would get | unit | R83, A568 |
| T-LIBRARYUI-10 | a component with a part number, and a ZIP file | "Find online…" and "Import" are used | the text can be changed before a page opens; after the import the names of the parts, what was left out, and the mark that a shape may not be passed on | no part number: the value; an empty text: the buttons rest | unit | R87, R88, A580, A581 |

## BoardUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-BOARDUI-25 | a board in 3D with components without a shape of their own | the list is opened | by footprint, with reason, height and the buttons for a file and a similar shape; "Use similar shapes" sends one command for all that differ only below | nothing to use: no such button; a component is clicked: selected, as before | unit | R88, D133 |
| T-BOARDUI-26 | a component with a simple body in a board in 3D | its details are shown | they say that allsmith has made the body up and why, and its height as "about 8.5 mm, usual for this kind", with the field for the real one | a height that was entered: only that | unit | R84, D134, A572 |

## Cross-component
| ID | Seam / flow | Given | When | Then | Level | Covers |
|---|---|---|---|---|---|---|
| T-SEAM-97 | S151, S51 | the real kernel, and the switch as a file | it is added to a footprint | read, placed and seen on the board, its pins in the holes | integration | R81, R82 |
| T-SEAM-98 | S152 | a ZIP file like one of a service, with files that KiCad 6 has written | it is imported | the same symbol, footprint and place as when each file is added by hand | integration | R87, D136 |
| T-SEAM-99 | S43 | the shipped library and an installed KiCad (needs KiCad) | chips that KiCad has no shape for are added, among them two of the racing drone | each has one, with pin 1 where the footprint has it | integration | R83, F125 |
| T-SEAM-100 | S45 | a project with KiCad's shapes and shapes from files, saved for KiCad (needs KiCad) | KiCad's own command line writes the board as a STEP file | it finds every shape, and each stands where allsmith shows it | integration | R85, A583 |
| T-E2E-55 | the real window in the real app | a board in 3D with a component without a shape | an agent adds a STEP file to it, the user turns it, all is undone, and the user presses "Choose a file…" | the shape is on the board within a second after it was read, and is seen turned, then all is as before; the button waits for the file that the user chooses; the console shows no error | e2e | R81, Q41, A648 |
| T-E2E-56 | headless agent | a project with a board, and a STEP file in its folder | it adds the file to a footprint, turns it, and asks for a picture | the pictures show the shape, each time another way, and the next agent sees it again, even without the file | e2e | R90 |

## Coverage

Which tests cover which requirement, without the `T-` in front.

| | Documents | Boards | Library | Session | Agent | Desktop | Cross-component |
|---|---|---|---|---|---|---|---|
| R81 | ELEC-35, 36, 37 |  |  | SESSION-95, 96, 125 |  | SHELL-52, LIBRARYUI-07 | SEAM-97, E2E-55 |
| R82 |  | SEAT-01, 02, 03, 04, 06, 07 |  | SESSION-95, 125 | TOOLS-123 | SHELL-63, LIBRARYUI-08 | SEAM-97 |
| R83 | ELEC-36 |  | LIB-25, 26 | SESSION-97, 98, 102 |  | LIBRARYUI-09 | SEAM-99 |
| R84 |  | BODY-01, 02, 06, SOLID-11 |  |  |  | BOARDUI-26 |  |
| R85 |  |  | KICAD-31, 32, LIB-28 | SESSION-101 |  |  | SEAM-100 |
| R86 |  |  | KICAD-34, LIB-29 |  |  |  |  |
| R87 |  | SEAT-03 | PARTZIP-01, 03 | SESSION-99 | TOOLS-88 | LIBRARYUI-10 | SEAM-98 |
| R88 |  |  |  | SESSION-98 | TOOLS-87, 89 | SHELL-51, LIBRARYUI-10, BOARDUI-25 |  |
| R89 |  |  | KICAD-34, 35 | SESSION-100 |  |  |  |
| R90 |  |  |  |  | TOOLS-85, 86, 87, 88, 89, 123 |  | E2E-56 |
| Q41 |  | SEAT-05 | LIB-27 |  |  |  | E2E-55 |
| Q42 |  | BODY-06 | LIB-27 |  |  |  |  |
| Q43 |  | SEAT-05, BODY-05 | KICAD-35, LIB-29, PARTZIP-02 | SESSION-96 |  |  |  |
| Q44 |  |  |  |  |  | SHELL-51 |  |

BODY-03 and BODY-04 stand for kinds without a body and for usual heights (A572, A573), SESSION-102 for heights that are not certain (D47), KICAD-33 for older part files (D136). Whether simple bodies look right is also for the owner to say, after B94.
