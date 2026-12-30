import { invoke } from "@tauri-apps/api/core";
import { describe, expect, it } from "vitest";

import type { Command, Recovery } from "../shared/contract";
import { backend } from "../shared/ipc/backend";
import { FakeBackend } from "./fakeBackend";
import { IDS, sampleProject } from "./sample";

const MISSING = IDS.joint;
const RENAME: Command = { type: "rename_part", part: IDS.bracket, name: "Lid" };

function open(recovery: Recovery = "none"): FakeBackend {
  const fake = new FakeBackend(sampleProject()).install();
  if (fake.info) fake.info.recovery = recovery;
  return fake;
}

const refused = (code: string) => expect.objectContaining({ code });
const namesOf = (fake: FakeBackend) => fake.project.parts.map(({ name }) => name);

describe("the stand-in for the app refuses what the app refuses", () => {
  it("knows no other commands", async () => {
    open();
    await expect(invoke("project_explode")).rejects.toThrow("project_explode");
  });

  it.each([
    ["creating", () => backend.project.create(false)],
    ["opening", () => backend.project.openFolder(false)],
    ["opening a recent one", () => backend.project.openRecent("C:\\Projects\\Bracket", false)],
    ["closing", () => backend.project.close(false)],
    ["ending", () => backend.window.close(false)],
  ])("never loses unsaved work by %s without being told to", async (_, leave) => {
    const fake = open();
    fake.change("user", [RENAME]);
    await expect(leave()).rejects.toEqual(refused("UNSAVED_WORK"));
    expect(fake.dirty).toBe(true);
    expect(fake.info).not.toBeNull();
  });

  it.each([
    ["snapshot", () => backend.query.snapshot(null)],
    ["save", () => backend.project.save()],
    ["change", () => backend.change.apply([RENAME])],
    ["undo", () => backend.change.undo()],
    ["reload", () => backend.project.reload()],
    ["cancel", () => backend.change.cancelTransaction()],
  ])("answers no %s without a project", async (_, ask) => {
    new FakeBackend(sampleProject(), false).install();
    await expect(ask()).rejects.toEqual(refused("NOT_FOUND"));
  });

  it.each([
    ["part", () => backend.query.topology({ part: MISSING })],
    ["part to preview", () => backend.change.preview(MISSING, [])],
    ["assembly", () => backend.query.interference(MISSING, 0)],
    ["assembly to list", () => backend.query.billOfMaterials(MISSING)],
    ["model", () => backend.query.sceneChanges({ type: "part", id: MISSING }, {}, false)],
    ["drawing", () => backend.query.drawing(MISSING)],
  ])("finds no %s that is not there", async (_, ask) => {
    open();
    await expect(ask()).rejects.toEqual(refused("NOT_FOUND"));
  });

  it("changes nothing before the user decided about the work of a crash", async () => {
    open("available");
    for (const change of [() => backend.change.apply([RENAME]), backend.change.undo, backend.change.redo, backend.project.save]) {
      await expect(change()).rejects.toEqual(refused("RECOVERY_PENDING"));
    }
  });

  it("names steps back and forth like the app, and says when there is none", async () => {
    const fake = open();
    const labels: string[] = [];
    await backend.on.session((event) => void (event.type === "changed" && labels.push(event.label)));
    await backend.change.apply([RENAME], "Rename");
    await backend.change.undo();
    await expect(backend.change.undo()).rejects.toEqual(refused("NOTHING_TO_UNDO"));
    await backend.change.redo();
    await expect(backend.change.redo()).rejects.toEqual(refused("NOTHING_TO_REDO"));
    expect(labels).toEqual(["Rename", "Undo: Rename", "Redo: Rename"]);
    expect(namesOf(fake)).toContain("Lid");
  });

  it("opens the folder that was asked for, if the user has opened it before", async () => {
    const fake = open();
    fake.settings.recent = ["D:\\Lamp", "C:\\Projects\\Bracket"];
    expect(await backend.project.openRecent("D:\\Lamp", false)).toMatchObject({ folder: "D:\\Lamp", recovery: "none" });
    await expect(backend.project.openRecent("C:\\Windows", false)).rejects.toEqual(refused("INVALID_ARGS"));
    expect(fake.info?.folder).toBe("D:\\Lamp");
  });

  it.each([
    ["reloading", () => backend.project.reload()],
    ["opening again", () => backend.project.openFolder(true)],
  ])("goes back to what was saved by %s", async (_, again) => {
    const fake = open();
    await backend.change.apply([RENAME]);
    await backend.project.save();
    await backend.change.apply([{ ...RENAME, name: "Not saved" }]);
    await again();
    expect(namesOf(fake)).toContain("Lid");
    expect([fake.dirty, fake.snapshot().undo]).toEqual([false, null]);
  });
});
