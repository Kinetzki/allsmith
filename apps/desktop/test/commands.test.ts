import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { describe, expect, it } from "vitest";

const WINDOW = resolve(import.meta.dirname, "../src");
const APP = resolve(import.meta.dirname, "../src-tauri/src");
const HANDED_IN_BY_TAURI = ["AppHandle", "State"];

const read = (folder: string, file: string) => readFileSync(join(folder, file), "utf8");

/** Every command that the window sends, with the names of its arguments. */
function sent(): Record<string, string[]> {
  const calls = read(WINDOW, "shared/ipc/backend.ts").matchAll(/call<[^(]*>\(\s*"(\w+)"(?:,\s*\{([^}]*)\})?/g);
  return Object.fromEntries(
    [...calls].map(([, command = "", args = ""]) => [
      command,
      args.split(",").flatMap((arg) => arg.split(":")[0]?.trim() || []).sort(),
    ]),
  );
}

/** Every command that the app answers, with the names of its arguments. */
function answered(): Record<string, string[]> {
  const [, handlers = ""] = /generate_handler!\[([^\]]*)\]/.exec(read(APP, "app.rs")) ?? [];
  const sources = readdirSync(APP).map((file) => read(APP, file)).join("\n");
  return Object.fromEntries(
    [...handlers.matchAll(/(\w+),/g)].map(([, command = ""]) => {
      const declared = new RegExp(`#\\[tauri::command\\]\\s*pub (?:async )?fn ${command}(?:<[^(]*>)?\\(([^)]*)\\)`).exec(sources);
      if (!declared) throw new Error(`The command ${command} was not found in the app.`);
      const args = [...(declared[1] ?? "").matchAll(/(\w+): (\w+)/g)];
      return [command, args.flatMap(([, name = "", type = ""]) => (HANDED_IN_BY_TAURI.includes(type) ? [] : name)).sort()];
    }),
  );
}

describe("the commands between the window and the app", () => {
  it("have the same names and arguments on both sides", () => {
    expect(Object.keys(answered()).length).toBeGreaterThan(20);
    expect(sent()).toEqual(answered());
  });

  it("are the ones that the stand-in for tests knows", () => {
    const known = [...read(WINDOW, "dev/fakeBackend.ts").matchAll(/case "(\w+)":/g)].map(([, command]) => command);
    expect(known.sort()).toEqual(Object.keys(answered()).sort());
  });
});
