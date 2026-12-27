// Builds the programs that ship beside the app and puts them where tauri.bundle.conf.json expects them.
import { execFileSync } from "node:child_process";
import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";

import { collectLicenses } from "./licenses.mjs";

const PROGRAMS = ["kernel-worker", "cad-mcp"];
const PROFILE = process.argv.includes("--debug") ? "debug" : "release";

const root = resolve(import.meta.dirname, "../../..");
const output = resolve(import.meta.dirname, "../src-tauri/sidecars");
const partLibrary = join(root, ".deps/library/kicad.parts");
const router = join(root, ".deps/router");
const simulator = join(root, ".deps/simulator");

const ask = (program, ...args) => execFileSync(program, args, { cwd: root, encoding: "utf8", maxBuffer: 2 ** 28 }).trim();

/** A program needs a runtime at least as new as its linker, and the installer looks for one by a fixed version. */
function checkRuntime() {
  const hooks = readFileSync(resolve(output, "../installer-hooks.nsh"), "utf8");
  const lookedFor = Number(/!define VC_RUNTIME_MINOR (\d+)/.exec(hooks)?.[1]);
  for (const file of readdirSync(output, { recursive: true }).filter((name) => /\.(exe|dll|cm)$/.test(name))) {
    const bytes = readFileSync(join(output, file));
    // The PE header holds the linker's version right after its signature, the COFF header and a magic number.
    const [major, minor] = bytes.subarray(bytes.readUInt32LE(0x3c) + 4 + 20 + 2);
    if (!(major < 14 || (major === 14 && minor <= lookedFor))) {
      throw new Error(`${file} needs the Visual C++ runtime ${major}.${minor}. Correct installer-hooks.nsh.`);
    }
  }
}

if (!existsSync(partLibrary)) {
  throw new Error(`${partLibrary} is missing. Run scripts/fetch-libraries.ps1 to get KiCad's symbols and footprints.`);
}

if (!existsSync(join(router, "freerouting.jar"))) {
  throw new Error(`There is no automatic router in ${router}. Run scripts/fetch-router.ps1 to get it.`);
}

// The licenses are collected only after a build that takes minutes.
const missing = ["bin/ngspice.exe", "licenses/ngspice.txt", "README.txt"].filter((file) => !existsSync(join(simulator, file)));
if (missing.length) {
  throw new Error(`${simulator} has no ${missing.join(" and no ")}. Run scripts/fetch-simulator.ps1 to build the simulator.`);
}

const flags = PROFILE === "release" ? ["--release"] : [];
// Cargo chooses the features of what they share for all the packages it is given. The build of the app in package.json
// names the same ones, so it finds nearly all crates ready instead of compiling them again.
const packages = [...PROGRAMS, "allsmith-desktop"].flatMap((name) => ["--package", name]);
const wanted = PROGRAMS.flatMap((name) => ["--bin", name]);
execFileSync("cargo", ["build", ...flags, ...packages, ...wanted], { cwd: root, stdio: "inherit" });

const triple = ask("rustc", "--print", "host-tuple");
const { target_directory } = JSON.parse(ask("cargo", "metadata", "--format-version", "1", "--no-deps"));
const built = join(target_directory, PROFILE);

rmSync(output, { recursive: true, force: true });
mkdirSync(join(output, "libraries"), { recursive: true });
for (const name of PROGRAMS) copyFileSync(join(built, `${name}.exe`), join(output, `${name}-${triple}.exe`));

// The worker's build leaves the geometry libraries beside it. Ours are linked in, not shipped.
const libraries = readdirSync(built).filter((file) => file.endsWith(".dll") && !file.startsWith("allsmith"));
if (!libraries.includes("TKernel.dll")) throw new Error(`The geometry libraries are missing from ${built}.`);
for (const file of libraries) copyFileSync(join(built, file), join(output, "libraries", file));
mkdirSync(join(output, "library"));
copyFileSync(partLibrary, join(output, "library", "kicad.parts"));
cpSync(router, join(output, "router"), { recursive: true });
cpSync(simulator, join(output, "simulator"), { recursive: true });
checkRuntime();
const licensed = collectLicenses(join(output, "licenses"), libraries);
console.log(`${PROGRAMS.join(" and ")} with ${libraries.length} libraries are ready in ${output}`);
console.log(`The licenses of ${licensed} components are beside them`);
