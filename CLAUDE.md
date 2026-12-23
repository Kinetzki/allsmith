# allsmith

Desktop CAD that AI agents drive over MCP. Release 1: parametric parts, assemblies and 2D drawings on Windows. Release 2: KiCad-style PCB design on the same core. License: GPL-3.

**State:** release 1 is built (version 0.1.0, not published yet).

## Read before changing anything

- [Design](docs/design/cad-foundation.md): requirements, components, seams, decisions (D), assumptions (A), build plan (B).
- [Test spec](docs/design/cad-foundation.tests.md): the cases each slice must pass.

## Stack

Tauri 2, Rust, React + TypeScript (npm), wgpu (WASM in the web view, native for headless), OCCT 8.0.x through our own `cxx` bridge, `rmcp`, `rquickjs`, `kcl-ezpz`. Run `scripts/fetch-occt.ps1` once to install OCCT into `.deps/`.

## Layout

- `crates/<subsystem>/<component>`: one crate per component. `shared/` holds plain data only.
- `apps/desktop/src-tauri`: Tauri shell. `apps/desktop/src/features/<name>`: one folder per UI feature, tests beside the code.
- `apps/desktop/src/generated`: TypeScript exported from Rust types by `cargo test`. Never edit by hand.
- `tests/architecture` lists the allowed crate dependencies. A new edge needs a row in the design's Seams table first.

## Rules that must hold

- Only `Session` changes documents. A failed change leaves document, revision and undo stack untouched; a successful one is one undo step.
- Every agent mutation, including undo, carries the revision it read. Stale ones are rejected.
- A new or edited step that cannot be built is refused. A later step broken by an edit is kept and flagged.
- OCCT runs only in `kernel-worker`. Every bridge call that can throw returns `Result`, otherwise the C++ exception aborts the process.
- The worker writes no files. Project and export file access goes through `ProjectStore`; agent-supplied paths stay inside the project.
- Never silently rebind a saved face or edge reference. Ambiguous counts as broken.
- No network listener. Agent access is off by default.
- Agent scripts reach only the injected tool host.
- `cad-mcp` writes only MCP messages to stdout; logs go to stderr.
- Agents have no save command. In the app their changes stay unsaved until the user saves; headless saves after each success.
- The UI shows what the session reports, with no optimistic state.

## Working here

- Build in slice order (B1–B11). A slice is done when the test IDs in its "Done when" pass.
- Test names carry the spec ID. Pending Rust tests use `#[ignore = "pending: T-..."]`.
- Behaviour not covered by a D or A entry is a question for the owner, not a guess. Record the answer in the design doc.
- Entries marked ASSUMED in section 8 of the design are unconfirmed. Ask before building on one that would be costly to reverse.
- Check third-party APIs against the installed crate source before using them.
- Dependencies must be GPL-3 compatible.
- Not in release 1: PCB, `geo`/`clipper2`, sheet metal, surfacing, FEA, CAM, constraint mates, macOS and Linux.

## Commands

- `cargo test --workspace`
- `npm test` in `apps/desktop`
- `npm run portable` in `apps/desktop` builds the app into `target/release/bundle/portable/allsmith`, a folder that runs without being installed (D33).
- `npm run bundle` in `apps/desktop` builds the installer into `target/release/bundle/nsis`. A release also needs the archives from `scripts/fetch-sources.ps1` (D26).
