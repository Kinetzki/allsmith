import { screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import { fill, press, submit, tick } from "../../../test/support/form";
import { settle } from "../../../test/support/open";
import { openSheet, sizeWindow } from "../../../test/support/sheet";
import { IDS } from "../../dev/sample";
import type { Command, DrawingSheet, ViewLines } from "../../shared/contract";
import { backend } from "../../shared/ipc/backend";

beforeEach(sizeWindow);

const [HIDDEN, SMOOTH] = ["Hidden lines", "Smooth edges, such as where a rounding begins"];
const BARE: ViewLines = { hidden: false, smooth: false };

const ticked = () => [HIDDEN, SMOOTH].map((label) => screen.getByLabelText<HTMLInputElement>(label).checked);
const canApply = () => !screen.getByRole<HTMLButtonElement>("button", { name: "Apply" }).disabled;

/** What each change says about the lines of its view. */
const linesIn = (sent: Command[][]) =>
  sent.flat().map((command) => (command.type === "add_view" || command.type === "edit_view" ? command.view.lines : null));

describe("T-DRAWUI-11 which lines a view shows", () => {
  it.each([
    ["Isometric", BARE],
    ["Front", undefined],
    ["Top", undefined],
  ])("T-DRAWUI-11 begin without hidden ones only in an isometric view: %s", async (direction, lines) => {
    const { clickAt, sent } = await openSheet();
    press("Base view");
    fill("Seen from", direction);
    await clickAt(240, 60);
    expect(linesIn(sent())).toEqual([lines]);
    expect(ticked()).toEqual([lines === undefined, false]);
  });

  it("T-DRAWUI-11 are those of the view that a new one comes from", async () => {
    const lines = { hidden: false, smooth: true };
    const { clickAt, sent } = await openSheet((drawing) => {
      drawing.views[0]!.lines = lines;
    });
    press("Projected");
    await clickAt(100, 40);
    press("Section");
    fill("From view", "Top");
    fill("Position", "20");
    await submit("Place beside the view");
    expect(linesIn(sent())).toEqual([lines, lines]);
  });

  it("T-DRAWUI-11 change with Apply in the details of a view", async () => {
    const { container, sent } = await openSheet();
    const dashed = () => container.querySelector(`[data-view="${IDS.frontView}"] .dw-hidden`)!.getAttribute("d");
    press("Top, right");
    expect(ticked()).toEqual([true, false]);
    expect(dashed()).not.toBe("");

    tick(HIDDEN);
    await submit("Apply");
    await settle();
    expect(dashed()).toBe("");
    tick(HIDDEN);
    tick(SMOOTH);
    await submit("Apply");
    tick(SMOOTH);
    await submit("Apply");
    await settle();
    expect(dashed()).not.toBe("");
    expect(linesIn(sent())).toEqual([BARE, { hidden: true, smooth: true }, undefined]);

    tick(HIDDEN);
    expect(canApply()).toBe(true);
    tick(HIDDEN);
    expect(canApply()).toBe(false);
  });

  it("T-DRAWUI-11 lose the hidden ones when a view is turned to isometric, and get them back", async () => {
    const { sent } = await openSheet();
    press("Top");
    fill("Seen from", "Isometric");
    expect(ticked()).toEqual([false, false]);
    fill("Seen from", "Front");
    expect(ticked()).toEqual([true, false]);
    tick(HIDDEN);
    fill("Seen from", "Left");
    expect(ticked()).toEqual([false, false]);
    await submit("Apply");
    expect(linesIn(sent())).toEqual([BARE]);
  });

  it("T-DRAWUI-11 follow a change by someone else", async () => {
    const { fake } = await openSheet();
    press("Top");
    const [view] = fake.project.drawings[0]!.views;
    fake.change("agent", [{ type: "edit_view", drawing: IDS.drawing, view: { ...view!, lines: { hidden: false, smooth: true } } }]);
    await settle();
    expect(ticked()).toEqual([false, true]);
  });

  it("T-DRAWUI-11 are drawn apart from each other", async () => {
    const { fake, container } = await openSheet();
    const { revision, sheet } = (await backend.query.drawing(IDS.drawing)) as DrawingSheet;
    const [{ outcome }] = sheet.views as [DrawingSheet["sheet"]["views"][number]];
    if (outcome.type === "drawn") outcome.smooth.push([[61, 110], [61, 150]]);
    fake.on("drawing_render", () => ({ revision: revision + 1, sheet }));
    fake.change("agent", [{ type: "rename_project", name: "New" }]);
    await settle();
    await settle();
    const top = container.querySelector(`[data-view="${IDS.topView}"]`)!;
    expect(top.querySelector(".dw-smooth")!.getAttribute("d")).toBe("M61 110L61 150");
  });
});
