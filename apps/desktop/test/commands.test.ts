import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { describe, expect, it } from "vitest";

const WINDOW = resolve(import.meta.dirname, "../src");
const APP = resolve(import.meta.dirname, "../src-tauri/src");
/** Where the stand-in for the app tells one command from another. */
const STAND_IN = ["dev/fakeBackend.ts", "dev/ownLibrary.ts"];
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
  const files = readdirSync(APP, { recursive: true, encoding: "utf8" }).filter((file) => file.endsWith(".rs"));
  const sources = files.map((file) => read(APP, file)).join("\n");
  return Object.fromEntries(
    [...handlers.matchAll(/(\w+),/g)].map(([, command = ""]) => {
      const declared = new RegExp(`#\\[tauri::command\\]\\s*pub (?:async )?fn ${command}(?:<[^(]*>)?\\(([^)]*)\\)`).exec(sources);
      if (!declared) throw new Error(`The command ${command} was not found in the app.`);
      const args = [...(declared[1] ?? "").matchAll(/(\w+): (\w+)/g)];
      const sent = args.flatMap(([, name = "", type = ""]) => (HANDED_IN_BY_TAURI.includes(type) ? [] : asSent(name)));
      return [command, sent.sort()];
    }),
  );
}

/** Tauri expects `despite_problems` as `despiteProblems`, unless a command says otherwise. */
const asSent = (name: string): string => name.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase());

describe("the commands between the window and the app", () => {
  it("have the same names and arguments on both sides", () => {
    expect(Object.keys(answered()).length).toBeGreaterThan(20);
    expect(sent()).toEqual(answered());
  });

  it("are the ones that the stand-in for tests knows", () => {
    const answers = STAND_IN.map((file) => read(WINDOW, file)).join("\n");
    const known = [...answers.matchAll(/case "(\w+)":/g)].map(([, command]) => command);
    expect(known.sort()).toEqual(Object.keys(answered()).sort());
  });
});
