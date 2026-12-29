# allsmith: where 3D shapes for parts can be downloaded

**As of:** 2026-12-30 · Belongs to the design [more 3D shapes for the parts on boards](part-shapes.md)

This is the result of a search for everything that can be downloaded: KiCad, its package manager, companies, private collections, part services, makers and sites for mechanical parts. Numbers of files were counted in the lists of the repositories. Licences are quoted as the sources state them, this is not legal advice.

**What allsmith takes:** STEP files (`.step`, `.stp`). Today a STEP file can be imported as a part, for assemblies. Putting one on a footprint comes with slice B92 of the design. KiCad's own shapes work today.

**Who may fetch and pass on:**

| Mark | Meaning |
|---|---|
| **open** | The licence lets anyone pass the files on, also changed ones. allsmith could ship them |
| **free** | Free to download, also by a program. The licence for passing on is missing, unclear or the maker's own |
| **by hand** | Needs a login, or the terms forbid programs. A person downloads for their own design |

"Gaps" are footprints that come with allsmith and name a shape that KiCad does not have, 7,337 in all.

## 1. Where to look first

| Wanted | Go to |
|---|---|
| Usual parts on a computer without KiCad | [KiCad's shapes as one ZIP file](https://gitlab.com/kicad/libraries/kicad-packages3D/-/archive/10.0.8/kicad-packages3D-10.0.8.zip), about 630 MB. Unpack it and choose the folder in the settings under "3D shapes of KiCad". This works today |
| Key switches, their sockets, USB sockets for keyboards | [Keyswitch library](https://github.com/kiswitch/keyswitch-kicad-library), [marbastlib](https://github.com/ebastler/marbastlib), and the USB-C socket HRO TYPE-C-31-M-12 as [a single file](https://raw.githubusercontent.com/sctg-development/eda-3d-mcp/main/public/models/SCTG_Custom.3dshapes/USB_C_Receptacle_HRO_TYPE-C-31-M-12.step) |
| Radio and positioning modules | [Espressif](https://github.com/espressif/kicad-libraries), [u-blox](https://github.com/u-blox/3D-Step-Models-Library), [Nordic parts](https://github.com/hlord2000/nordic-lib-kicad) |
| Parts of drones | [OpenDrone](https://github.com/OpenDrone-hw/KiCad-Library) |
| Connectors, coils and terminals of Würth Elektronik | [its own library](https://github.com/WurthElektronik/kicad-library) |
| One part whose number is known | the part services in [section 5](#5-part-services), or its maker in [section 6](#6-makers) |
| A part from LCSC or JLCPCB | [section 7](#7-lcsc-easyeda-and-jlcpcb) |
| A finished board or a mechanical part for an assembly | [section 8](#8-finished-boards-and-mechanical-parts) |

## 2. KiCad

- **What there is:** 7,256 STEP files in version 10.0.8, 3.4 GB unpacked, [CC BY-SA 4.0 with an exception for designs](https://www.kicad.org/libraries/license/). **open**
- **One folder only:** the address of the ZIP file above with `?path=Package_SON.3dshapes` at its end, for example 35 files with 0.9 MB.
- **Newer or older versions** close none of the gaps, apart from 154 old shapes that KiCad deleted because they were wrong or never checked. Those should not be used.
- **KiCad's package manager** lists 19 libraries, 7 of them with shapes, 970 together. They are part of the next section.

## 3. Libraries in KiCad's form

Symbols, footprints and shapes together. The last column says what KiCad wrote the footprints of a sample; allsmith reads versions 8 to 10 today, and older ones with slice B97. The shapes of such a library come along from then on.

| Library | STEP files | Licence, as it says | Mark | Good for | Written by KiCad |
|---|---|---|---|---|---|
| [Tinkerforge](https://github.com/Tinkerforge/kicad-libraries) | 553, 1.1 GB | CERN OHL 1.1 | open | connectors, headers, capacitors | 5, 6 |
| [u-blox](https://github.com/u-blox/3D-Step-Models-Library) | 102, 340 MB | "use, copy, modify and distribute … for any purpose without fee" | open | its modules. Shapes only | |
| [KiCad FabLib](https://gitlab.fabcloud.org/pub/libraries/electronics/kicad) | 68 | CC BY 4.0 | open | parts of Fab Labs, sensors, XIAO boards | |
| [Espressif](https://github.com/espressif/kicad-libraries) | 40, 69 MB | CC BY-SA 4.0 with KiCad's exception | open | ESP32 modules, chips and boards | partly older |
| [sivakov512](https://github.com/sivakov512/kicad-library) | 37 | MIT | open | relays, buzzers, terminal blocks, LEDs | |
| [Nordic parts](https://github.com/hlord2000/nordic-lib-kicad) | 29 | CERN-OHL-P-2.0 | open | radio chips and modules of several makers | |
| [Volume Source](https://github.com/volumesource/volumesource-kicad-library) | 26 | MIT | open | its power modules | |
| [M5Stack](https://github.com/m5stack/M5_Hardware) | 21 | CC BY-SA 4.0 with KiCad's exception | open | its boards and modules | partly older |
| [MobiFlight](https://github.com/MobiFlight/kicad-sim-panel-components) | 15 | CC BY-SA 4.0 | open | encoders, buttons, radios for panels | 8 or newer |
| [Keyswitch library](https://github.com/kiswitch/keyswitch-kicad-library) | 11 | CC BY-SA 4.0 and MIT | open | MX and Choc switches, sockets, stabilizers | 5 |
| [openinput](https://github.com/openinput-fw/openinput-kicad-library) | 2 | CC BY 4.0 and MIT | open | mouse buttons and sensors | |
| [Würth Elektronik](https://github.com/WurthElektronik/kicad-library) | 7,486, 9.4 GB | its own: use in designs, accepted by using it | free, read the terms first | everything it sells for boards | partly 7 |
| [Olimex](https://github.com/OLIMEX/KiCAD) | 682 different | Apache-2.0, but some files name others as authors | free | connectors, modules, switches | 5, 7 |
| [SparkFun](https://github.com/sparkfun/SparkFun-KiCad-Libraries) | 340 | CC BY 4.0, only in its description | free | connectors, chips, LEDs, switches | 8 or newer |
| [SMD Electrónica](https://smdelectronica.com.ar) | 300 | CC BY-SA 4.0, only in KiCad's package list | free | usual SMD parts | |
| [4ms](https://github.com/4ms/4ms-kicad-lib) | 165 | Unlicense, with files of others | free | potentiometers, encoders, jacks for music devices | partly older |
| [Blues](https://github.com/blues/blues-kicad-lib) | 153 | none | free | its modules, connectors, tantalum capacitors | 8 or newer |
| [Simple Libraries](https://github.com/Sajitha-Aldeniya/KiCad-Simple-Libraries) | 137 | CC BY-SA 4.0, in its description | free | connectors, jumpers | |
| [OpenDrone](https://github.com/OpenDrone-hw/KiCad-Library) | 130 | CERN-OHL-S-2.0, with files of others | free | drones: XT60, plugs, chips, LEDs | 8 or newer |
| [JLCPCB library by CDFER](https://github.com/CDFER/JLCPCB-Kicad-Library) | 111 | MIT, but 62 come from EasyEDA | free, doubtful | basic parts of JLCPCB | 8 or newer |
| [marbastlib](https://github.com/ebastler/marbastlib) | 94 | mixed | free | keyboards: USB-C, sockets, encoders | partly older |
| [rusEFI](https://github.com/rusefi/kicad6-libraries) | 77 | none | free | connectors for cars | 6, 7 |
| [Electronic Cats](https://github.com/ElectronicCats/ElectronicCats-KiCad-Libraries) | 9 | CC BY 4.0, only in its description | free | USB-C socket of HRO, LoRa modules | 5 |

[LibrePCB](https://librepcb.org), another free program, serves 39 libraries without a login, with 1,441 packages and about 1,350 STEP files in 43 MB of ZIP files. They are CC0, the freest licence of all (**open**). They hold usual packages only, and KiCad has most of them as well. 54 of the missing chip packages have a twin there with the same pins, body and pitch, under another name.

All of this section together fills 172 gaps, those marked open 19. Such libraries serve for their own parts.

## 4. Collections of single people

2,352 repositories were looked through, and 1,017 of them have STEP files that are not KiCad's. These are the most useful ones. Those with footprints for KiCad serve like the libraries of section 3. The marks follow the licence texts and samples of the files. Nobody has looked at the shapes themselves yet.

| Collection | STEP files | Licence, as it says | Mark | Good for | Gaps |
|---|---|---|---|---|---|
| [tbd-kicad](https://github.com/tbdtechpro/tbd-kicad) | 299 | CC BY-SA 4.0 with KiCad's exception | open | JST connectors, crystals, SO and QFP chips | 7 |
| [partreel](https://github.com/mingyo186/partreel) | 275 | CC BY 4.0 | open, but look at the file, some name others | JST connectors, terminal blocks, radio modules | 0 |
| [M.2 SSD library](https://github.com/minhtenlado/kicad-m2-ssd-library) | 174 | MIT | open | M.2 sockets, also with SSD, stand-off and screw | 0 |
| [Gekkio](https://github.com/Gekkio/gekkio-kicad-libs) | 72 | CC BY 4.0 | open | BGA and QFP chips | 0 |
| [KLP Lamé keycaps](https://github.com/braindefender/KLP-Lame-Keycaps) | 66 | CC BY-SA 4.0 | open | keycaps, as parts of an assembly | 0 |
| [gerhardmalberg](https://github.com/gerhardmalberg/kicad-libraries) | 41 | CERN-OHL-P-2.0 | open | Harwin connectors, fuses | 2 |
| [foostan](https://github.com/foostan/kbd) | 41 | MIT | open | keyboards: LEDs, audio jacks, displays | 0 |
| [Amin's 3Ds](https://github.com/aminjoharinia/Amins-3Ds) | 23 | CC0 | open | a display of 1.14 inches, flat and folded | 0 |
| [eda-3d-mcp](https://github.com/sctg-development/eda-3d-mcp) | 16 beside KiCad's | CC BY-SA 4.0 with KiCad's exception | open | the USB-C socket HRO TYPE-C-31-M-12 and a button, drawn from the makers' dimensions | 4 |
| [MX_V2](https://github.com/ai03-2725/MX_V2) | 3 | MIT | open | sockets for MX, Choc and KS-33 switches | 0 |
| [Celestial library](https://github.com/issus/altium-library) | 1,949, and 16,013 resistors that differ in their rings | its own: free, also in products, but nobody may be charged for the files | free | JST, Molex, capacitors. Its footprints are for Altium | 3 |
| [ScottoKeebs](https://github.com/joe-scotto/scottokeebs) | 512 | CC BY-NC-SA 4.0 | free, not for business | keyboards and keycaps | 0 |
| [MuratovAS](https://github.com/MuratovAS/KiCadLibrary) | 343 | Apache-2.0, with files of others | free | Hirose, encoders, Molex, XT plugs | 33 |
| [atopile](https://github.com/atopile/packages) | 260 different | MIT, with files of others | free | chips, LEDs, connectors | 0 |
| [arturo182](https://github.com/arturo182/kicad-modules) | 221 | MIT, with files of others | free | displays, radio modules, sockets for flat cables | 4 |
| [x12lib](https://github.com/0x12net/x12lib) | 205 | CC BY-SA 4.0 with KiCad's exception, but 159 come from MuratovAS | free | Hirose DF40, Molex, Samtec, QFN, voltage converters | 118 |
| [PantsForBirds](https://github.com/PantsForBirds/kicad-libs) | 107 | MIT, with a list of the files of others | free | Hirose, SD cards, USB, coils | 16 |
| [jonasblixt](https://github.com/jonasblixt/kicadlib) | 104 | CC BY-SA 4.0, origin not clear | free | coils, capacitors, QFN. It says that its footprints were checked against data sheets | 8 |
| [Natchpai](https://github.com/Natchpai/kicad-workspace) | 92 | MIT for its own files | free | coils, flat cables, Molex, XT plugs | 11 |
| [Flori](https://github.com/flowersauce/Flori-KiCad-Library) | 67 | MIT for its own files | free | QFN, buttons, SD cards, encoders | 17 |
| [mverdon](https://github.com/mverdon/kicad-library) | 59 beside KiCad's | CC BY-SA 4.0, origin not clear | free | capacitors, transistors, coils | 12 |
| [TrailCurrent](https://github.com/trailcurrentoss/TrailCurrentKiCADLibraries) | 49 beside KiCad's | MIT, origin not clear | free | JST connectors, ESP32 | 14 |

- **All collections together,** these and the libraries of section 3, fill 565 gaps, counted by the names of the files. KiCad's similar shapes fill 90 of these as well. For 57 there is a file that may be passed on.
- **257 of the 565 are only in one collection,** [ad_library](https://github.com/sakthiasthik/ad_library). It says MIT, but 6,822 of its 7,151 files are KiCad's own, and all 16 of its Molex files that were looked at name TraceParts as their author. Such a part comes from TraceParts or Molex, with a login.
- **Not looked at:** at least 85 collections for Altium, whose footprints can hold STEP files inside.

## 5. Part services

They have a symbol, a footprint and often a 3D shape for most parts that are sold, from many makers. All are **by hand**: they want a login, and SnapMagic, Ultra Librarian and Supplyframe forbid programs. The addresses open a search for a part number. Nobody has opened them for this list yet, because the services refuse programs.

| Service | Search | What arrives | What its terms say |
|---|---|---|---|
| SnapMagic, formerly SnapEDA | `https://www.snapeda.com/search/?q=<number>` | one ZIP file with symbol, footprint and STEP. The footprint does not name the shape | free for designs. The files themselves may not be passed on |
| Ultra Librarian, also behind DigiKey and makers such as TI | `https://app.ultralibrarian.com/search?queryText=<number>` | `ul_<part>.zip`, with folders for each version of KiCad. The footprint does not name the shape | use in a CAD program, no library for sale |
| SamacSys, also behind Mouser, RS and Farnell | `https://componentsearchengine.com/search?term=<number>` | `LIB_<part>.zip`, with a folder for each program. The footprint names the shape and its place | not to be passed on as a library part outside of one's own company |
| Octopart | `https://octopart.com/search?q=<number>` | leads to the others | forbids programs |
| TraceParts, 3Dfindit (CADENAS), 3D ContentCentral | their own search | STEP file of the maker | for one's own designs only |

Their files are written for KiCad 5 and 6. allsmith can read them with slice B97, and a whole ZIP file with B98.

## 6. Makers

No maker lets others pass its shapes on. All of them are **by hand** or need a look at their terms first. The number of gaps shows where it matters.

| Maker | Gaps | How to get there |
|---|---|---|
| Samtec | 897 | `https://www.samtec.com/products/<part>`, after a form with an e-mail address |
| Molex | 832 | page of the part on molex.com, after a form |
| JST | 400 | jst-mfg.com, after a form |
| Hirose | 238 | page of the part on hirose.com |
| WAGO | 204 | `https://wago-embedded.customer-domain.wago.com/3d-cad-models/?catalog=wago&part=<number>`, 50 a day |
| Neutrik | 184 | page of the product on neutrik.com |
| TE Connectivity | 172 | page of the part on te.com |
| Texas Instruments | 149 | page of the part, by Ultra Librarian |
| Amphenol | 141 | page of the part |
| Bourns | 117 | page of the series on bourns.com |
| Harwin | 104 | `https://www.harwin.com/products/<part>` |
| STMicroelectronics | 94 | page of the part on st.com |
| Würth Elektronik | 82 | [its library](https://github.com/WurthElektronik/kicad-library) |
| JAE, Traco | 77 each | page of the part |
| Vishay | 63 | ZIP files for each series, such as resistors and capacitors, beside the data sheets |
| Littelfuse and C&K | 56 | page of the part |
| Infineon | 45 | [infineon.com/packages](https://www.infineon.com/packages), a file for each package |
| Same Sky, formerly CUI | 44 | `https://www.sameskydevices.com/product/resource/3dmodel/<part>` |
| GCT | 7 | `https://gct.co/connector/<part>` |
| Toshiba | few | [a ZIP file for its packages](https://toshiba.semicon-storage.com/us/semiconductor/design-development/eda-cad-lib/3d-step-library.html), 11 MB |
| Murata Power | 7 | [366 ZIP files](https://www.murata.com/en-global/products/power/3d) for its converters |

Also with files on their pages: AMD (chip packages), TDK, Chemi-Con, Pulse, HARTING, Phoenix Contact, Epson, Coilcraft, LEM, Omron, Microchip, Murata, E-Switch, NXP, Panasonic, Alps, Analog Devices, onsemi, Renesas.

## 7. LCSC, EasyEDA and JLCPCB

- Every open tool that loads shapes by LCSC number, such as [easyeda2kicad](https://github.com/uPesy/easyeda2kicad.py), uses addresses of EasyEDA that are not documented. They stopped working in 2024 and twice in 2026.
- EasyEDA's [terms](https://easyeda.com/page/legal) allow "personal, informational, and noncommercial" use and forbid "automated means". So allsmith does not fetch there (D137).
- **By hand** it works: place the part in EasyEDA Pro and choose Export > 3D File, format STEP, component models only.
- What such a tool has written is a library in KiCad's form. With slice B97 its folder can lie in the own library.
- The LCSC number matters for connectors, modules and special parts. Usual packages are the same for hundreds of numbers, and KiCad has them.

## 8. Finished boards and mechanical parts

For assemblies, as whole parts. Import STEP takes them today.

| Source | STEP files | Licence, as it says | Mark |
|---|---|---|---|
| [FreeCAD library](https://github.com/FreeCAD/FreeCAD-library): screws, profiles, bearings, electronics | 2,911 | CC BY 3.0 | open |
| [Voron](https://github.com/VoronDesign), 3D printers | 879 | GPL-3 | open |
| [SparkFun 3D models](https://github.com/sparkfun/3D_Models): boards, displays, connectors | 597 | CC BY-SA 4.0 | open |
| [Adafruit CAD parts](https://github.com/adafruit/Adafruit_CAD_Parts): boards, displays, motors, buttons | 491 | MIT | open |
| [Arduino](https://github.com/arduino/docs-content): a ZIP file for each board, `https://docs.arduino.cc/resources/models/<number>-step.zip` | 57 | CC BY-SA 4.0 | open |
| BeagleBoard, Framework, LilyGO, Prusa MINI, on their pages at GitHub or openbeagle.org | about 75 | several open ones | open |
| [step.parts](https://github.com/earthtojake/step.parts): standard parts, with an interface for programs | 16,847 | differs for each part | free, look at each |
| Raspberry Pi, Radxa, Seeed XIAO, Waveshare: their own boards | about 17, and more | own terms | free |
| Hammond (housings), Pololu, goBILDA (motors, mechanics) | many | own terms | free |
| McMaster-Carr, MISUMI, TraceParts, GrabCAD, Printables, Thingiverse | very many | own terms, or for each file | by hand |

Not found as STEP files from the makers themselves: battery cells, brushless motors, propellers, Teensy, and the Nucleo and Discovery boards of ST.

## 9. Programs that make shapes

- [KiCad's own generator](https://gitlab.com/kicad/libraries/kicad-footprint-generator) (GPL-3 or later, needs Python and CadQuery) could make 548 of the gaps today, most of them chip packages. Its tables have the heights for 1,697.
- [cq_warehouse](https://github.com/gumyr/cq_warehouse) and [bd_warehouse](https://github.com/gumyr/bd_warehouse) (Apache-2.0) make screws, bearings and threads. [cq-electronics](https://github.com/sethfischer/cq-electronics) (MIT) makes a few boards and connectors.
- [NopSCADlib](https://github.com/nophead/NopSCADlib) makes triangles only, which allsmith cannot use as a shape.

## 10. What to keep in mind

- **Every library has its own origin.** A switch of one library and a footprint of another do not fit without a shift. That is why allsmith proposes a place (R82).
- **Shapes of part services and makers stay in your own project.** Publishing a project publishes the copies in it.
- **Some files made by CADENAS** say "CC BY-ND 4.0" inside. They may not be passed on in a changed form.
- **Few files hold surfaces only,** 2 of 620 that were tried. They cannot be used.
- **Not usable:** collections in WRL, STL, 3DS or glTF only, such as those of [Antmicro](https://github.com/antmicro/hardware-components), and shapes that were copied from EasyEDA and got another licence on the way.
- **Not found:** a library in KiCad's form with shapes by Digi-Key, Seeed, CERN, Adafruit, ST, TI, Microchip, Infineon, Samtec, TE, Phoenix Contact, WAGO, Harwin, Amphenol, Hirose, Molex, Quectel, Bosch, Vishay or Bourns.
