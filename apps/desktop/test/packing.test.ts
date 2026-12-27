import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

import { afterEach, beforeEach, describe, expect, it } from "vitest";

const ROOT = resolve(import.meta.dirname, "../../..");
const SCRIPTS = "apps/desktop/scripts";
const SIMULATOR = ["bin/ngspice.exe", "licenses/ngspice.txt", "README.txt"].map((file) => `.deps/simulator/${file}`);
/** Everything from other projects that a build has to find. */
const NEEDED = [".deps/library/kicad.parts", ".deps/router/freerouting.jar", ...SIMULATOR];

describe("packing", () => {
  let root = "";
  beforeEach(() => {
    root = mkdtempSync(join(tmpdir(), "allsmith-packing-"));
    cpSync(join(ROOT, SCRIPTS), join(root, SCRIPTS), { recursive: true });
  });
  afterEach(() => rmSync(root, { recursive: true, force: true }));

  it.each(SIMULATOR)("T-E2E-24 stops before anything is built when %s is missing", (missing) => {
    for (const file of NEEDED.filter((file) => file !== missing)) {
      mkdirSync(dirname(join(root, file)), { recursive: true });
      writeFileSync(join(root, file), "");
    }
    // Without a path to look in, no compiler is found either.
    const env = { SystemRoot: process.env.SystemRoot };
    const { status, stderr } = spawnSync(process.execPath, [join(root, SCRIPTS, "sidecars.mjs")], { encoding: "utf8", env });
    expect(status).toBe(1);
    expect(stderr).toContain(missing.replace(".deps/simulator/", ""));
    expect(stderr).toContain("Run scripts/fetch-simulator.ps1");
  });
});

it("T-E2E-24 a release brings the source that its simulator was built from", () => {
  const read = (file: string) => readFileSync(join(ROOT, file), "utf8");
  const building = read("scripts/fetch-simulator.ps1");
  const [, version] = /\$version = '(\d+)'/.exec(building) ?? [];
  const [, checksum] = /Sha256 = '(\w{64})'/.exec(building) ?? [];
  const archive = `ngspice-${version}.tar.gz`;
  const attached = read("scripts/fetch-sources.ps1").split("\n").filter((line) => line.includes(`'${archive}'`));
  expect(attached).toHaveLength(1);
  expect(attached[0]).toContain(`Sha256 = '${checksum}'`);
  expect(read(`${SCRIPTS}/licenses.mjs`)).toContain(`/${version}/${archive}"`);
});
