# Allsmith

Allsmith is a CAD program for Windows in which you and an AI agent design mechanics and electronics in the same project. You build 3D parts and assemblies, draw and simulate circuits, lay out their boards, and see the finished board inside its case. An agent such as Claude Code or Codex does the same through [MCP](https://modelcontextprotocol.io). You see each of its changes as it happens and can undo it.

![A drill press vise in Allsmith, assembled from eight different parts](docs/images/assembly.png)

![The same vise pulled apart in the exploded view, with the slider that sets how far](docs/images/exploded.png)

![A schematic and its board side by side](docs/images/board.png)

![A simulated power supply: its voltages over time, and a regulator that gives off more heat than allowed](docs/images/simulation.png)

**State:** version 0.3.0 has everything described here, but there is no download yet, so you [build it yourself](#build-it). Allsmith is new. Check a board in KiCad, and its currents by hand, before you order it.

## What it can do

- **Parts:** sketches with constraints, dimensions, edges taken over from the body, and tools such as slot, polygon, offset, trim and mirror. Then extrude, revolve, sweep, loft, hole, real thread, text, fillet, chamfer, shell, pattern, mirror, split and combine. Give a number a name and use it in formulas such as `2 * wall + 0.3`: when you change it, every dimension that uses it follows. Choose holes by the screw that goes in, and add ready-made screws, nuts, washers, inserts and standoffs up to M10. Every step stays editable, and you can switch it off, move it, or repeat it together with others. If a change breaks a later step, that step is kept and marked with the reason. Give a part a color and a material, and see what it weighs and where its center of mass is.
- **Assemblies:** rigid, revolute, slider, cylindrical and planar joints, a bill of materials, and a check for parts that overlap or are too close to each other. Select two things to see how far they are apart. Exchange a part for another one, and its joints go along where they fit. Put a screw into one hole and repeat it at all equal ones. The exploded view pulls an assembly apart as far as you like, in the order in which its parts lie on each other. To look inside, hide parts or cut the 3D view open.
- **Drawings:** base, projected and section views with dimensions that follow the model, exported as PDF or DXF. A callout says in one line how many holes there are, how large and how deep, and dimensions can have tolerances and fits. Notes and surface marks point at the edges that they are about. A view can also show an assembly pulled apart, with part numbers in circles and a parts list.
- **Schematics:** symbols from KiCad's library, wires, net names and several pages, with a check for mistakes such as pins that lead nowhere. Copy a finished block together with its wires, and number all components in the order in which they are read. From a component or a net, one click leads to its place on the board, and from there back. Before you make a cable between two boards, compare their plugs pin by pin: Allsmith lists the nets that differ, and first of all a supply that would meet ground.
- **Simulation:** voltages, currents and power in a circuit at rest, over time and over frequency, calculated by [ngspice](https://ngspice.sourceforge.io). Set limits, and each run says whether the circuit keeps them, also across a range of values, temperatures or tolerances. Resistors, capacitors and inductors need only their value. Most ordinary diodes and single bipolar transistors from the library begin with a generic model. Other parts, such as LEDs, Zener diodes, MOSFETs and ICs, need a few numbers from their data sheet or the manufacturer's SPICE model. Parts without a model are left out and listed, and models of switching converters often do not work.
- **Boards:** components, tracks, vias and copper areas on 2 or 4 copper layers. A rule check runs along with every change. Tell it how much current a net carries, and it also warns about tracks that are too narrow and vias that are too few. Allsmith can suggest places for the components and draws the remaining tracks with [Freerouting](https://github.com/freerouting/freerouting). Tools line components up, widen tracks, set vias in rows and move the printed names to where they can be read. Finish one of several equal groups, such as the parts around one of four motor drivers, and Allsmith finds the others by their wiring and lays them out in the same way. In 3D you see a board as it will be made, green with gold pads and white print, and with its components on both sides. A component without a 3D shape is shown as a simple part, until you give it one from a STEP file. Allsmith sets it down on its pads, and if it stands wrong, one click brings it to the next likely place.
- **Boards in the case:** a board takes its outline from a sketch, stands in an assembly with all its components, and the interference check covers both. Allsmith can also make the case for a board: two parts with room for its components, posts for its screws and openings for its plugs. They are made of ordinary steps, so you can go on from there.
- **Making a board:** Gerber and drill files, placement list and bill of materials in one step. Mistakes on the board stop the export until you accept them. You choose how thick the copper is, and the export says what to order. A second export writes the three files that [JLCPCB](https://jlcpcb.com) needs to make the board and solder its parts. You tick which parts it solders and which you buy and solder yourself. Both exports also take several boards at once, each with its own files. The export for JLCPCB names the tracks and gaps that are too fine for the copper you chose. Before you pay, look at JLCPCB's preview: some parts may be turned the wrong way.
- **KiCad:** Allsmith opens projects of KiCad 8 to 10 with up to 32 copper layers and saves projects for KiCad 10, both with their simulation models. What the other side has no place for is listed, never dropped in silence.
- **Your own parts:** import a KiCad symbol or footprint, or have an agent describe one from its data sheet, and keep it in your library together with its simulation model.
- **Files:** a project is a folder of JSON files that fits into version control. Allsmith imports STEP, draws DXF files into sketches and exports STEP, STL, PDF, DXF and the curves of a simulation as CSV. For a 3D printer, you tick several parts, see each of them in 3D beside the list, and get an STL file for each at once, or one 3MF file with all of them. For a laser cutter, a flat face or a sketch becomes a DXF file at its true size.
- **Agents:** more than 60 MCP tools and sandboxed JavaScript, over stdio or HTTP. An agent can also look at the window, show you something in it, read the log and save. Agent access is off until you switch it on, and no other computer can connect.

## Build it

You need Windows 11, [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22 and the C++ build tools of Visual Studio 2022. Windows 10 has not been tested. Run this in PowerShell, in the project folder:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\fetch-occt.ps1
powershell -ExecutionPolicy Bypass -File scripts\fetch-libraries.ps1
powershell -ExecutionPolicy Bypass -File scripts\fetch-router.ps1
powershell -ExecutionPolicy Bypass -File scripts\fetch-simulator.ps1
rustup target add wasm32-unknown-unknown
cd apps\desktop
npm install
npm run portable
..\..\target\release\bundle\portable\allsmith\allsmith-desktop.exe
```

The first line downloads the geometry library [OCCT](https://dev.opencascade.org) into `.deps`, the second KiCad's [symbols](https://gitlab.com/kicad/libraries/kicad-symbols) and [footprints](https://gitlab.com/kicad/libraries/kicad-footprints), the third the router with the Java runtime that it needs. The fourth builds the simulator [ngspice](https://ngspice.sourceforge.io) from its source. The last line starts Allsmith, and nothing is installed.

- **New version:** close Allsmith and your agents, then run `npm run portable` again. It updates the folder in place. If `scripts\fetch-simulator.ps1` has changed, first delete `.deps\simulator` and run that script again.
- **Installer:** `npm run bundle` puts one into `target\release\bundle\nsis`.
- **Processor load:** a build uses all cores. `$env:CARGO_BUILD_JOBS = 4` limits it.

## Use it with an agent

![An agent runs a script in the open project, and a banner offers to stop it](docs/images/agent.png)

Open a project, go to **Settings** and switch on **Let AI agents work on the open project**. Then run the command shown there in a terminal. It contains your own paths and looks like this:

```
claude mcp add allsmith -- "C:\allsmith\cad-mcp.exe" --project "D:\Projects\Motor plate"
```

For Codex, use `codex mcp add` instead of `claude mcp add`. The agent now works in your window, and nothing is saved until you save or the agent does, which saves your changes as well. If Allsmith does not have the project open, the agent works on the folder itself and saves after each change.

### Without a command

Allsmith can also offer its tools at an address, for any program that speaks MCP over HTTP. Switch on **Let programs connect at an address** as well. The settings then show the finished text for Claude Code (`.mcp.json`) and Codex (`config.toml`), and address and header for other programs:

```json
{
  "mcpServers": {
    "allsmith": {
      "type": "http",
      "url": "http://127.0.0.1:46464/mcp",
      "headers": { "Authorization": "Bearer <the key from the settings>" }
    }
  }
}
```

This works as long as Allsmith runs, on whichever project is open in it. An agent that comes in here can also change which project that is, but only while nothing is unsaved. It opens projects that you have had open before, and creates new ones in a folder that you choose in the settings under **Projects of agents**. Whoever has the key can change that project, so keep it out of files that you share. **Make a new key** in the settings locks out everyone who has the old one.

## Develop

| Folder | Command | What it does |
|---|---|---|
| project folder | `cargo test --tests -p allsmith-session` | Tests one crate. The fastest check while working on it, because nothing that depends on it is compiled |
| project folder | `cargo quick` | Runs the Rust tests that need next to no time, with the real geometry library |
| project folder | `cargo full` | Runs all Rust tests. Some of them need KiCad 10, Microsoft Edge, the result of `npm run portable` or NSIS, which `npm run bundle` downloads |
| `apps/desktop` | `npm test` | Runs the interface tests |
| `apps/desktop` | `npm run test:window` | Uses the window of the built app without showing it: moves a component, runs a simulation, lets an agent in. Needs the result of `npm run portable` |
| `apps/desktop` | `npm run tauri dev` | Starts the app and reloads the interface when you change it |
| `apps/desktop` | `npm run dev` | Serves the interface with a sample project to a browser, without the app |

Before the last two, run `npm run renderer` in `apps/desktop` and `cargo build -p kernel-worker -p cad-mcp` in the project folder once.

| Folder | Contents |
|---|---|
| `crates` | Documents, modeling, circuits, simulation, boards, part library, routing, drawings, geometry, storage, rendering, session and agent access, one crate per component |
| `apps/desktop` | The Tauri app: the Rust side in `src-tauri`, the React interface in `src` |
| `tests` | Tests that span several components |
| `docs/design` | The design of [mechanics](docs/design/cad-foundation.md), [electronics](docs/design/pcb-foundation.md) and [circuit simulation](docs/design/circuit-simulation.md) with all requirements and decisions, each component in detail, and the cases that must pass. After them come the [exploded view](docs/design/exploded-view.md), [boards in 3D](docs/design/board-3d-view.md), [3D shapes for more parts](docs/design/part-shapes.md) and [more tools](docs/design/more-tools.md) |

## License

Allsmith is free software under the [GNU General Public License, version 3](LICENSE). The built program contains other libraries, among them OCCT, FFmpeg, FreeImage, Freerouting, OpenJDK and ngspice, and KiCad's symbols and footprints. Their licenses are in its `licenses` folder, and `scripts/fetch-sources.ps1` downloads the sources that have to accompany a release.
