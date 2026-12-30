# allsmith release 1: test specification

Design: [cad-foundation.md](cad-foundation.md) · 174 rows (95 unit, 69 integration, 2 contract, 8 e2e)

## DocModel
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DOC-01 | a serialized project | parsed and serialized again | equal document, byte-identical JSON | empty; every feature kind; unicode names | unit | R9, D19 |
| T-DOC-02 | a project from a newer or older version | parsed | newer: UNSUPPORTED_SCHEMA_VERSION; older: upgraded | | unit | R9, A24 |
| T-DOC-03 | malformed content | parsed | CORRUPT_FILE naming the file | bad JSON; missing id; duplicate id; reference to a later feature | unit | R9, Q5 |
| T-DOC-04 | a value out of range | validated | INVALID_ARGS naming the field | NaN; infinity; 0; negative; above 1e6; pattern count 0 and 1001; one sketch entity or constraint too many | unit | R2, A14, A102 |
| T-DOC-05 | a command naming a missing id | validated | NOT_FOUND | feature; sketch entity; plane | unit | R2, R11 |
| T-DOC-06 | a project displaying inches | a value is entered | stored in mm, shown in inches | | unit | R1, A6 |
| T-DOC-07 | a view with others projected from it | moved, or given another kind | the others keep their distance to it, sections stay | chains; only the part of the move that counts; too far for a view that follows | unit | R7, D30, A73 |
| T-DOC-08 | files from two versions of a project | read together | a project with every document that is there, the listed ones first | added, changed and deleted on either side; files of one version | unit | R9, D28, A111 |
| T-DOC-27 | a project with parts | some are left out of the STL files, and put back | only the ticks of these parts change; the file of a part mentions it only while it is left out | a file from before B86; several at once; the same part twice; no part; one that does not exist | unit | R8, D126, A555 |

## SketchSolver
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SKETCH-01 | a dimensioned rectangle | solved | all constraints hold within 1e-6 mm | | unit | R1 |
| T-SKETCH-02 | an under-constrained sketch | solved | solves and lists free entities | group too large to analyse | unit | R1, A11, A105 |
| T-SKETCH-03 | contradicting constraints | solved | SKETCH_CONFLICT with their ids | two lengths on one line; horizontal plus vertical; right angle with three lengths; long chain | unit | R1, D23, A104 |
| T-SKETCH-04 | one constraint type, perturbed start | solved | satisfied | coincident; horizontal; vertical; parallel; perpendicular; tangent; equal; distance; radius; angle; midpoint; symmetric; fixed; only the other side fits | unit | R1, A11, A103 |
| T-SKETCH-05 | degenerate input | solved | solution or error within 1 s, no panic | zero-length line; concentric circles; empty | unit | R1, Q3 |
| T-SKETCH-06 | points the user dropped | solved | they stay, or end as near to the drop as the constraints allow; the same input gives the same result | only one direction can be reached; fixed point; radius | unit | R1, A67 |

## AssemblySolver
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-JOINT-01 | two instances and a joint | solved | frames align as the joint type and value require | rigid; revolute; slider; cylindrical; planar; each pair of opposite faces | unit | R5, D16 |
| T-JOINT-02 | a joint closing a loop | solved | JOINT_CYCLE listing the joints | self-joint; three-part ring; second joint on a pair | unit | R5, A8 |
| T-JOINT-03 | a chain from a grounded part | a parent joint value changes | children follow | large angle, no limit | unit | R5, A17 |
| T-JOINT-04 | a joint with a lost reference | solved | joint flagged, part stays put, others solve | | unit | R3, D14 |

## DrawingEngine
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRAW-01 | a base view with projections | rendered | kernel asked for matching directions; views aligned | front; top; right; isometric | unit | R7, A7 |
| T-DRAW-02 | a section view | rendered | cut outline for the plane, hatched | plane missing the body | unit | R7, A7 |
| T-DRAW-03 | a dimension | the model value changes | shows the new value in the project's units | linear; radial; diameter; angle; millimetres; inches; lines at different depths; slanted edge; isometric | unit | R7, A7, A40, A66 |
| T-DRAW-04 | a dimension that cannot be measured | rendered | marked dangling with the reason, no old number | lost reference; distance along the viewing direction; flat face at an angle | unit | R3, D14, A66 |
| T-DRAW-05 | kernel fails on one view | rendered | that view marked failed, others shown | crash; timeout | unit | R7, Q1 |
| T-DRAW-06 | a view that a section was made from | rendered | a cutting line past the outline, arrows the way the section looks, its letter at both ends | from either side; slanted; several sections; other scale; plane not seen edge-on; section that cannot be drawn; names without a letter | unit | R7, D30, A110 |

## DrawingExporter
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRAWEXP-01 | a sheet with views and dimensions | exported | geometry at sheet scale | PDF; DXF; 1:1, 1:2, 2:1; cutting lines | unit | R7, A7, D30 |
| T-DRAWEXP-02 | hostile text in the title block | exported | valid file, text shown literally | parentheses; backslash; newline; unicode | unit | R7 |
| T-DRAWEXP-03 | an empty sheet | exported | valid file with title block | | unit | R7 |

## Session
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SESSION-01 | a project at revision r | a valid command applies | revision r+1, one undo step, dirty | | unit | R10, D7 |
| T-SESSION-02 | a failing command | applied | document, revision and history unchanged | INVALID_ARGS; BUILD_FAILED; SKETCH_CONFLICT | unit | R2, D23 |
| T-SESSION-03 | project moved past r | an agent sends base r | STALE_REVISION with current revision | apply; undo; redo; missing base is INVALID_ARGS | unit | R14, D20 |
| T-SESSION-04 | an edit that breaks a later step | applied | succeeds and lists broken and skipped steps | | unit | R3, D14 |
| T-SESSION-05 | the latest step is the user's | an agent with current revision undoes | user's step reverted; redo restores it | | unit | R10, D22 |
| T-SESSION-06 | empty history | undo or redo | NOTHING_TO_UNDO or NOTHING_TO_REDO | | unit | R10 |
| T-SESSION-07 | undone steps | a new command applies | redo stack cleared | | unit | R10 |
| T-SESSION-08 | several steps | all undone then redone | each prior state restored; revision keeps rising | | unit | R10, D7 |
| T-SESSION-09 | a transaction of commands | one fails, or all succeed | none applied, or one undo step | | unit | R12, A3 |
| T-SESSION-10 | app-hosted session | an agent change applies | dirty; disk unchanged until user saves | | unit | R11, D21 |
| T-SESSION-11 | headless session | a change applies | saved before the reply | | unit | R9, D21 |
| T-SESSION-12 | headless and disk fails | a change applies | SAVE_FAILED, change rolled back | | unit | Q5, A16 |
| T-SESSION-13 | journal unwritable | a change applies | succeeds with RECOVERY_UNAVAILABLE | | unit | Q1, A15 |
| T-SESSION-14 | two agent commands on one base | submitted together | one applies, one STALE_REVISION | | unit | R14, D20 |
| T-SESSION-15 | a sketch being dragged | previewed | solved positions returned, nothing changes, kernel not asked | | unit | R1 |
| T-SESSION-16 | a feature used by a later one | deleted | delete applies, user of it flagged | sketch; face reference | unit | R3, D14 |
| T-SESSION-17 | an assembly with repeated parts | BOM requested | one row per part with quantity | empty; 200 instances | unit | R6, A12 |
| T-SESSION-18 | a part used elsewhere | deleted | delete applies, users flagged | assembly instance; drawing view | unit | R3, D14 |
| T-SESSION-19 | a project with something to redo | a change that leaves everything as it was | succeeds; revision, undo and redo stay | same number; same name; there and back; drag of a fixed point; each alone and in a script | unit | R10, A76 |
| T-SESSION-92 | built parts | some are left out of the STL files | one undo step with a name of its own, the kernel is not asked; undo and redo change the ticks back and forth | several at once; parts that are left out already | unit | R8, D126, A555 |
| T-SESSION-93 | several parts | exported as STL files at once | one file for each with what the part alone gives, all of one revision | without a body, deleted, or refused by the kernel: no file at all, and the part is named; a file that is there and may not be replaced; a full disk: the file is named, with those that are written already | unit | R8, A557, A558, A559 |

## Rebuilder
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-REBUILD-01 | 50 features | feature k changes | only k onward rebuilt, under 1 s | k first; k last | unit | Q3, A9 |
| T-REBUILD-02 | the changed feature cannot be built | rebuild | BUILD_FAILED with reason | oversize fillet; shell thicker than body; open or self-intersecting profile | unit | R2, D23 |
| T-REBUILD-03 | a later feature fails | rebuild | it is failed, dependents skipped, others built | no named body; body used up; pattern of a cut | unit | R3, D14, A106 |
| T-REBUILD-04 | a flagged feature | upstream is fixed | it returns to ok | | unit | R3, D14 |
| T-REBUILD-05 | kernel dies on a later feature | rebuild | that feature failed, earlier kept | crash; timeout; part cannot be shown; no worker, also for several parts | unit | Q1, D8, A107, A109 |
| T-REBUILD-06 | worker restarted since last build | rebuild | replays from the first feature | an earlier step fails in the replay | unit | Q1, D8, A108 |
| T-REBUILD-07 | an imported base step | rebuild and edit attempt | loads from stored STEP; parameters not editable | | unit | R8, A4 |

## KernelClient
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-KCLIENT-01 | no worker | first request | worker starts and answers | | unit | R2, D8 |
| T-KCLIENT-02 | a request in flight | the worker dies | KERNEL_CRASH, no retry, fresh worker next time | exit; access violation; broken pipe | unit | Q1, D8 |
| T-KCLIENT-03 | a request in flight | it exceeds 30 s | worker killed, KERNEL_TIMEOUT | | unit | Q3, A9 |
| T-KCLIENT-04 | worker fails to start 3 times | request | KERNEL_UNAVAILABLE with the reason; saving still works | missing binary; missing library; other exit code; no answer | unit | Q1, A25, A109 |
| T-KCLIENT-05 | bad response | received | worker killed, KERNEL_CRASH | truncated; wrong id; over 256 MB | unit | Q1, A20 |
| T-KCLIENT-06 | concurrent requests | submitted | one at a time, answers matched | | unit | Q1 |

## KernelWorker
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-WORKER-01 | a rectangle profile | extruded | valid solid, expected volume and 6 faces | | integration | R2 |
| T-WORKER-02 | a reference body | one feature built | valid solid with expected volume | revolve; sweep; loft; fillet; chamfer; shell; 3 hole types; linear and circular pattern; mirror; union, cut, intersect; open and closed sweep paths | integration | R2, A12, A71 |
| T-WORKER-03 | geometry OCCT rejects | requested | error reply; next request works | oversize fillet; zero thickness; a cut that only touches; a sweep path away from its profile or with too tight a turn; a shell of separate pieces | integration | Q1, D23, A52, A71, A99, A100 |
| T-WORKER-04 | a solid | tessellated | watertight mesh with a face id per triangle | plane; cylinder; sphere | integration | R4 |
| T-WORKER-05 | two placed bodies | interference checked | overlap volume reported only when they overlap | overlapping; touching; disjoint; more steps than the worker remembers | integration | R6, A26, D18 |
| T-WORKER-06 | a part | exported and re-imported | same volume, body count and places | STEP; STL; bodies of an imported assembly; shapes that are no solids | integration | R8, A72 |
| T-WORKER-07 | hostile STEP bytes | imported | IMPORT_FAILED or clean crash report | empty; truncated; random; over 200 MB | integration | R8, A18 |
| T-WORKER-08 | a body with a hidden hole | projected | visible and hidden edges separated | flush faces; a face in the section plane | integration | R7 |

## ShapeRefs
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-REF-01 | a saved reference | an upstream dimension changes | resolves to the corresponding shape | cap; side face; edge; every side of a loft | integration | R3, D5, A101 |
| T-REF-02 | a referenced edge is removed | resolved | REF_LOST | | integration | R3, D14 |
| T-REF-03 | a referenced face splits in two | resolved | REF_AMBIGUOUS, no guess | symmetric split | integration | R3, A27 |
| T-REF-04 | an unrelated feature inserted earlier | resolved | same face | | integration | R4, D5 |
| T-REF-05 | project reopened on a new worker | resolved | same faces as before | | integration | R9, D8 |

## OcctBridge
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-OCCT-01 | a call that throws in C++ | invoked | `Err`, process alive | fillet build; boolean on null shape | integration | Q1, F1 |
| T-OCCT-02 | a call producing an invalid shape | invoked | `Err` | | integration | Q1 |

## ProjectStore
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-STORE-01 | a project | saved and loaded | equal, one file per document | | integration | R9, D19 |
| T-STORE-02 | a save killed midway | reloaded | all old or all new | after temp write; between renames | integration | Q5 |
| T-STORE-03 | disk full or read-only | saved | SAVE_FAILED, old files intact | | integration | Q5 |
| T-STORE-04 | files changed outside | saved | EXTERNAL_CHANGE_CONFLICT, nothing overwritten | edit; delete; new file; at any moment of a save; after an interrupted save | integration | R9, A28, A37 |
| T-STORE-05 | a locked project | opened again | PROJECT_LOCKED; a dead owner's lock is taken over | a lock lost with its connection | integration | Q5, A29, A83 |
| T-STORE-06 | an agent path outside the project | written | PATH_OUTSIDE_PROJECT | `..`; absolute; UNC; junction; `CON`; data stream; link to another computer; links in a circle; folder swapped for a link while writing | integration | R11, A2, A19, A38 |
| T-STORE-07 | an existing file | exported without overwrite | FILE_EXISTS, file unchanged | | integration | R8, A13 |
| T-STORE-08 | a crash with unsaved work | reopened | recovery offers the last applied state | torn journal tail; files changed since, put back or restored over; journal lost while open; an entry that could not be confirmed | integration | Q1, A5, A39, A64, D28, A111 |
| T-STORE-09 | an oversized file | loaded | FILE_TOO_LARGE | document; all documents together; journal; save marker | integration | Q5, A18, A39, A65 |
| T-STORE-10 | a project on a drive with FAT32 or exFAT | opened | the drive is reported as fragile | FAT; NTFS; a drive that does not tell | integration | Q5, D29, A112 |

## McpServer
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-MCP-01 | app has the project, access on | server starts | attaches | | integration | R11, D4 |
| T-MCP-02 | no app | server starts | headless on that folder | | integration | R11, D4 |
| T-MCP-03 | app has the project, access off | a tool is called | PROJECT_LOCKED, message says how to enable | | integration | Q4, A1 |
| T-MCP-04 | app closes | next call | APP_DISCONNECTED, no fallback | | integration | R11, A30 |
| T-MCP-05 | a bad message | received | protocol error; server survives; stdout stays clean | bad JSON; a number or text JSON cannot hold; too deep; unknown tool | integration | R11 |

## AttachChannel
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-ATTACH-01 | access off | a client connects | no pipe exists | first run | integration | Q4, A1 |
| T-ATTACH-02 | access on | a foreign client connects, or a foreign program poses as the app | refused | other user; remote; another user's pipe | integration | Q4, A1, A88 |
| T-ATTACH-03 | a bad message | received | connection closed, app unaffected | over 32 MB; garbage | integration | Q4, A20 |
| T-ATTACH-04 | a connected client | access is switched off | connection closed, a running script cancelled | | integration | Q4, A1 |

## AgentTools
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-TOOLS-01 | part tools with valid input | called | runs as agent actor, returns new revision | add, edit, delete feature; edit sketch | unit | R11 |
| T-TOOLS-02 | invalid input | called | INVALID_ARGS, session untouched | missing; wrong type; unknown field; NaN; huge string; no baseRevision | unit | R11, D20 |
| T-TOOLS-03 | a part with broken steps | get_model | features, statuses, reasons, revision | | unit | R3, R11 |
| T-TOOLS-04 | a session error | returned | code and message only, no stack or outside path | | unit | R11 |
| T-TOOLS-05 | any host | render_view | PNG of the current revision | headless; attached | unit | R13 |
| T-TOOLS-06 | assembly tools | called | correct command, interference and BOM results | | unit | R5, R6 |
| T-TOOLS-07 | drawing tools | called | correct command and export | projected views move along; drawn lines left out | unit | R7, D30 |
| T-TOOLS-81 | parts, some of them left out of the STL files | an agent reads them, and chooses others | get_model names those left out; choose_for_export changes them as one step | overview; one part; an old revision; no part; one that does not exist | unit | R8, R11, A560 |

## ScriptSandbox
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SCRIPT-01 | a script making several features | run | all applied, one undo step | | unit | R12, A3 |
| T-SCRIPT-02 | an error after some changes | run | SCRIPT_ERROR with line, nothing applied | throw; syntax error; refused command | unit | R12, A3 |
| T-SCRIPT-03 | a script reaching for the host | run | fails, nothing reached | require; dynamic import; fetch; process; std and os modules | unit | R12, D15 |
| T-SCRIPT-04 | runaway code | run | SCRIPT_TIMEOUT at 30 s, rolled back | loop; promise chain; regex backtracking; a long rebuild; the error is caught | unit | R12, A3, A90 |
| T-SCRIPT-05 | resource abuse | run | SCRIPT_MEMORY or SCRIPT_ERROR, process alive | big arrays; deep recursion; long texts printed or thrown | unit | R12, A3 |
| T-SCRIPT-06 | a script calling run_script | run | refused | | unit | D15 |
| T-SCRIPT-07 | two runs | second reads first's globals | nothing shared | prototype changes | unit | R12, D15 |
| T-SCRIPT-08 | source over 256 KB | submitted | INVALID_ARGS | | unit | R12, A21 |
| T-SCRIPT-09 | a running script | the user edits or cancels, or the agent cancels or leaves | edit waits; cancel rolls back | during a long rebuild; attached; headless | unit | R12, A22, A89 |

## AppShell
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SHELL-01 | an open project | the web view invokes a command | session runs it as user; typed result | error case; a change that was made from an older state is refused | integration | R2, D12 |
| T-SHELL-02 | an agent change | applied | event carries revision, actor and changed items | | integration | R4, D4 |
| T-SHELL-03 | the access setting | toggled | listener starts or stops, and a running agent change is refused; off on first run | a second window; settings that cannot be saved | integration | Q4, A1, A54, A95 |
| T-SHELL-04 | unsaved work | window closed | asks save, discard or cancel; discarded work does not come back | a change still being built; discarding fails; restored once changed files are back, or over them after a second question; the window does not react, also when it reacts again after the answer | integration | Q5, A31, A64, A94, D28 |
| T-SHELL-05 | a project on a fragile drive | opened | a notice says that a power loss during a save can damage it | | integration | Q5, D29, A112 |
| T-SHELL-49 | parts with any names | their STL files are named | names that Windows allows, each only once; a part keeps its file whichever others are exported | characters that are not allowed; devices; the same name; names that differ only in case, also in Greek; a number that another part has in its name; nothing that can stand in a file name | unit | R8, A556 |
| T-SHELL-50 | a folder with files | parts are exported into it | everything else stays; files of the same names are asked about once, all together; they are replaced, or the user picks another folder, or nothing is written | none of them there; some; an answer that comes after another file has appeared; a part that is gone | integration | R8, A557 |

## Renderer
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-RENDER-01 | a scene, no window | renderPng | image of requested size showing bodies | iso; front; empty | integration | R13 |
| T-RENDER-02 | a face or edge under the cursor | pick | body and reference; background gives nothing | an edge behind a thin wall; two edges within reach | integration | R4, A86 |
| T-RENDER-03 | 200 bodies, 2M triangles | orbit | at least 60 fps on the reference GPU | WebGPU; WebGL2; without a window | integration | Q2, A9, A87 |
| T-RENDER-04 | a bad mesh | uploaded | rejected, no panic | index out of range; NaN; empty | unit | Q1 |
| T-RENDER-05 | GPU missing or lost | render | fallback, RENDER_UNAVAILABLE, or recreated; a failure that stays is announced | replaced; given up after 5 s; an error between two frames; with WebGL2, 20 views come and go beside one that stays | unit | R13, D13, A85 |
| T-RENDER-06 | size over 4096 | renderPng | INVALID_ARGS | 0; 4097 | unit | R13, A23 |

## ViewportUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-VIEW-01 | an open part | a face is clicked | highlighted, its feature selected | edge | e2e | R4 |
| T-VIEW-02 | a mesh-changed event | handled | only changed bodies refetched, camera kept; no click selects before picture and faces agree | late answers; answers out of order; a change to something else | unit | R4, Q2, A84 |
| T-VIEW-03 | no WebGPU | opened | WebGL2; with neither, message and panels work; "Try again" starts anew | drawing fails later on | unit | R4, D13, A85 |
| T-VIEW-31 | a part, and a board | shown in the preview | drawn and framed, and again when it changes or its 3D shapes are loaded; it turns, moves and zooms; a click selects nothing, and no faces are read for it | another model: seen from the same side; no body: says so, for a board also why; the first body while it is shown: framed; no graphics: message; closed, also before the graphics have started: the renderer is freed | unit | R8, D129, A596, A599 |

## SketchUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SKETCHUI-01 | sketch mode | user draws, constrains and deletes | matching commands, solved result shown | line; arc; circle; rectangle; undo during a chain; late answers and refusals | unit | R1, D12, A77, A79 |
| T-SKETCHUI-02 | a point | dragged and released | preview while dragging, one undo step | | unit | R1, D7 |
| T-SKETCHUI-03 | a contradicting constraint | added | refused and conflicts highlighted | | unit | R1, D23 |

## PanelsUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-PANEL-01 | broken features | tree shown | marked with reason | failed; skipped; built with a remark | unit | R3, D14, A72 |
| T-PANEL-02 | a feature form | submitted | matching command; errors inline | every feature kind; an agent's change while it is open; a late answer; a lost face or edge | unit | R2, D12, A78, A82 |
| T-PANEL-03 | a name containing markup | shown | literal text | | unit | R11 |
| T-PANEL-04 | the assembly list | parts jointed, checks run | commands sent; overlaps and quantities shown | an agent's change while a form is open; two shapes of one part | unit | R5, R6, A78, A81 |
| T-PANEL-45 | a project with parts | the list for STL files is opened, ticked and sent | every part with its tick, one for all, and how many files there will be; the choice is one undo step, and the next list shows it again | nothing changed; Cancel; all; none; a part without a body; a step that failed; an agent's change while the list is open | unit | R8, D126, A554, A555 |
| T-PANEL-46 | ticked parts | the folder is picked, given up or refused | how many files are where; no message; the reason, with the offer to choose another folder | one file; the kernel refuses a part; the choice stays each time | unit | R8, A555, A557, A558 |
| T-PANEL-47 | the list for STL files, and both lists for boards | opened, and a line pointed at or reached with the arrow keys | the preview shows the first ticked one, then that of the line, which is marked; Tab leads from there to the model | lines crossed on the way; a line that comes to a pointer at rest; a drag in the preview that ends on a line; the pointer leaves the list; the window loses the focus and gets it back; a line that cannot be ticked; nothing ticked; an agent deletes the shown one; no graphics: the export works | unit | R8, D129, A595, A599 |
| T-PANEL-48 | the list of the parts that JLCPCB solders | a line is pointed at or reached with the arrow keys | the board is shown, and all components of the line are lit | nothing pointed at yet; several components; some that JLCPCB does not solder; on top of the list of the boards; an agent changes the parts meanwhile | unit | R8, D129, A597, A598 |

## DrawingUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRAWUI-01 | a drawing | views and dimensions placed | commands sent; dangling shown distinctly | cutting line; views that move along while dragging | unit | R7, D12, D30, A73 |

## Cross-component
| ID | Seam / flow | Given | When | Then | Level | Covers |
|---|---|---|---|---|---|---|
| T-SEAM-01 | S1 | real DocModel | session applies and rejects a command | state changes only on success | integration | R2 |
| T-SEAM-02 | S2 | real Rebuilder | a failing edit | refused or flagged correctly | integration | R3, D23 |
| T-SEAM-03 | S3 | real solver | a joint is added | positions update; loop refused | integration | R5 |
| T-SEAM-04 | S4 | real engine | a drawing is queried | views returned | integration | R7 |
| T-SEAM-05 | S5 | real exporter | export fails | nothing written | integration | R7, Q5 |
| T-SEAM-06 | S6 | worker killed | export requested | typed error, project intact | integration | R8, Q1 |
| T-SEAM-07 | S7 | real store | apply, save, reopen | same document | integration | R9 |
| T-SEAM-08 | S8 | real solver | conflicting sketch rebuilt | SKETCH_CONFLICT surfaces | integration | R1, D23 |
| T-SEAM-09 | S9 | real client and worker | a part rebuilt | bodies and meshes returned | integration | R2 |
| T-SEAM-10 | S10 | real worker | a view projected | edges returned | integration | R7 |
| T-SEAM-11 | S11 | real worker binary | requests cross the pipe | framed replies with matching ids | contract | Q1, D8 |
| T-SEAM-12 | S12 | real references | a face-based feature built | reference resolves | integration | R3 |
| T-SEAM-13 | S13 | real OCCT | valid and invalid builds | result or error reply | integration | Q1, F1 |
| T-SEAM-14 | S14 | real references | a jointed face moves in a rebuild | the child follows; a lost face breaks only that joint | integration | R5, D14 |
| T-SEAM-15 | S15 | real session | tool call with stale then current base | rejected then applied | integration | R14 |
| T-SEAM-16 | S16 | real sandbox | run_script | host calls reach session in one transaction | integration | R12 |
| T-SEAM-17 | S17 | software or real GPU | render_view | valid PNG | integration | R13 |
| T-SEAM-18 | S18 | app listener | a call arrives | dispatched, structured reply | integration | R11 |
| T-SEAM-19 | S19 | two processes | call over the pipe | reply returned | contract | R11, D4 |
| T-SEAM-20 | S20 | headless server | tool called | session changes | integration | R11 |
| T-SEAM-21 | S21 | real session | UI command | applied as user | integration | R2 |
| T-SEAM-22 | S22 | real channel | setting toggled | pipe appears and disappears | integration | Q4 |
| T-SEAM-23 | S23 | running app | part opened | binary meshes arrive intact | integration | R4, F6 |
| T-SEAM-24 | S24 | WASM build | meshes are loaded | bodies are drawn in the canvas | integration | R4, D13 |
| T-SEAM-25 | S25 | running app | sketch drag of a free corner, or of one that a dimension ties to another | preview then commit, both showing the same | integration | R1, A67 |
| T-SEAM-26 | S26 | running app | feature form submitted | tree updates | integration | R2 |
| T-SEAM-27 | S27 | running app | drawing exported | file written | integration | R7 |
| T-SEAM-28 | S28 | real references | a dimensioned face is removed | dimension dangling, others keep values | integration | R7, D14 |
| T-E2E-01 | headless agent | empty folder | sketch and extrude a box | files saved; app reopens and shows it | e2e | R1, R2, R11 |
| T-E2E-02 | attached agent | app open | agent adds an extrude | view updates; one undo; unsaved | e2e | R10, D21 |
| T-E2E-03 | user and agent | agent read revision r | user edits, agent edits | rejected, re-read, succeeds | e2e | R14, D20 |
| T-E2E-04 | kernel loss | worker killed mid-build | user continues | app up, document intact | e2e | Q1, D8 |
| T-E2E-05 | assembly to drawing | two parts | joint, check, BOM, draw, export | PDF produced | e2e | R5, R6, R7 |
| T-E2E-06 | interchange | a STEP file | import, add feature, export | valid STEP and STL | e2e | R8, A4 |
| T-E2E-07 | no window | a saved project | render_view | PNG returned | e2e | R13, D13 |
