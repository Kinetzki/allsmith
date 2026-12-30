# allsmith: evidence and tables for the new tools

**As of:** 2026-12-30 · Belongs to the design [more tools for parts, drawings and boards](more-tools.md)

Eight searches and three rounds of trials stand behind the design. Votes are thumbs-up in public trackers, counted on 2026-12-30. Papers are from arXiv; numbers that were read off their charts are rounded. Texts of ISO, IEC and IPC are sold, so only public copies, excerpts and quotes were read. Where a number is my own judgement, it says so.

## 1. What people ask for and use

| Finding | Source |
|---|---|
| Named numbers: most wished in SolveSpace, 36 votes. In FreeCAD renaming them has 21 | [SolveSpace](https://github.com/solvespace/solvespace/issues/77), [FreeCAD](https://github.com/FreeCAD/FreeCAD/issues/16222) |
| Of tasks in which an agent makes a part and then changes it, 41.5 % scored nothing, against 22.6 % for making only | [Parametric CAD Bench](https://arxiv.org/abs/2611.02659) |
| Kinds of parts that agents got wholly wrong: 83 to 96 % had the right shape in the wrong place | [BenchCAD 2.0](https://benchcad.com/blog/benchcad-2.html) |
| Agents that had to measure first were wrong without noticing in 3.2 % of cases, otherwise in 14.1 % | [Done Is Not Correct](https://arxiv.org/abs/2611.10063) |
| 242,606 parts made in SolidWorks: planes 287,072 times, holes by table 241,883, chamfers 136,684, fillets 82,064, mirrors 26,543 | [SldprtNet](https://arxiv.org/abs/2603.13098) |
| 15 million sketches: taken-over edges are 9.7 % of all rules, mirrored ones 5.5 % | [SketchGraphs](https://arxiv.org/abs/2007.08506) |
| 8,625 designs: 34 % of dimensions are diameters, 8 % radii | [Fusion 360 Gallery](https://arxiv.org/abs/2010.02392) |
| Taken-over edges have to work as outline, 10 votes, and be assignable again, 7 | [FreeCAD 1](https://github.com/FreeCAD/FreeCAD/issues/10043), [2](https://github.com/FreeCAD/FreeCAD/issues/20115) |
| Threads: the first wish at Shapr3D, 370 likes. Printed ones are often too tight | [Shapr3D](https://discourse.shapr3d.com/c/feature-requests/27/l/top?period=all), [Autodesk](https://forums.autodesk.com/t5/fusion-support-forum/help-with-thread-clearance-for-3d-printing/td-p/14092787) |
| Text: 393 votes at Autodesk, 17 at FreeCAD | [Autodesk](https://forums.autodesk.com/t5/fusion-360-ideastation-archived/more-advanced-text-features/idi-p/5408193), [FreeCAD](https://github.com/FreeCAD/FreeCAD/issues/12944) |
| Section in the 3D view: 21 votes at FreeCAD | [FreeCAD](https://github.com/FreeCAD/FreeCAD/issues/5570) |
| Exchanging a part with its joints: built in Onshape after many votes | [Onshape](https://cad.onshape.com/help/Content/Assembly/replace_instance.htm) |
| Repeating parts in assemblies: 9 votes, the most for an assembly tool of FreeCAD | [FreeCAD](https://github.com/FreeCAD/FreeCAD/issues/14122) |
| Boards: stitching 106 votes, currents and voltage drop 96, wide tracks into small pads 62, repeating a layout 55, clean-up 34 | [2082](https://gitlab.com/kicad/code/kicad/-/issues/2082), [8398](https://gitlab.com/kicad/code/kicad/-/issues/8398), [8027](https://gitlab.com/kicad/code/kicad/-/issues/8027), [1998](https://gitlab.com/kicad/code/kicad/-/issues/1998), [9834](https://gitlab.com/kicad/code/kicad/-/issues/9834) |
| Downloads of add-ons for KiCad: placing in patterns 124,000, repeating a layout 109,000, stitching 63,000 and 54,000 | [Place Footprints](https://github.com/MitjaNemec/PlaceFootprints), [Replicate Layout](https://github.com/MitjaNemec/ReplicateLayout), [Action Scripts](https://github.com/jsreynaud/kicad-action-scripts), [Via Patterns](https://github.com/adamws/kicad-via-patterns) |
| Several boards in one project, compared at their plugs: 36 votes | [15272](https://gitlab.com/kicad/code/kicad/-/issues/15272), [Altium](https://www.altium.com/documentation/altium-designer/multi-board-design/logical-system/validating) |
| 127 boards by agents that had passed the rule check: 44 % failed physically, 30.7 % because a track cuts the ground | [PrimePCB](https://arxiv.org/abs/2612.31262) |
| A board by an agent: warnings about the print went from 47 to 2 with a script | [JLCPCB](https://jlcpcb.com/blog/kicad-mcp-how-to-design-a-pcb-with-claude-code) |

**Asked for, but not planned:** sheet metal and CAM (non-goals); panels, 273,000 downloads of [KiKit](https://github.com/yaqwsx/KiKit); differential pairs; variants of a circuit, [143 votes](https://gitlab.com/kicad/code/kicad/-/issues/2131). The last one is the first candidate for a plan of its own.

**Looked for, not found:** which commands users of Fusion, Onshape or SolidWorks press most; a survey of what people who print need; a measured series of printed fits; votes for vias under pads.

## 2. Trials with the installed OCCT 8.0.2

Done in OCCT's own test console, without compiling anything. "Valid" is the result of `checkshape`.

| Trial | Result |
|---|---|
| Real threads, cut as a groove along a spiral that begins one pitch before the end | valid for M3×0.5×10, M6×1×20, M20×2.5×40, M42×4.5×30 in 0.6 to 1.1 s, M10×1.5×40 in 1.6 s, M30×3.5×100 in 1.9 s, M5×0.8×50 in 3.7 s, M5×0.8×100 (125 turns) in 7.4 s. Inside, M6×12: 0.8 s |
| The same sweep added instead of cut, or begun at the end of the shaft | invalid or without a result |
| Text of 14 letters, 5 mm high | engraved 0.79 s, raised 0.84 s, valid |
| A hollow box split by a plane | 4 ms, valid |
| Chamfer of 1 × 3 mm, and of 2 mm at 30° | 3 to 5 ms, valid |
| Walls of 2 mm outward and inward | 11 to 18 ms, valid |
| The whole racing drone, 252 bodies and 5,754 faces, front view | exact lines 19.9 s, lines from triangles 0.78 s, meshing 1.15 s |
| A bolt with 20 real turns | exact lines 0.34 s from the side, 12.1 s along its axis |

What OCCT's documents and tests say, and what follows: distances of some bodies took minutes, so bodies are narrowed down on triangles first ([thread](https://occt3d.com/dev/content/performance-issues-brepextremadistshapeshape/index.html)); its offset of open lines fails 11 of 23 of its own tests, so allsmith offsets lines and arcs itself; exact hidden lines cannot be stopped and use one core ([study](https://quaoar.su/files/papers/cascade/HLR_ComparativeStudy_2021-02-28.pdf)).

## 3. Drawings

| What | Rule | Source |
|---|---|---|
| Hole callout | count, `×`, a space; ⌀ ↧ ⌴ ⌵ stand directly before the value; the leader points at the middle of the hole | [ISO 129-1](https://cdn.standards.iteh.ai/samples/64007/ddfb62a2d7ed4df2a1ac36962279cb2e/ISO-129-1-2018.pdf), [15786](https://cdn.standards.iteh.ai/samples/42099/c9b22ce0e73d447eb981a508786ba1fc/ISO-15786-2008.pdf) |
| Two deviations | one above the other, each with its sign except 0 | ISO 129-1 |
| General tolerance | `ISO 2768-m` at the title block. The part for sizes is followed by an edition of 2026 | [2768-1](https://law.resource.org/pub/in/bis/S01/is.2102.1.1993.pdf), [22081](https://cdn.standards.iteh.ai/samples/iso/iso-22081-2021/cfd493708cd342729c2888275212365f/iso-22081-2021.pdf) |
| Threads | seen along the axis three quarters of a circle, open at the upper right | [ISO 6410-1](https://cdn.standards.iteh.ai/samples/12750/07f99becf07a454ab9fece84a0dce861/ISO-6410-1-1993.pdf) |
| Lines | hidden and smooth edges narrow, half the width of the outline. Views should do without hidden lines where they can | [128-2](https://cdn.standards.iteh.ai/samples/69129/cdf81424277f467f8bb02d94e97cd197/ISO-128-2-2020.pdf), [128-3](https://cdn.standards.iteh.ai/samples/83356/d1819f3aabb74441890b2302a24a4cb6/ISO-128-3-2022.pdf) |
| Leaders | an arrow on an outline, a dot inside a face; they never cross | [128-22](https://cdn.standards.iteh.ai/samples/29094/8ae3632c00ce42db8913a415df21f24b/ISO-128-22-1999.pdf) |
| Surface mark | two legs at 60°, a bar for "material removed", a circle for "not removed" | [1302](https://cdn.standards.iteh.ai/samples/28089/bbc16b31517b4ce1b405039b3906eee8/ISO-1302-2002.pdf), [sizes](https://law.resource.org/pub/in/bis/S01/is.10719.1983.pdf) |
| Numbers and parts list | equal circles outside of the part, one number for equal parts; the list's heading joins the title block | [6433](https://cdn.standards.iteh.ai/samples/51527/d4eaa720fb0448bea2952817ce24d508/ISO-6433-2012.pdf), [7573](https://cdn.standards.iteh.ai/samples/43883/2e81effe1cb7450b9cb2b31710cc6107/ISO-7573-2008.pdf) |

**Fits** in µm, upper and lower, by size in mm ("above … up to"). From [IS 919-2](https://law.resource.org/pub/in/bis/S01/is.919.2.1993.pdf) and, where its pages are pictures (g6, p6, most of s6), [isofits](https://github.com/parkergreene/isofits), compared with [FreeCAD's table](https://github.com/FreeCAD/FreeCAD/blob/main/src/Mod/TechDraw/TechDrawTools/TaskHoleShaftFit.py). p6 up to 3 mm was not found in a readable source: it is not offered.

| | –3 | –6 | –10 | –18 | –30 | –50 | –80 | –120 |
|---|---|---|---|---|---|---|---|---|
| H7 | 10/0 | 12/0 | 15/0 | 18/0 | 21/0 | 25/0 | 30/0 | 35/0 |
| H8 | 14/0 | 18/0 | 22/0 | 27/0 | 33/0 | 39/0 | 46/0 | 54/0 |
| f7 | −6/−16 | −10/−22 | −13/−28 | −16/−34 | −20/−41 | −25/−50 | −30/−60 | −36/−71 |
| g6 | −2/−8 | −4/−12 | −5/−14 | −6/−17 | −7/−20 | −9/−25 | −10/−29 | −12/−34 |
| h6 | 0/−6 | 0/−8 | 0/−9 | 0/−11 | 0/−13 | 0/−16 | 0/−19 | 0/−22 |
| k6 | 6/0 | 9/1 | 10/1 | 12/1 | 15/2 | 18/2 | 21/2 | 25/3 |
| n6 | 10/4 | 16/8 | 19/10 | 23/12 | 28/15 | 33/17 | 39/20 | 45/23 |
| p6 | | 20/12 | 24/15 | 29/18 | 35/22 | 42/26 | 51/32 | 59/37 |
| s6 | 20/14 | 27/19 | 32/23 | 39/28 | 48/35 | 59/43 | 72/53, above 65: 78/59 | 93/71, above 100: 101/79 |

## 4. Screws and what belongs to them

Holes in mm:

| | M2 | M2.5 | M3 | M4 |
|---|---|---|---|---|
| fine / medium / coarse, ISO 273 | 2.2 / 2.4 / 2.6 | 2.7 / 2.9 / 3.1 | 3.2 / 3.4 / 3.6 | 4.3 / 4.5 / 4.8 |
| for cutting a thread | 1.6 | 2.05 | 2.5 | 3.3 |
| insert, diameter × length | 3.6 × 3 | 4.6 × 4 | 4.6 × 5.7 | 6.3 × 8.1 |
| its hole / smallest wall around it | 3.2 / 1.3 | 4.0 / 1.6 | 4.0 / 1.6 | 5.6 / 2.1 |

- Holes: [ISO 273 in a public table](https://de.wikipedia.org/wiki/Durchgangsbohrung), [TR Fastenings](https://www.trfastenings.com/Knowledge-Base/Engineering-Data/tapping-sizes-and-clearance-holes).
- Counterbores: DIN 974-1 at [dswerk](https://dswerk.de/zylinderschrauben-din-912-iso-4762/), [neue-physik](https://neue-physik.de/353.9_Senkungen.php) and [Strobel](https://strobel-industry.de/wissen/senkung-fase-rechner), for M1.6 to M2.5 [AmesWeb](https://amesweb.info/Screws/Metric-Counterbore-Hole-Dimensions-Chart.aspx). Countersinks: DIN 74 at the second and third of these. For M2 and M2.5 see A865.
- Inserts: [CNC Kitchen](https://3djake.com/cnc-kitchen/threaded-inserts-set-standard). The hole belongs to the product, not to the thread: for M3 it goes from 3.74 to 4.4. So it can be changed.
- Heads, nuts, washers: [bd_warehouse](https://github.com/build123d/bd_warehouse) (Apache-2.0), right for countersunk heads [since 2026-12-01](https://github.com/build123d/bd_warehouse/commit/c569a73e167a54fe919ec1b1e46dbbc1b4913e0b), compared with [BOSL2](https://github.com/BelfrySCAD/BOSL2) (BSD-2) and [NopSCADlib](https://github.com/nophead/NopSCADlib) (GPL-3). Cap, button and countersunk heads also with the norms at [fasten.it](https://fasten.it/norms/norm/din_en_iso_4762), the flat of button heads with [fasteners.eu](https://www.fasteners.eu/standards/ISO/7380/). Standoffs: [FreeCAD's Fasteners](https://github.com/shaise/FreeCAD_FastenersWB) (LGPL-2.1 or later).
- Only the numbers are typed in, no file is copied.

## 5. Cases

| Value | What others use | Taken |
|---|---|---|
| Gap around the board | [Hubs](https://www.hubs.com/knowledge-base/enclosure-design-3d-printing-step-step-guide/) 0.5, [Formlabs](https://formlabs.com/uk/blog/designing-snap-fit-enclosures) 1.5 to 2, [YAPP](https://github.com/mrWheel/YAPP_Box) 1 to 2 | 1.0 |
| Wall, floor | Hubs at least 2, [QIDI](https://qidi3d.com/blogs/guides/3d-printed-electronics-enclosure) 2 to 2.4 | 2.0 |
| Below the board | YAPP 1, [TurboCase](https://codeberg.org/MartijnBraam/TurboCase) 5 | 5: with the floor just enough for an M3 insert |
| Above the highest part | QIDI 2 | 2 |
| Around a plug | QIDI 0.5, Hubs 1, Formlabs 2 | 1.0 |
| Lip of the lid, its play | [BoxMaker](https://github.com/dcityorg/boxmaker-fusion/blob/main/ParameterList.md) 3 and 0.2, YAPP 5 and 0.2 to 0.3 | 3 and 0.3 |

Complaints that led to rules: [lids too tight](https://github.com/mrWheel/YAPP_Box/issues/118), [round edges on the print bed](https://github.com/mrWheel/YAPP_Box/issues/72), [screws only from below](https://github.com/mrWheel/YAPP_Box/issues/101), [posts that float after a change](https://hackaday.com/2022/01/31/this-parametric-project-box-generator-is-super-easy).

## 6. Files

- **Cutting:** [SendCutSend](https://sendcutsend.com/faq/do-you-have-a-file-setup-checklist/), [Ponoko](https://help.ponoko.com/en/articles/4011188-why-is-my-dxf-file-not-uploading), [LaserBoost](https://www.laserboost.com/wp-content/uploads/2022/06/LaserBoost-DesignGuidelines-English.pdf) and [OSH Cut](https://www.oshcut.com/design-guide/dxf-for-laser-cutting) want outlines at 1:1, closed, without doubles, borders or texts. [`$INSUNITS` 4](https://ezdxf.readthedocs.io/en/stable/concepts/units.html) means millimetres, and closed polylines [need the version of 2000](https://ezdxf.readthedocs.io/en/stable/dxfentities/lwpolyline.html).
- **Reading DXF:** the kinds are those of [KiCad's reader](https://gitlab.com/kicad/code/kicad/-/blob/master/common/import_gfx/dxf_import_plugin.cpp). Library: [`dxf` 0.6.2](https://github.com/ixmilia/dxf-rs), MIT. Some files of AutoCAD 2018 [fail in part](https://github.com/ixmilia/dxf-rs/issues/90). It was not needed in the end: allsmith reads these kinds with a reader of its own.
- **3MF:** [core specification 1.4.0](https://github.com/3MFConsortium/spec_core), [smallest official example](https://github.com/3MFConsortium/3mf-samples/blob/master/examples/core/box.3mf). Each edge belongs to exactly two triangles, and equal points are one point.

## 7. Boards

- **Stitching:** every 2 mm, or twice the via if that is larger, as [KiCad 11](https://gitlab.com/kicad/code/kicad/-/raw/master/pcbnew/generators/pcb_via_stitch.cpp) does. For high frequencies sources ask for a quarter to a twentieth of the wavelength, at 1 GHz 7 mm for the strictest.
- **Under pads:** 0.3 mm holes, 1.0 mm apart ([TI](https://www.ti.com/document-viewer/lit/html/SLUA271C/GUID-EDDF3AA8-434E-4E96-BCD0-E0AA61AF97F3)).
- **Print at JLCPCB:** text at least 1.0 mm high, lines 0.15 mm, 0.15 mm from pads. Vias are plated with 18 µm on average ([capabilities](https://jlcpcb.com/capabilities/pcb-capabilities)). What costs extra, as of 2026-11-10: [list](https://jlcpcb.com/help/article/in-what-cases-will-there-be-charged-extra).
- **Tracks over a cut in the ground:** [Altium's rule](https://www.altium.com/documentation/altium-designer/pcb-high-speed-rule-return-path) allows a gap of 0.
- **Teardrops**, for later: half a pad long, at most 1 mm ([KiCad](https://gitlab.com/kicad/code/kicad/-/raw/master/pcbnew/teardrop/teardrop_parameters.h)).

## Currents

Current `I` in ampere, warmer by `ΔT` in kelvin, finished thickness `t` and width in mm.

**Outer layers and, as the lower bound, inner ones:**

- `w1 = (0.08006 · I² / (ΔT · t))^(1/1.15)`, a fit of the charts of IPC-2152 by [Brooks and Adam](https://mathscinotes.com/wp-content/uploads/2016/06/pcbtempr.pdf)
- `w2 = (I / (0.048 · ΔT^0.44))^(1/0.725) / (1550 · t)`, IPC-2221 as in [KiCad 10](https://gitlab.com/kicad/code/kicad/-/raw/10.0/pcb_calculator/calculator_panels/panel_track_width.cpp)
- The wider one counts.

**Inner layers** also by the inner rows of the fit: `w = (K · I^a / (ΔT · Th^c))^(1/b)` with the width `w` and the thickness `Th` of the foil in mil:

| Foil | K | a | b | c |
|---|---|---|---|---|
| 0.5 oz | 120 | 2 | 1.10 | 1.52 |
| 1 oz | 200 | 1.9 | 1.10 | 1.52 |
| 2 oz | 300 | 2 | 1.15 | 1.52 |

**Vias:** cross-section `π · (d − t) · t` with the drilled hole `d` and a wall `t` of 0.018 mm. All vias that work together need as much as the narrowest track that would do.

**Worked example**, calculated twice:

| Case | Result |
|---|---|
| 5 A, outer, 35 µm, 20 K | w2 1.82 mm, w1 2.49 mm. 2.49 counts |
| 1 A, outer, 35 µm, 10 K | w2 0.300 mm, w1 0.277 mm. 0.300 counts |
| 5 A, 20 K, inner, 1 oz made 30 µm | inner row 2.64 mm, w1 2.85 mm. 2.85 counts |
| via, hole 0.3 mm | 0.01595 mm². Six of them match 2.49 mm of 35 µm |

**What the formulas do not cover:** areas and their necks; more than about 20 A, where the measurements ended ([interview](https://resources.altium.com/p/ipc-2221-vs-2152-truth-about-pcb-trace-current-ratings)); less than 10 K or more than 100 K; short pulses; hot surroundings; tracks closer than 25 mm that are warm too; tracks that are made 20 % narrower than drawn, which makers allow. The charts were measured on boards larger than 75 × 75 mm. Planes below a track at least halve the rise. A [measurement](https://www.signalintegrityjournal.com/articles/1459-vias-are-cooler-than-we-think) agrees with the fit: 5.08 mm at 8.55 A got 14 to 21 K warmer, the fit says 17 K and IPC-2221 6 K.

**Spacing by voltage** is not checked. A table that a maker publishes under the name of IPC-2221B has a fifth of the value that three other copies have.
