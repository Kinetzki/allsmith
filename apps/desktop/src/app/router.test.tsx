import { act, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, callsOf, choose, dialog, start, text } from "../../test/support/app";
import { BOARD, CIRCUIT, electronics, ITEMS } from "../../test/support/electronics";
import { submit } from "../../test/support/form";
import { settle } from "../../test/support/open";
import type { FakeBackend } from "../dev/fakeBackend";
import { IDS } from "../dev/sample";
import type { Board } from "../shared/contract";
import { type DocumentRef, openDocument, startTask } from "../shared/state/workspace";

/** The router works on the board, and the window has heard of it. */
async function startRouted(content: Partial<Board> = {}): Promise<FakeBackend> {
  const fake = await start({
    prepare: (project) => {
      Object.assign(project, electronics());
      Object.assign(project.boards[0] ?? {}, content);
    },
  });
  fake.router.start("user", ITEMS.board);
  act(() => fake.router.finishRound());
  await settle();
  return fake;
}

async function show(document: DocumentRef): Promise<void> {
  act(() => openDocument(document));
  await settle();
}

const LOCKED_CIRCUIT = "The router is working on Blinker board. Until it is done, its circuit cannot be changed.";

describe("a router that works beside what is open", () => {
  it("T-BOARDUI-03 says over the schematic why it cannot be changed, and can be stopped there", async () => {
    const fake = await startRouted();
    await show(CIRCUIT);
    expect(text("status")).toContain(LOCKED_CIRCUIT);
    await submit("Stop");
    await settle();
    expect(fake.count("routing_stop")).toBe(1);
    expect(text("status")).not.toContain(LOCKED_CIRCUIT);
    expect(text("status")).toContain(
      "Blinker board: 42 tracks and 6 vias added, 17 connections are still open. 5 pieces were left out because they would have broken a rule.",
    );
  });

  it("T-BOARDUI-03 says over the sketch of the edge why it cannot be changed", async () => {
    await startRouted({ outline: { type: "sketch", part: IDS.bracket, sketch: IDS.outline } });
    await show({ type: "part", id: IDS.bracket });
    act(() => startTask({ type: "sketch", feature: IDS.outline }));
    await settle();
    expect(text("status")).toContain(
      "The router is working on Blinker board. Until it is done, the sketch of its edge cannot be changed.",
    );
    const isOff = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name }).disabled;
    const forEditing = ["Line", "Circle", "Construction", "Change plane"];
    expect(forEditing.map(isOff)).toEqual([true, true, true, true]);
    await submit("Stop");
    await settle();
    expect(forEditing.map(isOff)).toEqual([false, false, false, false]);
  });

  it("T-BOARDUI-03 tells the result over its board alone when that is open", async () => {
    const fake = await startRouted();
    await show(BOARD);
    act(() => void fake.router.stop());
    await settle();
    expect(screen.getByRole("region", { name: "Router" }).textContent).toContain("42 tracks and 6 vias added");
    expect(text("status")).not.toContain("Blinker board: 42 tracks");
  });

  it("T-BOARDUI-03 warns in the window when it has failed", async () => {
    const fake = await startRouted();
    await show(CIRCUIT);
    const { report } = fake.router;
    if (!report) throw new Error("The router does not work.");
    const error = { code: "INTERNAL", message: "the router answered nothing", details: null } as const;
    act(() => fake.router.tell({ ...report, state: "failed", error }));
    await settle();
    expect(text("alert")).toContain("Blinker board: The router has failed. The board is as it was. The router answered nothing.");
  });
});

describe("leaving the project while the router works", () => {
  it.each([
    ["Close project", "project_close"],
    ["Exit", "window_close"],
  ])("T-SHELL-04 names the router at %s, and saves what it has done", async (entry, command) => {
    const fake = await startRouted();
    await choose(entry);
    expect(dialog().textContent).toContain(
      "The router is still working. If you save, it stops, and what it has routed until then is kept.",
    );
    expect(dialog().textContent).toContain("everything since the last save is lost, and so is the work of the router.");
    await answer("Save");
    await settle();
    expect(callsOf(fake, "routing_stop", "project_save", command).map(([name]) => name)).toEqual([
      "routing_stop",
      "project_save",
      command,
    ]);
    expect(fake.info).toBeNull();
  });

  it("T-SHELL-04 gives up its work on Discard, and goes on with it on Cancel", async () => {
    const fake = await startRouted();
    await choose("Close project");
    await answer("Cancel");
    expect(fake.router.report?.state).toBe("running");
    await choose("Close project");
    await answer("Discard");
    expect(callsOf(fake, "routing_stop", "project_save", "project_close")).toEqual([["project_close", { discard: true }]]);
    expect(fake.router.report).toBeNull();
  });

  it("T-SHELL-04 does not end the router for a save alone", async () => {
    const fake = await startRouted();
    await choose("Save");
    expect(fake.count("project_save")).toBe(1);
    expect(fake.count("routing_stop")).toBe(0);
  });
});
