# allsmith

Desktop CAD for Windows that AI agents drive over MCP: parametric parts, assemblies and 2D drawings (release 1), and KiCad-style PCB design on the same core (release 2). License: GPL-3.

**State:** releases 1 to 3 are built, the third one with circuit simulation. The current version is 0.3.0. Its source is on [GitHub](https://github.com/Kinetzki/allsmith), an installer is not published yet. The three [blockers for production use](docs/design/circuit-simulation.md#12-open-questions-and-next-steps) are cured.

## Read before changing anything

- [Design of release 1](docs/design/cad-foundation.md), [of release 2](docs/design/pcb-foundation.md) and [of release 3](docs/design/circuit-simulation.md): requirements, components and where they live, seams, decisions (D), build plan (B). Numbers go on from one to the other. After them come the [exploded view](docs/design/exploded-view.md), with its [test spec](docs/design/exploded-view.tests.md), [boards in 3D](docs/design/board-3d-view.md), with [theirs](docs/design/board-3d-view.tests.md), [3D shapes of components](docs/design/part-shapes.md), with [theirs](docs/design/part-shapes.tests.md), and [more tools for parts, drawings and boards](docs/design/more-tools.md), with [theirs](docs/design/more-tools.tests.md) and a [card for each component](docs/design/more-tools.components.md).
- Before working on a component: its card, and the accepted assumptions (A), [of release 1](docs/design/cad-foundation.components.md), [of release 2](docs/design/pcb-foundation.components.md) and [of release 3](docs/design/circuit-simulation.components.md).
- [Test spec of release 1](docs/design/cad-foundation.tests.md), [of release 2](docs/design/pcb-foundation.tests.md) and [of release 3](docs/design/circuit-simulation.tests.md): the cases each slice must pass.

## Stack

Tauri 2, Rust, React + TypeScript (npm), wgpu (WASM in the web view, native for headless), OCCT 8.0.x through our own `cxx` bridge, `rmcp`, `rquickjs`, `kcl-ezpz`. Run once: `scripts/fetch-occt.ps1` installs OCCT into `.deps/`, `scripts/fetch-libraries.ps1` gets the symbols and footprints, `scripts/fetch-router.ps1` the automatic router with its Java runtime, and `scripts/fetch-simulator.ps1` builds ngspice from its source. The builds pack all four.

## Layout

- `crates/<subsystem>/<component>`: one crate per component. `shared/` holds plain data and pure helpers.
- The folders under `crates` have levels, `FOLDERS` in `tests/architecture`. A crate uses its own folder and those of lower levels.
- `apps/desktop/src-tauri`: Tauri shell. `apps/desktop/src/features/<name>`: one folder per UI feature, tests beside the code.
- `apps/desktop/src/generated`: TypeScript exported from Rust types by `cargo test`. Never edit by hand.
- `tests/architecture` lists the allowed crate dependencies. A new edge needs a row in the design's Seams table first.

## Rules that must hold

- Only `Session` changes documents. A failed change leaves document, revision and undo stack untouched; a successful one is one undo step.
- Every agent mutation, including undo, carries the revision it read. Stale ones are rejected. Only a router's result is not checked again, because its board is reserved from the start (A172).
- A new or edited step that cannot be built is refused. A later step broken by an edit is kept and flagged.
- OCCT runs only in `kernel-worker`. Every bridge call that can throw returns `Result`, otherwise the C++ exception aborts the process.
- The worker writes no files. Project and export file access goes through `ProjectStore`; agent-supplied paths stay inside the project.
- Never silently rebind a saved face or edge reference. Ambiguous counts as broken.
- Agent access is off by default. The only network listener is the agents' port (D58): closed until the user opens it, on 127.0.0.1 only, and nobody gets in without its key or from a web page.
- Agent scripts reach only the injected tool host.
- `cad-mcp` writes only MCP messages to stdout; logs go to stderr.
- In the app an agent's changes stay unsaved until the user saves, or an agent calls `save_project` with the revision it has read (D62). Headless saves after each success.
- The UI shows what the session reports, with no optimistic state.
- Pages and boards are kept in whole nanometres with y pointing up. Files, tools and fields speak mm. Only `kicad-format` knows that KiCad's y points down.
- A net is known by its name. Two named nets never become one without being asked (A118).
- Used symbols and footprints are copies in the project (A147). The shipped library and KiCad's folder are only read.

## Working here

- New work gets a slice in the build plan first. A slice is done when the test IDs in its "Done when" pass. After every slice comes a portable build (D33).
- Test names carry the spec ID. Pending Rust tests use `#[ignore = "pending: T-..."]`.
- A Rust test that takes about a second or more gets `#[ignore = "slow"]`, one that needs another program `#[ignore = "needs ..."]`. Test one crate while working on it, run `cargo quick` when it is finished and `cargo full` before a slice is done.
- Behaviour not covered by a D or A entry is a question for the owner, not a guess. Record the answer in the design doc.
- Entries marked ASSUMED in section 8 of the design are unconfirmed. Ask before building on one that would be costly to reverse.
- Check third-party APIs against the installed crate source before using them.
- Dependencies must be GPL-3 compatible.
- Not planned: the non-goals of the designs, such as sheet metal, FEA, CAM, impedance, differential pairs, macOS and Linux.

## Commands

- `cargo test --tests -p allsmith-session` tests one crate. After a change that takes seconds, because nothing that depends on the crate is compiled. Only its first run can take two minutes.
- `cargo quick` runs the Rust tests that take no time and need nothing installed. `cargo quick -- t_session` picks those of one component.
- `cargo full` runs all of them. It needs KiCad 10, Edge, the portable build and NSIS, which `npm run bundle` downloads.
- `npm test` in `apps/desktop` runs the window's tests on a backend that is played. `npm run test:window` drives the portable build in its real window, out of sight.
- `npm run portable` in `apps/desktop` builds the app into `target/release/bundle/portable/allsmith`, a folder that runs without being installed (D33).
- `npm run bundle` in `apps/desktop` builds the installer into `target/release/bundle/nsis`. A release also needs the archives from `scripts/fetch-sources.ps1` (D26).
