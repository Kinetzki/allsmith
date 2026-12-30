# allsmith: test specification, release 2

Companion to [pcb-foundation.md](pcb-foundation.md). One row per rule, numbered on from release 1. Probes are inputs that share the expected result; one parametrized test covers them. All tests of release 1 keep passing.

Contract tests compare with KiCad 10's own programs, which have to be installed, and use the demo projects that come with KiCad. "D39's size" means 300 components, 4 copper layers and 5,000 track pieces.

## DocModel
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DOC-09 | a project saved by version 0.1.0 | opened | the same parts, assemblies and drawings, with empty lists of circuits and boards; its files change only with the next save | sample project; project with an import; empty project | unit | R9, A24, A162 |
| T-DOC-10 | circuits, boards, symbols and footprints | written and read again | equal documents, one file each, the same text again | empty; hostile names; every kind of item | unit | R15, R17, D19 |
| T-DOC-11 | a malformed circuit or board file | read | CORRUPT_FILE naming the file | pin without a number; unknown layer; negative width; place out of range; same id twice | unit | R9, Q5 |
| T-DOC-12 | a reference between documents that leads nowhere | read | the project opens, the item is kept and listed as a problem | placement without its component; component without its symbol; board without its circuit; outline without its sketch | unit | D14, A168 |
| T-DOC-26 | boards with the usual copper and with other copper | written and read again | the same thickness; the usual one does not stand in the file; a file that says nothing has it | only the outer one changed; only the inner one; file from before B82 | unit | D123, A539 |
| T-DOC-28 | a project with parts and boards | some are left out of the export, and put back | only the ticks of these change; the file of a board mentions it only while it is left out | parts and boards in one step; a file from before B87; one that does not exist | unit | R23, D127, A588 |

## ElectronicsModel
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-ELEC-01 | a circuit with R1 and R3 | a resistor is added without a reference | it becomes R2 | empty circuit; first capacitor | unit | R15, A117 |
| T-ELEC-02 | a reference that is taken | used again | REFERENCE_TAKEN, nothing changed | add; rename; written small | unit | R15, A117 |
| T-ELEC-03 | a value out of range | an edit is validated | INVALID_ARGS naming the field | width 0; drill as wide as its via; NaN; 3 layers; 2 m from the origin; page 0; an outline, or a filled line with two open ends, that crosses itself 4,949 times | unit | R19, A125, A159, A208 |
| T-ELEC-04 | a symbol with wires at its pins | moved, turned or mirrored | the wire ends follow at right angles, other wires stay, the pins keep their nets | 90°; moved by one grid step; one pin directly on another | unit | R15, A120 |
| T-ELEC-05 | a component with name wires, drawn wires and a place on the board | deleted | component, name wires and place are gone; drawn wires and tracks stay | | unit | D42, A120 |
| T-ELEC-06 | a locked component | moved, turned or flipped | LOCKED, nothing changed; after unlocking it works | user; agent | unit | R18, A129 |
| T-ELEC-07 | a circuit whose board stands in an assembly | deleted | circuit and board are gone in one undo step, the assembly's instance is marked | | unit | A115, D14 |
| T-ELEC-08 | a symbol or footprint in use | deleted | IN_USE naming the components | | unit | A147 |
| T-ELEC-09 | a document at its limit | one more item is added | LIMIT_REACHED, nothing changed | components; pages; track pieces; vias; areas | unit | A159 |
| T-ELEC-10 | the project's copy of a symbol or footprint | a pin's or pad's number, kind, size or place is corrected | every component with it follows | | unit | D46 |
| T-ELEC-11 | a net whose name stands in five places | one of them is changed; the net is renamed | only that place changes; all five change | name at a pin; label; supply symbol | unit | A118, A183 |
| T-ELEC-12 | the name or value of a component on a board | moved and turned, alone; then its component is | it stands where it was put, and keeps that place to its component | front; back; component at 30°; already moved before; on its head | unit | R18, A255 |
| T-ELEC-27 | tracks and vias on a board | moved, turned and turned over together | they keep their places to each other, their net, widths and rings; turned over, they lie on the layers of the other side | 90°; 30°; inner layer; via between inner layers | unit | R18, A272 |
| T-ELEC-30 | a board | it is told how thick its copper is | outside and inside are kept, everything else stays | 0.001; 1; refused with the name of the field: 0, below 0, 1.001, 35, and a board not thicker than all its copper; a file with such a board opens | unit | R23, D122, A539 |

## SketchOutline
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-OUTLINE-01 | a sketch with one closed outline and closed loops in it | its outline is asked for | the outline and its cut-outs | rectangle; with arcs; circle; two holes | unit | D35, A128 |
| T-OUTLINE-02 | a sketch without exactly one outline | its outline is asked for | the reason, never a guess | open by 0.01 mm; two side by side; crossing itself; empty | unit | A128 |
| T-OUTLINE-03 | curves | turned into straight pieces | they deviate by at most 5 µm | radius 0.1 mm; radius 500 mm | unit | A126 |

## Netlister
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-NET-01 | wires and pins on a page | the nets are worked out | what touches with an end is connected, a mere crossing is not | end on a pin; end on the middle of a wire; pin on the middle of a wire; crossing; two ends | unit | R15, A116 |
| T-NET-02 | the same name in several places | the nets are worked out | one net | two pages; name wire and label; supply symbol | unit | D40, D41 |
| T-NET-03 | two names on connected wires | the nets are worked out | both names are reported with the places where they meet | two labels; label and supply symbol | unit | A118 |
| T-NET-04 | nets without a name | the nets are worked out twice | KiCad's name after the first pin, the same both times | pin with a name; without; a single pin | unit | A119 |
| T-NET-05 | symbols with several units or hidden supply pins | the nets are worked out | the pins of all units count for one component; hidden supply pins are on the net of their name | | unit | A121 |

## CircuitChecker
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-ERC-01 | two kinds of pins on one net | checked | error, warning or nothing, as in KiCad's table | two outputs; two power outputs; input and passive; every pair of the table | unit | R16, A122 |
| T-ERC-02 | a pin without a connection | checked | an error unless it is marked as unused; a mark on a connected pin gives a warning | | unit | R16, A122 |
| T-ERC-03 | supply or input pins that nothing feeds | checked | an error; none with a power output or PWR_FLAG on the net | | unit | R16, A122 |
| T-ERC-04 | smaller slips | checked | each is listed with its place and KiCad's severity | loose wire end; name used once; names that differ only in case; unit without a place; off the grid | unit | R16, A122 |
| T-ERC-05 | a circuit with a board, and a component that does not fit its footprint | checked | an error naming the numbers; nothing without a board | pin without a pad; no footprint | unit | R16, R17, A122 |
| T-ERC-06 | an accepted problem | the circuit changes | it stays accepted while the items at it are the same, and otherwise counts again | unrelated change; pin moved to another net | unit | D53, A132 |

## CircuitDrafter
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRAFT-01 | components without a place on the page | drafted | each lies on the grid and overlaps nothing | one; 50 at once; page with wires and texts | unit | D40, A116 |
| T-DRAFT-02 | a page without room | a component is drafted | it comes on a new page | | unit | A123 |
| T-DRAFT-03 | "connect U1.3 and R1.1 to SDA" | drafted | a short wire with that name at each of the pins | pin by number; by name; already on this net | unit | D40, A124 |
| T-DRAFT-04 | a pin that does not exist, or a name that several pins share | drafted | NOT_FOUND, or AMBIGUOUS_PIN with the numbers; nothing is drafted | | unit | A124 |
| T-DRAFT-05 | the name or value of a component on a page | moved, turned, hidden, put back | only this text changes, and it goes along when its symbol moves | symbol turned; mirrored; moved together with it, which counts once; one of several units | unit | R15, A255 |

## CopperGeometry
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-COPPER-01 | two shapes on one layer | their distance is measured | it is right within 1 µm | circle; oval; rounded; own polygon; turned by 30°; touching; one inside the other | unit | R19, R22, A126 |
| T-COPPER-02 | a component on the back | its pads are asked for | mirrored, on the back layers, turned as KiCad does it | 0°; 90°; 45° | unit | R18 |
| T-COPPER-03 | the copper of one net | grouped | what touches is one group; layers meet only in a via or plated hole that reaches both | tracks; pads; polygons; buried via | unit | R19, A125 |
| T-COPPER-04 | a net in n groups | its open connections are asked for | n−1 short lines | 1 group; 2; 40 | unit | R17 |
| T-COPPER-05 | a via that has rings only where something is joined to it | its copper is asked for | a ring only on those layers, and its hole on all | ends kept; none kept; track to the hole; track that only meets the ring; foreign track; another via; a pad; area of its net; area below a higher foreign one | unit | R25, A254 |

## CopperFiller
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-FILL-01 | an area with foreign copper, holes and the board's edge in it | filled | every distance is kept, and the largest that applies counts | net class wider than the area; two pads close together | unit | R21, A130 |
| T-FILL-02 | pads and vias of the area's own net | filled | four spokes to each pad, vias joined fully | pad at the rim of the area; pad set to solid | unit | R21, A133 |
| T-FILL-03 | pieces without a connection, or thinner than the smallest width | filled | they are left out | | unit | R21, A133 |
| T-FILL-04 | two areas on top of each other | filled | the higher priority gets the space, the other keeps its distance | same net; foreign net | unit | R21, A133 |
| T-FILL-05 | an area that cannot be filled | filled | it is empty and listed as a problem | outside the board; on its edge; too thin | unit | R21, A133 |
| T-FILL-06 | KiCad's demo boards | filled | the same surface as in KiCad's file within 1 %, for areas of one net that overlap: both together | 2 layers; 4 layers; 37 areas; outlines that cross themselves | contract | R21, Q10 |
| T-FILL-07 | an area whose outline crosses itself | filled | only a part that runs the other way round stays empty, and every distance is kept | bow tie; loop at a corner; twice around one place, also with cut-outs there; at the edge of the board | unit | R21, A253 |

## BoardChecker
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRC-01 | a board that misses a rule by 2 µm, and one that just meets it | checked | a problem with rule, items, place, measured and needed value; none for the second | distance; edge; copper to hole; hole to hole; width; ring; drill | unit | R22, A126, A130 |
| T-DRC-02 | copper of two nets that touches | checked | an error naming both nets, but none where a footprint joins them on purpose | track on a foreign pad; crossing tracks; via through a foreign track; net tie | unit | R22, A176 |
| T-DRC-03 | open connections and components that overlap, stick out or have no place | checked | an error for each, with the references | overlap on the same side; on opposite sides, which is allowed; outline made smaller | unit | R22, D50, A129, A131 |
| T-DRC-04 | two net classes next to each other | checked | the larger distance counts | | unit | R22, A130 |
| T-DRC-05 | items in a keep-out area | checked | an error for what the area forbids, nothing for the rest | tracks; vias; areas; components | unit | R22 |
| T-DRC-06 | an accepted violation | the board changes | it stays accepted while the items at it are the same, and otherwise counts again | unrelated track; one of the items moved by 1 µm | unit | D53, A132 |
| T-DRC-07 | KiCad's demo boards | checked by both programs | the same wrong distances, touching nets and open connections | routed; unrouted; with mistakes put in, such as a component over the pins of another one; vias without rings | contract | R22, Q10, A279 |
| T-DRC-08 | a new track or via | compared with what is there | the first rule it breaks, with item, measured and needed value, or nothing | foreign pad; edge; keep-out; too narrow; own net | unit | D43, A135 |
| T-DRC-09 | foreign copper next to a via that has no ring on that layer | checked; laid; an area around it is filled | the distance counts from the hole, and from the ring on layers that have one | track between ring and hole; track into the hole; via that is laid again | unit | R22, D43, A254 |
| T-DRC-10 | a hole of one component in the courtyard of another one | checked | an error that names the hole, the component and how many more holes there are; nothing when the hole only touches it | pin under a component on the other side, either way round; a hole whose rim alone reaches in; hole for a screw; slot; several pins and a peg at once, under a component that takes both sides; courtyards that overlap anyway: only that is listed; its own pins; a via; a hole under 0.4 mm, as in the pad under a chip; a component without a place | unit | R22, A204, A279 |
| T-DRC-11 | a board with tracks, pads, vias, drawings and copper areas close to each other | asked what is finer than a width that each layer has for itself | narrower tracks, smaller gaps between copper that is not connected, areas that come too near or may get too narrow; the worst first; what is corrected as a whole counts once, where it is worst; the rules of the board play no part | exactly as wide; 1 µm less; 2 µm less; outer and inner layers; a via without a ring on the layer; one net; copper that touches; pads joined on purpose; a pad with a distance of its own; component without a place; lines and texts in copper; a track of several pieces; a component with many pads; an area on two layers; two areas; an area over a drawing that joins its net with another; more than are listed; thousands that touch | unit | D124, A544 |

## BoardSync
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SYNC-01 | tracks, vias and areas of a net, and its net class | the net gets another name | they carry the new name, and the net keeps its class | named; named after its first pin, which is deleted; a KiCad board whose schematic was changed | unit | D42, A119, A181 |
| T-SYNC-02 | a net with copper | it is split into two | each group of copper belongs to the net of the pads it touches; without pads, to the net that kept most of the old pins | | unit | D42 |
| T-SYNC-03 | a track | its two ends now belong to different nets, or its component is deleted | it stays and is listed as joining two nets, or as leading nowhere | | unit | D42, D43 |
| T-SYNC-04 | a placed component | it gets another footprint | place, side, angle and lock stay | | unit | D42 |

## ElectronicsBuilder
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-ELBUILD-01 | three circuits and two boards | one of them changes | only that one and what depends on it is worked out again | circuit with a board; board alone | unit | Q6 |
| T-ELBUILD-02 | a board with its outline from a sketch | the sketch changes | the outline follows at once, and everything on the board stays where it is | smaller; hole moved | unit | D35, D50 |
| T-ELBUILD-03 | the sketch of an outline | it can no longer give one | the board has no outline and says why, the rest stays; once repaired, the outline is back | open; deleted; its part is broken | unit | A128 |
| T-ELBUILD-04 | a track | a component is moved too close to it, or a rule gets stricter | the change applies, the track is kept and listed | | unit | D43 |
| T-ELBUILD-05 | a board of D39's size | a track is added, a component is moved | the new state is there within 0.1 s, areas and check within 1 s | | integration | Q6, D39 |
| T-ELBUILD-06 | areas that are being worked out | the board changes again | the old result is dropped, the final one belongs to the last change | 20 changes in a row | unit | A134 |

## TrackTool
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-TRACK-01 | a start and the pointer | a track is laid out | at most two pieces in 45° steps that end at the grid point next to the pointer | 8 directions; same point; bend the other way | unit | D44, A170 |
| T-TRACK-02 | the pointer over a pad, track or via of the same net | a track is laid out | it ends exactly there | off the grid | unit | R19, A170 |
| T-TRACK-03 | something foreign in the way | a track is laid out | the pieces are marked with the item, and laying them is refused | pad; track; edge | unit | R19, D43, D44 |
| T-TRACK-04 | a track that is being laid | the layer is changed | a via in the size of its net class, and the track goes on on the other layer; refused where the via has no room | | unit | D44 |

## Placer
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-PLACE-01 | 300 components and an outline | a placement is suggested | within 10 s all chosen ones lie inside and none overlap; locked and unchosen ones stay; a second run gives the same | all; 10 chosen; components on both sides | unit | R30, D52, A136 |
| T-PLACE-02 | two groups without a connection between them | a placement is suggested | each group lies together, and the open connections are shorter than beside the board | | unit | D52 |
| T-PLACE-03 | too little room, or no outline | a placement is suggested | what has no room stays beside the board and is named; without an outline there is one compact block | | unit | A136 |

## BoardSolid
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SOLID-01 | a board with an outline, cut-outs and holes | built | a plate with the expected volume; holes for pins and mounting, none for vias | 500 holes; slot; curved outline | integration | R26, A139 |
| T-SOLID-02 | components with 3D shapes | built | they stand where KiCad's own STEP export puts them | front; back; turned; shape with offset and scale | contract | R26, D36 |
| T-SOLID-03 | a component without a 3D shape | built | a simple body with the outline that is drawn for it and the footprint's height; without a height the usual one of its kind or 1 mm, and "height unknown" ([D134](part-shapes.md)) | body drawn; only a courtyard; only pads | unit | D47, A137 |
| T-SOLID-04 | a 3D shape that is missing or cannot be read | built | a box with the reason; all others appear; it is not tried again before the project is reopened | missing; damaged; worker crashes; over 30 s | integration | A137, Q1 |
| T-SOLID-05 | a board with 60 different shapes | its project is opened and edited at once | boxes first, then one shape after another; edits go before shapes | | integration | Q8 |
| T-SOLID-06 | a board in an assembly | one component is moved | only this body moves, nothing else is built again | | unit | Q6 |

## FabricationWriter
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-FAB-01 | a two-layer board with pads, a track and a via | packed | one zip file with both copper layers, drill file and outline, everything in its place | | unit | R23, A156 |
| T-FAB-02 | boards with 2 and 4 layers | packed | a file for each copper, mask, paste and silkscreen layer and the outline, drill files for plated and other holes, placement list, bill of materials; openings in mask and paste as board and pad ask for, vias covered | margins of the board; of a pad; further fields as columns | unit | R23, A156, A178 |
| T-FAB-03 | KiCad's demo boards | packed by both programs | every layer shows the same picture and every hole is the same, filled areas and changed fonts apart; those agree within 1 % of the surface | 2 layers; 4 layers; areas; own pad shapes | contract | R23, Q10, A164 |
| T-FAB-04 | slots, unplated holes and buried vias | packed | each in the right drill file, slots as slots | | unit | R23, A125 |
| T-FAB-05 | components on the back, turned or not fitted | packed | places and angles as in KiCad's placement list; those not fitted or kept out by a mark are missing there and in the bill of materials | | contract | R23, A156, A176 |
| T-FAB-06 | hostile references, values and names | packed | valid files with the text as it is; no cell runs as a formula | comma; quote; line break; `=1+1`; `%`; `*`; unicode | unit | R23, A157 |
| T-FAB-07 | a via that has no ring on some layers | packed; drawn | the file and the picture of such a layer show none, and the hole is there | | unit | R23, R28, A254 |
| T-FAB-08 | boards with 2 and 4 layers, plated and unplated holes, slots | packed for JLCPCB | three files; `gerbers.zip` holds the pictures and holes of the factory files, each picture with the ending that KiCad gives it, and slots as one drilled line; the same board gives the same bytes; a board without an outline gives nothing | inner layers; slot; buried via | unit | R23, D121, A531 |
| T-FAB-09 | KiCad's demo boards | packed for JLCPCB and by KiCad with its own endings and "alternate" slots | the same endings for the same layers, and the same holes and slots | 2 layers; 4 layers; slots | contract | R23, Q10, D121, A531 |
| T-FAB-10 | components with and without an order number | packed for JLCPCB | both lists name the same components; one line for each value, footprint and number, with at most 200 references; those without a number are listed and named | fields `LCSC`, `lcsc part #`, `JLCPCB Part #`; a field with something else in it; not fitted; kept out of one list by a mark; without a place; without a reference; 201 of one kind; hostile text | unit | R23, D121, A532, A157 |
| T-FAB-11 | components whose pads do not lie around their origin, turned, on both sides | packed for JLCPCB | the middle of the pads as the place, and the angle with the turn of the package or of the field `JLCPCB turn` | every kind of package in A533; the same with a name from JLCPCB's library; peg without copper; no pads; turn of 90, -90 and 360; empty field; a field that is no angle: refused with the component's name | unit | R23, D121, A533, A534 |
| T-FAB-12 | boards with 2, 4 and 6 layers | packed | a job file with the size, the number of layers, the thickness, every picture and drill file with what it says about itself, and all layers from front to back with the thickness of the copper; the same board gives the same bytes; none in the files for JLCPCB | usual and thick copper; hostile name of the board | unit | R23, D122, A542 |
| T-FAB-13 | KiCad's demo boards | packed by both programs | both job files name the same size, layers and thickness, the same copper on each layer, and the same meaning for each picture | 2 layers; 4 layers | contract | R23, Q10, D122, A542 |
| T-FAB-14 | copper of different thickness | packed for JLCPCB | the weight to choose outside and inside, none where JLCPCB has nothing as thick, and the finest width for each layer | 15.2, 17.5, 18, 35, 35.56, 37, 50, 70, 105, 157.5 and 200 µm; 2 and 4 layers | unit | R23, D124, A543 |
| T-FAB-15 | parts that JLCPCB solders and others | listed by kind, and packed for JLCPCB | a kind for each value, footprint and order number, in the order of their first names, each part with its name and whether JLCPCB solders it; both lists leave the others out, and the order names them | "In the placement list" on, off, and both within a kind, also off for its first name; not fitted, not in the bill, without a place, without a name, `REF**`: not listed; a footprint without a component; no circuit; 201 of one kind; a turn that is no angle on a part that is left out | unit | R23, D125, A545, A548 |

## Specctra
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DSN-01 | a board | written for the router | outline, layers, pads, keep-outs, width and distance of each net; existing tracks as fixed; copper texts and logos as keep-out; a net with an area as a plane on that layer; only the chosen nets to route; components without a place left out and named | all nets; three nets | unit | R20, D38, A175 |
| T-DSN-02 | hostile references and net names | written and read back | none of them appears in the file, and every track is on its net | quotes; brackets; spaces; unicode | unit | R20 |
| T-DSN-03 | the router's result | read | the new tracks and vias in whole nanometres on their layers and nets, none twice | | unit | R20 |
| T-DSN-04 | a damaged result | read | ROUTER_BAD_RESULT, nothing taken over | cut off; unknown net; unknown layer; outside the board; far too large | unit | Q9 |

## RouterClient
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-ROUTER-01 | the real router and a demo board | two rounds run | each returns a result and the open connections, and the second goes on from the first | | contract | R20, D38, A141 |
| T-ROUTER-02 | a running round | it is stopped, or the program that started it dies | the router is gone within 2 s and its folder is removed, after a crash at the next start | | integration | Q9, D45, A144 |
| T-ROUTER-03 | a router that does not work | a round is started | ROUTER_UNAVAILABLE or ROUTER_FAILED with the reason | file missing; crash; no result; 10 s over its time | integration | Q9 |
| T-ROUTER-04 | the real router | its connections and files are watched | nothing leaves the computer, and nothing is written outside its folder | | integration | Q9, A10, A144 |

## RoutingJobs
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-ROUTE-01 | a running job | something is edited | whatever touches the board, its circuit or its outline is refused with BOARD_BUSY, everything else applies; progress is reported after each round | track; symbol; outline sketch; undo; whether the board is exported with others; another part; a second job gives ROUTER_BUSY | unit | D45, A145, A588 |
| T-ROUTE-02 | a running job | stopped | the last finished round is taken over as one undo step; in the first round nothing changes | by the user; by an agent | unit | D45, A141 |
| T-ROUTE-03 | a running job | nothing is left to do, three rounds bring nothing, or 10 minutes are over | it ends by itself and the result is taken over | | unit | A141 |
| T-ROUTE-04 | a result with pieces that break a rule | taken over | those pieces are left out, and the open connections are counted by allsmith after the areas are filled | too close; joins two nets; too narrow; pad that an area no longer reaches | unit | A142 |
| T-ROUTE-05 | a job | the router fails | in the first round: ROUTER_FAILED and nothing changed; later: the last result is taken over and the failure reported | | unit | Q9 |
| T-ROUTE-06 | a board that cannot be routed | a job is started | NOTHING_TO_ROUTE or NO_OUTLINE | all connected; no outline | unit | R20 |
| T-ROUTE-07 | an agent that has read revision 40 | it starts a job, and another part is changed meanwhile | the start is refused at any other revision; the result is taken over all the same, and can be read after the job has ended | ended between two calls | unit | D20, D45, A172 |
| T-ROUTE-08 | a job that an attached agent started | the agent's call or connection ends; its access is switched off | the job goes on; it ends like Stop | | unit | A173 |

## KicadFormat
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-KICAD-01 | KiCad's demo projects | read | every pin is on the same net as in KiCad's own netlist | nested sheets; one sheet used several times; buses; supply symbols; files of KiCad 8, 9 and 10 | contract | R25, D41, A153 |
| T-KICAD-02 | nested sheets | read | plain pages; a sheet used three times gives three pages with their own references | | unit | D41 |
| T-KICAD-03 | contents allsmith does not know | read | left out and listed with kind, number and place | teardrops; dimensions; pictures; own rules; hatched areas; other fonts | unit | D48, A127, A133, A164 |
| T-KICAD-04 | our documents | written, then opened by KiCad | it reads the same nets, copper and holes, and its check finds the same | board of D39's size; two circuits | contract | R25, Q10, A154 |
| T-KICAD-05 | our documents | written and read again | the same circuit and the same board | names at pins; drawn wires; every kind of item | unit | R25, Q10, A182 |
| T-KICAD-06 | a file that is not right | read | KICAD_UNREADABLE with file and line, or KICAD_VERSION with the version; nothing is taken over | cut off; 100,000 brackets deep; over 200 MB; KiCad 7; a future version; no KiCad file | unit | R25, A151 |
| T-KICAD-07 | a board with 12 layers, curved tracks and buried vias | read | all layers are there, the curves are straight pieces within 5 µm, the vias end where they did | | unit | A125, A127 |
| T-KICAD-08 | a board without a schematic | read | its components belong to the board alone and keep their nets | pads that share a net, although KiCad calls it unconnected | unit | A152 |
| T-KICAD-09 | a schematic and a board that differ | read | connections from the schematic, footprints from the board, each difference listed | net; footprint; component missing on one side | unit | A155 |
| T-KICAD-10 | names that clash | read | the same local name on two sheets gives two nets with the page's name in front; of two names on one net, KiCad's order decides | | unit | A118, A153 |
| T-KICAD-11 | a 3D shape with a path that leads elsewhere | read | it is not opened, and listed | `..`; absolute; network path | unit | R25, D36 |
| T-KICAD-12 | components and footprints with KiCad's marks | read | each mark is kept; accepted violations are listed and not taken over | not on the board; not in the bill of materials; not in the placement list; net tie; a plated hole that names only the outer layers has copper on all of them | unit | R25, A176 |
| T-KICAD-13 | KiCad's demo boards | read | each has one closed outline, with KiCad's surface within 1 mm² | ends up to 0.0035 mm apart; edge lines inside a footprint; cut-outs | contract | R25, A177 |
| T-KICAD-14 | a KiCad board whose vias leave out rings | read, and written again | each via keeps its setting, and KiCad sees rings on the layers where we do | everywhere; where joined; at the ends too; only at the ends | contract | R25, Q10, A254 |
| T-KICAD-26 | boards of KiCad with a stackup and without one | read | the copper of the outer and of the inner layers, without a stackup the usual one; where they differ among themselves the thinnest, and the list says so; what else the stackup says is listed only when KiCad would not assume it by itself | two layers; differing outside; differing inside; 0; above 1 mm; colour; finish; material; insulation of different thickness; insulation in two parts | unit | R25, D48, D122, A541 |
| T-KICAD-27 | our boards with usual, thick and thin copper, and KiCad's demo boards | saved and opened in KiCad; read by both | KiCad finds the same copper on every layer, and layers that add up to the board; it has nothing to remark. Of its demo boards both find the same | 2, 4 and 6 layers; a board that is hardly thicker than its copper | contract | R25, Q10, D122, A541 |

## PartLibrary
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-LIB-01 | the shipped library | searched | the best matches first, in pages, within 0.2 s | part name; two words; word from a description; nothing found | integration | R24, D36, A169 |
| T-LIB-02 | a symbol or footprint | asked for | all pins or pads with number, name and place, also when the symbol is derived from another | | unit | R24 |
| T-LIB-03 | a part of the project | the user adds it to the own library | another project finds it; a file with this name is replaced only when asked | | integration | D51, A148 |
| T-LIB-04 | an own library with a file that cannot be read | searched | the others are found, and the file is listed | damaged; other kind; no access | integration | A148 |
| T-LIB-05 | the name of a 3D shape | asked for | its STEP file from KiCad's folder; NOT_FOUND without KiCad or without the shape; never a file from elsewhere | variable of an older version; `.wrl` name; `..` | integration | D36, A149, A150 |
| T-LIB-06 | a missing or damaged library file | the program starts | everything else works, and a search says LIBRARY_UNAVAILABLE | | integration | R24 |
| T-LIB-07 | an agent | it uses the own library | reading and adding works; replacing gives NOT_ALLOWED | call; script | integration | D51, D62 |
| T-LIB-08 | a KiCad file with one symbol or footprint | it is taken into the project | it is there like a part of the library, as one undo step | by the user; by an agent, refused outside the project; file with several symbols | integration | R24, D46, A185 |

## PartMaker
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-MAKER-01 | a list of pins, pads and sizes | defined as a part | a symbol with every pin and a footprint with every pad and a courtyard; the numbers match | 2 pins; 144 pins; pad under the body; one number on several pads | unit | D46, A167, A246 |
| T-MAKER-02 | a list that contradicts itself | defined as a part | INVALID_ARGS naming the pin or pad | same pin number twice; pad without a size; pads of different numbers on top of each other; a pin without a pad | unit | D46, A167, A185, A246 |

## FlatView
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-FLAT-01 | a page | drawn | every symbol, wire, dot, name, mark and text once, each with its id | | unit | R15, R28 |
| T-FLAT-02 | a board | drawn with some of its layers | only these, in order; open connections as thin lines; components without a place beside the board | front; back; one inner layer | unit | R17, R28, A129 |
| T-FLAT-03 | a drawn board | one track is added | only the pieces of the scene with that layer are new | | unit | Q7 |
| T-FLAT-04 | a circuit with three pages | exported as PDF | three sheets in their size, with the text as it is; a box for a character that the font lacks | brackets; backslash; unicode | unit | R29, A158, A164 |
| T-FLAT-05 | a component on a page or a board | drawn | its name and its value each have an id of their own; a hidden one is not there | several units; footprint without a component | unit | R15, R18, A255 |

## CircuitUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-CIRCUITUI-01 | an open page | the user places, wires, names, moves, turns, deletes | matching commands, each action one undo step; a refusal leaves the page as the session reports it | every tool; Escape in the middle | unit | R15, D12 |
| T-CIRCUITUI-02 | a wire that would join two named nets | it is finished | the window asks which name stays; Cancel changes nothing | | unit | A118 |
| T-CIRCUITUI-03 | a problem in the list | clicked | its page opens and the place is shown | | unit | R16 |
| T-CIRCUITUI-04 | the name or value of a component on a page | dragged, turned, deleted, shown again, put back | matching commands, each one undo step; the component stays where it is | taken hold of between its letters | unit | R15, D12, A255, A257 |
| T-CIRCUITUI-05 | a web view whose scrolling answers with a promise | another page is opened, another result of the library is marked | the view goes on as before | tabs of the pages; results of the library | unit | R15, R24, F30 |

## BoardUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-BOARDUI-01 | a board | components are dragged, turned, flipped, locked | matching commands, one undo step for each drag; meanwhile only the component and its connection lines follow | several at once | unit | R18, D12, A183 |
| T-BOARDUI-02 | the track tool | the user moves, clicks, changes the layer, finishes | the preview follows and is red where it is too close; a click there lays nothing | | unit | R19, D44 |
| T-BOARDUI-03 | a running router | the board is shown | progress and Stop; editing is off, and on again afterwards | | unit | R20, D45 |
| T-BOARDUI-04 | areas, rules, layers, outline and texts | edited | matching commands; a refusal is shown at its field | mm; mil; inches | unit | R21, R22, D35, A165 |
| T-BOARDUI-05 | a violation in the list | clicked | the board shows its place, with the layers it is on | layer that was hidden | unit | R22 |
| T-BOARDUI-06 | a board with mistakes | the factory files are exported | the list of mistakes with "Export anyway" | | unit | R23, D49 |
| T-BOARDUI-07 | the name or value of a component on a board | dragged, turned, deleted, shown again, put back | matching commands, each one undo step; the component stays where it is | locked component; footprint without a component | unit | R18, D12, A255 |
| T-BOARDUI-08 | a board that is covered with copper | the user clicks or drags between the letters of a text, between the pads of a footprint, or beside them | the text, the footprint or the area is meant | text on the back; turned; moved; hidden layer; text over a footprint; area below a footprint; first corner of a new area, which gets the net below | unit | R18, D12, A257 |
| T-BOARDUI-09 | an open board | File > Export for JLCPCB is chosen and its list confirmed | the folder is asked for, and afterwards the window says where the files are, which components have no order number, and what to check on JLCPCB's page | mistakes on the board, with "Export anyway"; a folder that is refused: another one can be chosen; cancelled; all with a number | unit | R23, D12, D121, A535 |
| T-BOARDUI-17 | the settings of a board | the copper is chosen, outside or inside | it is sent, and everything else stays; the usual copper is shown for a board that says nothing | two layers: no inner copper; a value that is not on offer; refused | unit | R23, D122, D123, A540 |
| T-BOARDUI-18 | an open board | factory files or the files for JLCPCB are exported | the window says which copper to order, for JLCPCB as the weight to choose, and shows the 5 worst places that are too fine for it | two layers; four layers; nothing as thick; nothing too fine; one place; six places; thinner copper that would help, and that would not | unit | R23, D123, D124, A543, A544 |
| T-BOARDUI-19 | an open board | File > Export for JLCPCB is chosen | a list asks which parts JLCPCB solders: a line for each kind with its value, footprint, order number if it has one, and names; below it stands how many of them it solders, and which ones the user does | a kind that is ticked in part, and a click on it; all; none; no such parts: the folder at once; errors on the board come first, and "Export anyway" leads to the list, also with a double click, which ticks nothing there; the project changes meanwhile, also where a tick was taken back or the focus is; the board is deleted meanwhile | unit | R23, D12, D125, A545, A547 |
| T-BOARDUI-20 | that list | ticks are changed, and it is confirmed or cancelled | confirmed: exactly these parts change as one undo step, then the folder is asked for, and the message names the parts that the user solders; cancelled: nothing changes | nothing changed: no step; a footprint without a component; both together; an agent changes the same component at the same time; while the change waits nothing can be ticked; errors that turned up while the list was open; refused: the list stays and says why; cancelled while the change still waits, or at the folder: the choice stays, and no files are written; 20 and 21 names | unit | R23, R10, D125, A546, A548 |
| T-BOARDUI-21 | a project with boards | File > Export boards for JLCPCB, or as factory files, is chosen | a list with a tick for each board and one for all; a board says how many errors it has, and for JLCPCB how many of its parts that solders; below it stands how many folders or zip files there will be; the choice is one undo step, and both lists show it again | whatever is open; no board: the entries are off; errors in the circuit only; a board whose parts cannot be read, with the reason; an agent's change while the list is open; all; none; Cancel; refused: the list stays and says why | unit | R23, D12, D127, A587, A588 |
| T-BOARDUI-22 | that list for JLCPCB | "Parts…" beside a board is chosen | the list of its parts, which names the board; confirmed: these parts change as one undo step, and the list of the boards shows the new number; cancelled: nothing changes; the ticks of the boards are as before | two boards one after the other; refused: the list stays and says why; the board gets another name or is deleted meanwhile; a double click on "OK" presses nothing in the list below | unit | R23, D125, D128 |
| T-BOARDUI-23 | boards of which some have errors | they are exported together | one question names each board that has errors, with these; "Export anyway" exports all; "Show problems" leads to the first; "Cancel" writes nothing | one of three; two; errors in the circuit only; errors that turned up while the list was open; more errors than are shown | unit | R23, D49, A592 |
| T-BOARDUI-24 | several boards | their files are written | for JLCPCB one message with the folder and a section for each board: copper, places that are too fine, parts without a number, parts that the user solders; for factory files the number of boards, the folder, and which copper to order for which board | one board; two of the same name; the same copper for all; different copper; thinner copper that would help only some; another folder after a refused one, for the same boards; one that cannot be written after others; no folder; a board that cannot be made is named | unit | R23, D123, D124, A590, A591, A593 |

## LibraryUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-LIBRARYUI-01 | the library window | the user searches, looks, places | results with a preview; the chosen part follows the pointer on the page | name with markup, shown as text | unit | R24 |
| T-LIBRARYUI-02 | the table of pins and pads | a number is corrected | matching command; a refusal is shown at its field | | unit | D46 |
| T-LIBRARYUI-03 | a part of the project | "Add to own library" | it is listed there; an existing file is replaced only after a question | a symbol; a footprint; a component, from its details; a symbol whose simulation model goes along, or stays behind with the reason, because its components have different ones or it belongs to an older value | unit | D51, A148 |

## Session
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SESSION-20 | a circuit with a board | a component or a net changes | both change in one undo step, and undo brings both back | | unit | R10, R17, D42 |
| T-SESSION-21 | a change that would join two named nets | applied | NETS_WOULD_JOIN with both names, nothing changed; with the name that stays, it applies | wire; name wire; renaming; moved symbol | unit | A118 |
| T-SESSION-22 | a new track or via that breaks a rule | applied | RULE_BROKEN with item, measured and needed value, nothing changed | user; agent; inside a script; laid track made wider | unit | R19, D43, A135, A183 |
| T-SESSION-23 | a board with errors | factory files are exported | BOARD_HAS_PROBLEMS with the list, nothing written; with "anyway" they are written; warnings and accepted ones block nothing | open connection; too close; component without a place | unit | R23, D49, A131 |
| T-SESSION-24 | an agent | it accepts a violation | NOT_ALLOWED, nothing changed | call; script | unit | D53 |
| T-SESSION-25 | a change to a board | applied | the user's window has it before areas and check are done; an agent's reply and an export wait for them | | unit | A134, Q6 |
| T-SESSION-26 | a KiCad project | opened | circuit, board and parts arrive in one undo step with the list of what is missing; after an error nothing has changed | error in the last file | unit | R25, D48, A152 |
| T-SESSION-27 | a library part | used twice, then changed in the library | the project has one copy, and it stays as it was | | unit | R24, A147 |
| T-SESSION-28 | a board in an assembly | interference and bill of materials are asked for | its components are not compared with each other; a hit names the reference; unknown heights are listed; the board is one row | | integration | R26, D35, D47, A139, A140 |
| T-SESSION-29 | a board of D39's size | 1,000 changes | undo reaches back to the first, and memory grows by less than 500 MB | | integration | R10, A160 |
| T-SESSION-30 | an assembly with a board of D39's size | its project is opened | it can be used within 5 s | | integration | Q8 |
| T-SESSION-31 | a board without errors whose schematic has one | factory files are exported | BOARD_HAS_PROBLEMS with the error of the schematic | pin without a connection; warning, which blocks nothing | unit | R16, R23, A131 |
| T-SESSION-32 | a symbol or footprint with the same library name as one in the project | it is used | one copy when the content is the same, otherwise a second one with a number, and nothing that was there changes | library part; KiCad project | unit | R24, R25, A174 |
| T-SESSION-33 | a board in an assembly whose 3D shapes are still loading | interference is checked; STEP is exported | both wait up to 45 s, then use boxes and name those components; boxes of unknown height are not in the file | loaded in time; not loaded; no height | integration | R26, D47, A180 |
| T-SESSION-34 | a case around a board with 300 components | interference is checked | it finishes in several requests, none over 5 s, and an edit in between is not held up longer | | integration | R26, A179 |
| T-SESSION-35 | a view of one version of the project | the project changes meanwhile | the view goes on answering from its version, and a new one shows the change | a change; undo; a slow question about shapes | unit | Q6, D56 |
| T-SESSION-36 | the name or value of a component on a board | moved alone, or together with its component; flipped alone | one undo step, and it goes along once; alone it cannot be flipped, and nothing changes | locked component; component beside the board | unit | R10, R18, A255 |
| T-SESSION-45 | components, tracks and vias on a board | an agent moves them together | one undo step; a track that would break a rule there refuses all of it, and nothing changes; a user is still told to lay tracks again | locked component; router at work; stale revision | unit | R18, D43, A183, A272 |
| T-SESSION-46 | unsaved work | an agent saves with the revision it has read | saved and no longer dirty; with an older revision STALE_REVISION, and nothing is written | user changed something; files changed outside; disk full; without a window | unit | R34, D62, A276 |
| T-SESSION-47 | work that a crash has left | an agent restores it | restored as one undo step of the agent; it has no way to discard the work, and after a refusal all of it stays | files changed since; damaged; nothing to restore | unit | R34, D62, A278 |
| T-SESSION-89 | a board with a circuit | exported for JLCPCB | a folder with the three files, and the components without an order number are named; the document stays as it is | errors on the board: BOARD_HAS_PROBLEMS, and "anyway"; no outline; turn that is no angle; folder that is there already; an agent outside the project; disk full | unit | R23, D121, D49, A531, A534 |
| T-SESSION-90 | a board | exported as factory files and for JLCPCB | the reply names the copper to order, for JLCPCB also its weight and what is too fine; the files are written all the same, and no document changes | two layers; four layers; nothing as thick; nothing too fine; a part or circuit names no copper | unit | R23, D123, D124, A543, A544 |
| T-SESSION-91 | a board | the parts for JLCPCB are asked for, then exported | the kinds as they are in this version, and no document changes; the reply to the export names the parts that the user solders | errors on the board: BOARD_HAS_PROBLEMS, and "anyway"; no outline; a turn that is no angle; unknown board; everything left out: the files are still written | unit | R23, D125, A545, A547, A548 |
| T-SESSION-94 | several boards | they are exported at once | all of them at one revision; the reply says for each what to order; when one is refused, nothing is written | errors on two of three: BOARD_HAS_PROBLEMS with both and what is wrong; "anyway"; one without an outline: its name; one that does not exist; one folder that cannot be replaced: the others are untouched; one refused only while writing: what is written already; asked beforehand: the same refusals, nothing written | unit | R23, D49, D127, A590, A591, A592 |

## AssemblySolver
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-JOINT-05 | a joint at a hole or edge of a board | the board changes | the joint keeps to the same hole, and is marked when that is gone | mounting hole; edge from a sketch; edge from KiCad | unit | R26, D14 |

## DrawingEngine
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRAW-07 | a view of an assembly with a board | rendered | the plate and the boxes of its components | | unit | R26, A140 |

## DrawingExporter
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRAWEXP-04 | a sheet with views, dimensions and a title block | drawn as a flat scene | the same lines, dashes and texts as in the PDF, at the same places | hidden lines; hatch; long title; signs such as ⌀, ° and ±; empty sheet | unit | R32, A270 |

## KernelWorker
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-WORKER-09 | a STEP file with colours | read, then loaded from its prepared form | the same volume and the same colour of every face, and the second time at least ten times faster | | integration | R26, Q8 |
| T-WORKER-10 | a prepared form that is damaged or from another version | loaded | an error, and the next request works | cut off; random; other version | integration | Q1 |
| T-WORKER-11 | bodies in groups | interference is checked | only bodies of different groups are compared | | integration | A139 |

## OcctBridge
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-OCCT-03 | bytes that are no shape | read as STEP with colours or as a prepared form | `Err`, process alive | empty; random | integration | Q1 |

## ProjectStore
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-STORE-11 | documents | saved as a KiCad folder | all files or none; an existing folder stays unless overwriting is asked for, and always when KiCad itself wrote a file in it | failure in the middle; agent path outside the project; folder that was opened before | integration | R25, A13, A19, A154, A171 |
| T-STORE-12 | a journal over 64 MB | the next change | it starts again with the current state, and a crash at any moment loses nothing | crash before, between and after the files change | integration | Q1, A161 |
| T-STORE-13 | the prepared 3D shapes | missing, damaged or deleted | they are made again, and never count as changed outside | | integration | A138 |
| T-STORE-14 | a folder that an export would replace | it is checked beforehand | the same answer as writing would give while no other program has its files open, and nothing changes | not there; empty; as we wrote it; a file added, changed or taken away; not to be replaced; a file instead of a folder | integration | A224, A590 |

## Renderer
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-RENDER-07 | the flat scene of a board of D39's size | panned, zoomed, dragged | at least 60 fps on the reference GPU | WebGPU; WebGL2 | integration | Q7 |
| T-RENDER-08 | 300 components from 40 shapes | drawn | each in its place with the colours of its faces; every shape is held once | | integration | R26 |
| T-RENDER-09 | items on top of each other | picked | the uppermost of the visible layers; near a thin line, the line | | integration | R15, R19 |
| T-RENDER-10 | a flat scene that is not right | uploaded | rejected, no panic | index out of range; NaN; empty | unit | R28, Q1 |

## AgentTools
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-TOOLS-08 | the tools that read and edit circuits and boards, with valid input | called | they run as the agent and return the new revision with the problems of circuit and board | every kind of edit | unit | R27 |
| T-TOOLS-09 | invalid input | called | INVALID_ARGS, session untouched | no base revision; unknown field; NaN; 10,001 edits | unit | R27, D20 |
| T-TOOLS-10 | a circuit or board with 2,000 components | read | pages below 25,000 tokens, each says how to get the next | components; nets; tracks; pads | unit | R27, A166 |
| T-TOOLS-11 | a long routing job | `route_board` is called | it returns within 45 s with the job's name, state and open connections; a call with that name waits on or stops it; a script cannot call it | | unit | R20, R27, D15, A146, A172 |
| T-TOOLS-12 | a path outside the project | an agent opens a KiCad project there | PATH_OUTSIDE_PROJECT, nothing read | `..`; absolute; network path; link inside the project | unit | R27, A19 |
| T-TOOLS-13 | a script | it uses the new tools | it can read and edit circuits and boards as one undo step, but not open KiCad projects, export or take pictures | | unit | R27, D15 |
| T-TOOLS-14 | a page or a board | `render_sheet` is called | a PNG of the current revision | chosen layers; with and without the app | unit | R28 |
| T-TOOLS-15 | a board and a case | an agent puts the board into an assembly, joins it at a hole, enters a height and checks | each works as for a part; the reply lists overlaps and unknown heights by reference | hole; edge; height of a footprint | unit | R26, R27 |
| T-TOOLS-16 | names and values of components, vias without rings | an agent reads and changes them | it sees where they are, and can move, turn, hide and put back the texts, and choose the rings of a via | page; board | unit | R27, A254, A255 |
| T-TOOLS-27 | a log | `get_log` is called | the latest entries, oldest first, an entry of several lines as one; no path outside the project, whatever its form | only warnings; the run before; 500 entries; more than fit in a reply; quoted path, network path, path with spaces, one inside the project; no log | unit | R32, A269 |
| T-TOOLS-28 | a project in the app and in a server without a window | `app_info` is called | where it runs, the project's folder, whether work is unsaved, safe from a crash or waiting to be restored, and what the router does | job of the user; job of an agent; finished job; none | unit | R32, D61 |
| T-TOOLS-29 | a drawing, a symbol, a footprint | `render_sheet` is called | a PNG of it; the project's copy when that is asked for | unit 2 of a symbol; corrected copy; unknown name; empty drawing; view that fails | unit | R32, A270, A271 |
| T-TOOLS-30 | a component that is not on the board, not in the bill of materials or not in the placement list; a corrected part of the library | read | the reply says so; the corrected numbers are there when the project's copy is asked for | all three at once; none; a second copy | unit | R32, A271 |
| T-TOOLS-31 | several things on a board | `edit_board` moves, turns or flips them together | they keep their places to each other, in one undo step with the other edits; the refusal names the edit | components by reference; items; tracks and vias; names twice; nothing named; pad | unit | R27, D61, A272 |
| T-TOOLS-32 | a track, via, area, keep-out, text or drawing on a board | `edit_board` changes it | only what is given changes and the item keeps its name; what breaks a rule is refused | net; layer; width; outline; words; an item of another kind; unknown item; several at once | unit | R27, D61, A272 |
| T-TOOLS-33 | the app and a server without a window | the tools for the window are called | they reach the window with what was asked and hand back its answer or its refusal; without a window NOT_IN_APP | document; item; feature; place; user busy; silent | unit | R32, R33, A273, A275 |
| T-TOOLS-34 | projects of an app that is played | the tools for projects are called | those that lead to another project ask the app once with what was given, and give NOT_IN_APP inside one project; saving and restoring go to the session, and without a window saving says that all is saved; a script reaches none | save; create; open; reload; close; restore | unit | R34, D62, A277 |
| T-TOOLS-35 | a part of the project | an agent adds it to the own library | it is there, a symbol with its own footprint; one with that name is never replaced | the same content; other content; unknown part; a component by its reference, also one that several circuits have | unit | R34, D62 |
| T-TOOLS-78 | a board | an agent exports it with `jlcpcb` | the reply names the folder and how many components have no order number, with the first of them; a refusal says why | none without a number; errors on the board; a turn that is no angle; a circuit instead of a board | unit | R23, R27, D121, A535 |
| T-TOOLS-79 | a board | an agent reads it, sets its copper and exports it | `get_board` names the copper outside, and inside when there are inner layers; `set_layers` keeps what is left out; `export_file` names the copper to order, and for JLCPCB what is too fine, at most 20 places | 35 instead of 0.035: refused with the field; nothing as thick; 21 places | unit | R23, R27, D122, D123, D124, A544 |
| T-TOOLS-80 | a board | an agent takes components out of the placement list and exports with `jlcpcb` | the reply names how many parts the user solders, with the first of them; without such parts it says nothing about them | one; none; put back again; a component that is not fitted | unit | R23, R27, D125, A549 |
| T-TOOLS-82 | a project with boards | an agent leaves some out of the export, and puts them back | `get_model` and `get_board` show it at those that are left out, and nowhere else | parts and boards in one call; a revision that is out of date; one that does not exist | unit | R23, R27, D127, A594 |

## McpServer
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-MCP-06 | a headless server with a running job | its client goes away | the last finished round is saved and the router is gone | in the first round | integration | A145, Q9 |
| T-MCP-11 | a server without a window | `get_log`, `app_info` and a tool for the window are called | its own latest log and state; NOT_IN_APP for the last; stdout holds only MCP | more than 256 KB of log | integration | R32, A269 |

## McpHandler
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-HANDLER-01 | tools that are played | a client lists and calls them | each has its schema and hints; results arrive as text or picture, errors with code, message and details | no arguments; unknown tool; a tool that panics, and the next call | unit | R11, R31 |
| T-HANDLER-02 | a call that runs | the client cancels it | the tool is told | | unit | R11, D58 |

## AgentPort
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-PORT-01 | an open port | clients of each protocol version use a tool | each gets its answer and no session; a single request works without a handshake | 2024-11-05; 2025-03-26; 2025-06-18; 2025-11-25; 2026-07-28; several at once | integration | R31, D58 |
| T-PORT-02 | an open port | a request comes without the right key | 401 before its body is sent, and the server behind the port hears nothing of it; with the key, the server does not get to see it | none; wrong; cut off; longer; in capital letters; sent twice; another scheme | integration | Q11, A259 |
| T-PORT-03 | a web page that knows the key | it sends a request | 403 | origin is another site, the port itself or `null`; foreign, missing and doubled host name; preflight | integration | Q11, A259 |
| T-PORT-04 | an open port | someone connects to another address of this computer | nobody answers | its address in the network; IPv6 | integration | Q11, A258 |
| T-PORT-05 | a request that makes no sense | it arrives | an error, and the port goes on working | over 32 MB; no JSON; nested too deep; other path; GET; DELETE; half a head; no HTTP | integration | R31, A262 |
| T-PORT-06 | a call that runs | the client hangs up; the port is closed | the call is cancelled, and the port is closed at once | | integration | D58, A261 |
| T-PORT-07 | a number that is taken | the port is opened there | TAKEN with the number; it works as soon as the number is free, also right after closing a port with clients | | integration | A260 |
| T-PORT-08 | as many connections as are allowed | one more arrives; one stays silent | the one waits for its turn; the other is closed after its time | | integration | A262 |
| T-PORT-09 | keys | made, read, compared, printed | 64 hex digits, never the same twice; only such a text is read as a key; what is printed for a log does not show it | empty; too short; other characters | unit | Q11, A259 |

## AppShell
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-SHELL-06 | an open project with a large board | a part is changed; a track is added | the window gets only the changed document and the changed pieces of the scene | | integration | Q6, Q7 |
| T-SHELL-07 | a running router | the project is left | the question about unsaved work; "Save" keeps the last finished round | window closed; other project opened; reloaded; each with save, discard and cancel | integration | A145, A173 |
| T-SHELL-08 | an installed version whose router has files that the new one lacks | the installer runs over it | the router's folder holds only the new files; the user's own files stay | the user cancels because allsmith is running, and nothing is gone; a folder with this name that is not ours | integration | R20, A256 |
| T-SHELL-09 | the switch of the port | it is used | the port is open only while it and agent access are on; closed on the first run and after unreadable settings; open again at the next start, also without a project | another number; one out of range; a taken one; settings that cannot be saved; a second window | integration | R31, Q11, A258, A260 |
| T-SHELL-10 | an open port | projects are opened, changed and closed | calls work on the project that is open, and are told when there is none; a revision from another project is refused; a call that runs is cancelled when its project is closed | the program gives up while its call runs | integration | R14, A261 |
| T-SHELL-11 | the key of the port | made, kept and replaced | the same after a restart; the old one is refused at once; it stands in its own file and in the answer to the settings, nowhere else | file missing; damaged; cannot be written | integration | Q11, A259 |
| T-SHELL-12 | an open project | the view is split, another pane is used, a divider is dragged, a pane is closed | each pane shows its own document and follows changes; tabs, toolbar, side panels, tools and selection belong to the active one; a pane keeps its camera when others come and go | the same document twice; the document of a watched pane is deleted; four panes; the active one is closed; a tool in the hand; an open sketch; the camera of a watched pane is moved; another project | unit | D60, A264, A265, A266, A267 |
| T-SHELL-23 | the folder of the log | the app starts again | the earlier log is kept under another name, the one before it is gone | first run; a file that cannot be moved; a second window | integration | R32, A269 |
| T-SHELL-24 | a question to the window | it answers, refuses, stays silent, or answers twice or too late | the answer or WINDOW_SILENT after its time; a late or foreign answer changes nothing | two questions at once; the project is closed meanwhile | integration | R32, R33, A275 |
| T-SHELL-25 | the port and a chosen folder | an agent creates, opens, reloads and closes projects | it reaches only projects that were open before and those directly in the folder; the next call works on the new one; with unsaved work nothing happens | no folder chosen; path; `..`; reserved name; link to elsewhere; name that is taken; a folder that is no project; a KiCad project; router at work; agent access switched off meanwhile | integration | R34, D62, A277 |
| T-SHELL-53 | boards with any names | their folders and zip files are named | names that Windows allows, each only once; a board keeps its name whichever others are exported | the same name; names that differ only in case | unit | R23, A589 |
| T-SHELL-54 | a folder with exported boards and other files | boards are exported into it | everything else stays; what has the same names is asked about once; with errors on a board the question about them comes before the folder | for JLCPCB; as factory files; a folder into which somebody else has written: nothing is replaced at all; a file that another program has open: what is written already is told; errors that turn up only after the folder was picked | integration | R23, D49, A589, A590, A592 |

## PanelsUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-PANEL-05 | a project with circuits, boards, symbols and footprints | the tree is shown in each mode | only the documents of that mode, symbols with the circuits and footprints with the boards | | unit | R15, R17, D59 |
| T-PANEL-06 | an assembly | a board is added, interference is checked, a height is entered | matching commands; unknown heights are listed next to the overlaps | | unit | R26, D47 |
| T-PANEL-07 | a circuit or board with problems | the tree and the list are shown | it is marked in the tree and on the tab of its mode; the list gives rule, place and severity, with accepted ones apart | errors; warnings; none | unit | R16, R22, D53 |
| T-PANEL-08 | a problem in the list | the user accepts it | a note is needed; it can be taken back | circuit; board | unit | D53 |
| T-PANEL-09 | a KiCad project | opened from the menu or the start page | the documents are shown, and a list of what was left out and where schematic and board differ | nothing left out; refused with the reason | unit | R25, D48, A152 |
| T-PANEL-10 | a circuit and a board | saved as KiCad; exported as PDF; the folders for library and 3D shapes are changed | matching calls; a folder that is refused is named with the reason | | unit | R25, R29, A149, A171 |
| T-PANEL-11 | the settings | the port is opened, gets another number, gets a new key | matching calls; the text for Claude Code, Codex and other programs can be copied; what went wrong stands beside it | number out of range; number taken; a number typed right before the switch is used; agents not let in | unit | R31, A258, A263 |
| T-PANEL-12 | a project with several kinds of documents | a tab is clicked | what was open last in that mode is open again, otherwise its first document; the tab follows whatever is opened elsewhere | nothing in the mode; the last one deleted; an agent's change while the mode is empty; another project | unit | D59 |
| T-PANEL-13 | a circuit or a board | something is selected in the picture or in the list on the left | the list stays and marks the component; its details are on the right | nothing selected; a pin or pad alone; filter; locked while the router works | unit | D59, A268 |
| T-PANEL-21 | a question of an agent to the window | what is open, or something to show | the panes with their documents and what is selected; the document is opened, the item selected and brought into view; refused while the user is busy | each kind of document; item that is gone; feature; page of a circuit; hidden layer; sketch, form, tool in the hand, open question; settings open | unit | R32, R33, A273, A274 |
| T-PANEL-22 | the settings; an agent on the port | the folder for agents' projects is chosen and given up; the agent switches the project or restores work | matching calls, and without a folder it says that agents can create none; the window shows the project that is open now, and its question about restoring goes away | the user opens one at the same moment; the same folder again | unit | R34, A277 |

## DrawingUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-DRAWUI-02 | a drawing | a view in the list on the left is clicked | it is selected on the sheet and its details are shown; one that cannot be drawn is marked with the reason | no views; while a tool is open; the selected one is deleted | unit | D59, A268 |

## ViewportUI
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-VIEW-04 | a board in an assembly | a component is clicked | its reference and value are shown; of a simple body it is said that it is made up ([D134](part-shapes.md)) | | unit | R26, D47 |

## Structure
| ID | Given | When | Then | Probes | Level | Covers |
|---|---|---|---|---|---|---|
| T-ARCH-01 | the workspace | the dependencies of each crate are read | only those that the design allows, and each of these is in use | | unit | D56 |
| T-ARCH-02 | the folders under `crates` in their order | the dependencies are read | a crate uses only its own folder and those below it | | unit | D56 |
| T-ARCH-03 | tests that the quick run leaves out | their reasons are read | each says in an agreed form why it is left out | slow; needs a program; not a test; pending | unit | D56 |
| T-ARCH-04 | the source files of the window | their imports are read | a feature is used through its index, and the app that is played uses nothing of the window | | unit | D56 |
| T-ARCH-05 | the code maps of both designs | their paths are looked up | each of them exists, and no crate is missing | | unit | D56 |
| T-CURVE-01 | a curve | cut into straight pieces by the one rule | they deviate by at most 5 µm, whether they lie inside the curve or around it | radius 1 µm; 0.1 mm; 500 mm; a full circle; a short piece | unit | A126, D56 |

## Cross-component
| ID | Seam / flow | Given | When | Then | Level | Covers |
|---|---|---|---|---|---|---|
| T-SEAM-29 | S29 | real documents | a circuit is added, edited, written, read; one edit is refused | the same project again; the refused edit changed nothing | integration | R9, R15 |
| T-SEAM-30 | S30, S31, S32 | the real builder | components are added and connected | the state of circuit and board belongs to this change | integration | R15, R17 |
| T-SEAM-31 | S42, S43, S44 | the shipped library | "add two resistors and connect them" | copied, placed and connected in one change | integration | R24, D40 |
| T-SEAM-32 | S55 | the real session | a page and a board are asked for | their scenes at the current revision | integration | R28 |
| T-SEAM-33 | S66, S68 | the WASM build | a flat scene is loaded, the pointer is over an item | it is drawn in the canvas and picked | integration | R15, R19 |
| T-SEAM-34 | S53 | the real store | factory files are exported, and the files for JLCPCB; the disk fails | the zip file and the folder are there; after the failure nothing is | integration | R23, Q5 |
| T-SEAM-35 | S45 | a demo project of KiCad | opened | its documents arrive as one change | integration | R25 |
| T-SEAM-36 | S40, S41 | one sketch | used as outline of a board and extruded as a part | both have the same loops | integration | D35 |
| T-SEAM-37 | S51, S52, S72 | the real worker | a board with components is put into an assembly | plate and shapes are shown and measured | integration | R26 |
| T-SEAM-38 | S36, S37, S38, S39 | a board with a filled area | a foreign track is laid through the area | the area gives way, and the list of problems fits | integration | R21, R22 |
| T-SEAM-39 | S33, S34, S35 | a circuit with a routed board | a net is renamed, a component deleted | nets, list of problems and board follow in one change | integration | R16, D42 |
| T-SEAM-40 | S47, S48 | the track tool | a previewed track is laid | the same pieces; refused exactly where the preview was red | integration | R19, D44 |
| T-SEAM-41 | S56 | a real session | a job is started and ends | the board is locked meanwhile, and the result is one change | integration | D45 |
| T-SEAM-42 | S57, S58, S59 | the real router | a demo board without tracks is routed for two rounds, or until nothing is left | most connections are closed, and KiCad's check finds no wrong distance in what was taken over | contract | R20, D38, A142 |
| T-SEAM-43 | S49 | a real session | a placement is asked for | it is applied as one undo step | integration | R30, D52 |
| T-SEAM-44 | S60 | agent and router | `route_board` starts, waits, stops | state and result reach the agent | integration | R20, R27 |
| T-SEAM-45 | S62 | app and router | started and stopped in the window | progress events arrive | integration | R20 |
| T-SEAM-46 | S63, S69, S70 | the running app | the user searches the library | results and preview arrive | integration | R24 |
| T-SEAM-47 | S65 | the running app | a wire is drawn | the page updates | integration | R15 |
| T-SEAM-48 | S67 | the running app | a component is dragged | board, open connections and list of problems update | integration | R18 |
| T-SEAM-49 | S75 | a real session | an agent describes a part and adds a component with it | symbol and footprint are in the project as one undo step, and the component has both | integration | R24, D46 |
| T-SEAM-50 | S77, S78 | the real tools | the same questions go to `cad-mcp` and to the port | the same tools, instructions, results and errors | integration | R11, R31 |
| T-SEAM-51 | S79, S80 | the app without its window | one agent comes over the port, one over the pipe, and the user edits as well | each change is one undo step; a revision that is out of date is refused on both ways | integration | R14, R31 |
| T-SEAM-69 | S82 | the app without its window, with its real log | an agent reads the log and the state over port and pipe | the call just made is in it, and neither the key nor a path outside the project | integration | R32, Q11 |
| T-SEAM-70 | S82 | the app without its window, and its port | an agent creates a project, adds a part, saves, opens the first one again | both projects are on disk as they should be, and each change went to the project that was open | integration | R34, D62 |
| T-E2E-08 | headless agent | an empty folder | it takes two resistors from the library, connects both pins, makes a board with an outline, places both, lays the two tracks, exports | the files are saved, the package holds the tracks, and the app shows schematic and board | e2e | R15, R17, R23, R27 |
| T-E2E-09 | KiCad board in a case | a demo project and a case | opened, put into an assembly, checked | the overlap names component and case | e2e | R25, R26 |
| T-E2E-10 | user and agent | a routed board is open in the app | the agent deletes a component of the schematic, the user undoes it | the board follows both times | e2e | R10, R17, R27 |
| T-E2E-11 | agent from circuit to copper | a circuit of 30 components | arrange, route, stop, undo, route again, check | connections close, and each step is one undo step | e2e | R20, R30, R27 |
| T-E2E-12 | user alone | an empty project | draws a small circuit, places it, lays tracks, checks, exports | the package is written without "anyway" | e2e | R15, R18, R19, R22, R23 |
| T-E2E-13 | crash while routing | unsaved work and a running job | the app is killed and opened again | the work before the job is offered again, and no router is left running | e2e | Q1, Q9 |
| T-E2E-14 | installed and portable version | a computer folder without the sources | T-E2E-08 is run from there | library, router and their licences are there and work | e2e | R24, A97 |
| T-E2E-15 | the real window in the real app | a project is open | a component is moved in the window, then undone | the picture follows both times, and the console shows no error | e2e | R18, D56 |
| T-E2E-16 | the real window in the real app | the port is opened in the settings | a program that only knows HTTP adds a part with the address and key shown there | the window shows the part, and undo in the window takes it back | e2e | R31, D58 |
| T-E2E-28 | the real window in the real app | a project is open | an agent opens a board there, selects a component, asks what is selected and takes a picture | the window shows it, the answer names it, and the picture is that of the window; none while the settings are open | e2e | R32, R33, A274 |
