import { emit } from "@tauri-apps/api/event";
import { act, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { callsOf, dialog, RENAME, shortcut, start, text } from "../../test/support/app";
import { settle } from "../../test/support/open";
import type { FakeBackend } from "../dev/fakeBackend";
import type { ProjectInfo } from "../shared/contract";
import { session } from "../shared/state/session";

const LAMP: ProjectInfo = { folder: "D:\\Agents\\Lamp", recovery: "none", is_drive_fragile: false };

async function agentOpens(fake: FakeBackend, project: ProjectInfo | null): Promise<void> {
  fake.info = project;
  await emit("project-switched");
  await settle();
  await settle();
}

const shownFolder = () => session.get().project?.folder ?? null;

const isAtStart = () => screen.queryByRole("heading", { name: "allsmith" }) !== null;

describe("T-PANEL-22 an agent on the port switches the project", () => {
  it("T-PANEL-22 the window shows the one that is open now, and none once it is closed", async () => {
    const fake = await start({ isOpen: false });
    expect(isAtStart()).toBe(true);
    await agentOpens(fake, LAMP);
    expect([shownFolder(), isAtStart()]).toEqual([LAMP.folder, false]);
    expect(screen.getByRole("button", { name: "Plate" })).toBeDefined();
    await agentOpens(fake, null);
    expect([shownFolder(), isAtStart()]).toEqual([null, true]);
    expect(callsOf(fake, "project_open_folder", "project_open_recent", "project_create", "project_close")).toEqual([]);
  });

  it("T-PANEL-22 reads a project again that stays the same folder", async () => {
    const fake = await start();
    const { epoch } = session.get();
    await agentOpens(fake, fake.info);
    expect(session.get().epoch).toBe(epoch + 1);
  });

  it("T-PANEL-22 asks the user about unsaved work that the other project has left from a crash", async () => {
    const fake = await start();
    await agentOpens(fake, { ...LAMP, recovery: "available" });
    expect(dialog().textContent).toContain("Restore unsaved work?");
  });

  it("T-PANEL-22 follows once more when the user was opening one at the same moment", async () => {
    const fake = await start();
    let finish = () => {};
    const theirs = { ...LAMP, folder: "C:\\Projects\\Theirs" };
    fake.on("project_open_folder", () => new Promise((resolve) => (finish = () => resolve(theirs))));
    await shortcut("o");
    await agentOpens(fake, LAMP);
    expect(text("status")).toContain("Working…");
    finish();
    await settle();
    await settle();
    expect(shownFolder()).toBe(LAMP.folder);
    expect(text("status")).not.toContain("Working…");
  });
});

describe("T-PANEL-22 an agent restores what a crash has left", () => {
  const restoredByAgent = (fake: FakeBackend) => {
    if (fake.info) fake.info = { ...fake.info, recovery: "none" };
    fake.change("agent", [RENAME], "Recover unsaved work");
  };

  it("T-PANEL-22 the question about it goes away and its result is shown", async () => {
    const fake = await start({ recovery: "available" });
    expect(dialog().textContent).toContain("Restore unsaved work?");
    act(() => restoredByAgent(fake));
    await settle();
    await settle();
    expect(screen.queryByRole("dialog")).toBeNull();
    const tree = within(screen.getByRole("navigation", { name: "Project" }));
    expect(tree.getByRole("button", { name: "New name" })).toBeDefined();
    expect(callsOf(fake, "project_recover")).toEqual([]);
  });

  it("T-PANEL-22 the question stays as long as the work is only waiting", async () => {
    const fake = await start({ recovery: "available" });
    await act(() => fake.emit({ type: "saved", revision: fake.revision }));
    await settle();
    expect(dialog().textContent).toContain("Restore unsaved work?");
  });
});
