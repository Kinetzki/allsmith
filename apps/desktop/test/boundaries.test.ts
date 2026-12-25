import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";

import { describe, expect, it } from "vitest";

const ROOT = resolve(import.meta.dirname, "../src");

const sources = readdirSync(ROOT, { recursive: true, encoding: "utf8" })
  .filter((file) => /\.tsx?$/.test(file) && !file.startsWith("generated"))
  .map((file) => file.split(sep).join("/"));

/** `app`, `shared`, `dev` for the app that is played, or `features/<name>`. */
function layerOf(file: string): string {
  const [first = "", second = ""] = file.split("/");
  return first === "features" ? `${first}/${second}` : first;
}

function importsOf(file: string): string[] {
  const text = readFileSync(join(ROOT, file), "utf8");
  return [...text.matchAll(/(?:from|import)\s*\(?\s*"([^"]+)"/g)].map(([, path = ""]) =>
    path.startsWith(".")
      ? relative(ROOT, resolve(ROOT, dirname(file), path)).split(sep).join("/")
      : path,
  );
}

/** Why an import is not allowed, or nothing when it is. */
export function problem(file: string, target: string): string | undefined {
  const [from, to] = [layerOf(file), layerOf(target)];
  const isTest = file.includes(".test.");
  const isWindow = to === "app" || to.startsWith("features/");
  if (from === "dev" && isWindow) return "the app that is played uses nothing of the window";
  if (target.startsWith("@tauri-apps") && !file.startsWith("shared/ipc/") && from !== "dev" && !isTest) {
    return "only shared/ipc talks to the app";
  }
  if (to === "generated" && file !== "shared/contract.ts") return "generated types are used through shared/contract";
  if (to === "dev" && from !== "dev" && file !== "main.tsx" && !isTest) return "the demo is not part of the app";
  if (from === "shared" && isWindow && !isTest) return "shared code knows no feature";
  if (from.startsWith("features/") && to === "app" && !isTest) return "features do not know the shell";
  if (from.startsWith("features/") && to.startsWith("features/") && from !== to) return "features do not know each other";
  if (to.startsWith("features/") && from !== to && target !== to) return "a feature is used through its index";
  return undefined;
}

describe("import boundaries", () => {
  it("covers the whole source folder", () => {
    expect(sources.length).toBeGreaterThan(100);
  });

  it("T-ARCH-04: holds for every source file", () => {
    const broken = sources.flatMap((file) =>
      importsOf(file).flatMap((target) => {
        const reason = problem(file, target);
        return reason ? [`${file} imports ${target}: ${reason}`] : [];
      }),
    );
    expect(broken).toEqual([]);
  });

  it.each([
    ["features/panels/a.tsx", "@tauri-apps/api/core"],
    ["features/panels/a.tsx", "features/sketch"],
    ["features/panels/a.tsx", "generated/Part"],
    ["shared/ui/a.tsx", "features/panels"],
    ["app/a.tsx", "features/panels/project/FeatureTree"],
    ["app/a.tsx", "dev/sample"],
    ["dev/a.ts", "features/board"],
    ["dev/a.test.ts", "app/App"],
  ])("refuses that %s imports %s", (file, target) => {
    expect(problem(file, target)).toBeDefined();
  });
});
