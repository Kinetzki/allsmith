// Puts the built app into a folder that runs without being installed, with the same files that the installer brings.
// With --check it only makes sure that nothing runs from that folder, so that a long build does not end in a refusal.
import { execFileSync } from "node:child_process";
import { closeSync, copyFileSync, existsSync, mkdirSync, openSync, readdirSync, readFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";

const APP = "allsmith-desktop.exe";
const settings = resolve(import.meta.dirname, "../src-tauri");

const ask = (program, ...args) => execFileSync(program, args, { cwd: settings, encoding: "utf8", maxBuffer: 2 ** 28 }).trim();

const { target_directory } = JSON.parse(ask("cargo", "metadata", "--format-version", "1", "--no-deps"));
const built = join(target_directory, "release");
const folder = join(built, "bundle", "portable", "allsmith");
const { bundle } = JSON.parse(readFileSync(join(settings, "tauri.bundle.conf.json"), "utf8"));
const programName = (program) => `${basename(program)}.exe`;

/** Where each file of the installer comes from, by its place beside the app. */
function installedFiles() {
  const triple = ask("rustc", "--print", "host-tuple");
  const files = new Map([[APP, join(built, APP)]]);
  for (const program of bundle.externalBin) files.set(programName(program), join(settings, `${program}-${triple}.exe`));
  for (const [source, target] of Object.entries(bundle.resources)) {
    const [from, name] = [join(settings, dirname(source)), basename(source)];
    if (!name.startsWith("*")) files.set(target, join(from, name));
    else for (const file of readdirSync(from).filter((file) => file.endsWith(name.slice(1)))) files.set(join(target, file), join(from, file));
  }
  return files;
}

/** Windows locks a running program, so this keeps an update from stopping halfway. */
function checkUnused(file) {
  if (!existsSync(file)) return;
  try {
    closeSync(openSync(file, "r+"));
  } catch (cause) {
    throw new Error(`${file} cannot be replaced. Close allsmith and the agents that use it, then try again.`, { cause });
  }
}

if (process.argv.includes("--check")) {
  for (const name of [APP, ...bundle.externalBin.map(programName)]) checkUnused(join(folder, name));
  process.exit();
}

const files = installedFiles();
for (const name of files.keys()) checkUnused(join(folder, name));
// Anything else in the folder, such as a project, is the user's and stays.
for (const [name, source] of files) {
  mkdirSync(dirname(join(folder, name)), { recursive: true });
  copyFileSync(source, join(folder, name));
}
console.log(`${files.size} files are ready. Start ${join(folder, APP)}`);
