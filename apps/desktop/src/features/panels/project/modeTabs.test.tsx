import { act, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { BOARD, CIRCUIT, electronics, ITEMS } from "../../../../test/support/electronics";
import { submit, turnTo } from "../../../../test/support/form";
import { changeAs, openSample, settle } from "../../../../test/support/open";
import { HOLES, OPEN, spoil, TOUCHING } from "../../../../test/support/problems";
import { id, IDS } from "../../../dev/sample";
import type { Command, Project } from "../../../shared/contract";
import { enterProject } from "../../../shared/state/session";
import { openDocument, startTask, workspace } from "../../../shared/state/workspace";
import { ModeTabs } from "./ModeTabs";

const PLATE = { type: "part", id: IDS.bracket } as const;
const PIN = { type: "part", id: IDS.pin } as const;
const ASSEMBLY = { type: "assembly", id: IDS.assembly } as const;
const NEW_DRAWING: Command = {
  type: "add_drawing",
  id: id(900),
  name: "Sheet",
  sheet: { width: 420, height: 297, scale: 1, projection: "first" },
};

async function open(prepare: (project: Project) => void = (project) => Object.assign(project, electronics())) {
  const fake = await openSample(prepare);
  render(<ModeTabs />);
  await settle();
  return fake;
}

const withoutDrawings = (project: Project) => (project.drawings = []);
const withNothing = (project: Project) => Object.assign(project, { parts: [], assemblies: [], drawings: [] });

const tabs = () => screen.getAllByRole("button");
const chosen = () => tabs().filter((tab) => tab.getAttribute("aria-current") === "page").map(({ textContent }) => textContent);
const shown = () => workspace.get().document;

describe("T-PANEL-12 the tabs of the modes", () => {
  it("T-PANEL-12 are there for each kind of document, with that of the open one chosen", async () => {
    await open();
    expect(tabs().map(({ textContent }) => textContent)).toEqual(["Parts", "Assemblies", "Drawings", "Circuits", "Boards"]);
    expect([chosen(), shown()]).toEqual([["Parts"], PLATE]);
  });

  it("T-PANEL-12 open the first document of a mode, and later what was open there last", async () => {
    await open();
    act(() => openDocument(PIN));
    await turnTo("Assemblies");
    expect([chosen(), shown()]).toEqual([["Assemblies"], ASSEMBLY]);
    await turnTo("Parts");
    expect([chosen(), shown()]).toEqual([["Parts"], PIN]);
  });

  it.each([
    ["Boards", BOARD],
    ["Circuits", { type: "symbol", id: ITEMS.resistorSymbol }],
    ["Boards", { type: "footprint", id: ITEMS.resistorFootprint }],
  ] as const)("T-PANEL-12 turn to %s when something of it is opened elsewhere", async (mode, document) => {
    await open();
    act(() => openDocument(document));
    expect(chosen()).toEqual([mode]);
  });

  it("T-PANEL-12 end what the user is in the middle of only when another one is clicked", async () => {
    await open();
    act(() => startTask({ type: "new_sketch" }));
    await turnTo("Parts");
    expect(workspace.get().task).toEqual({ type: "new_sketch" });
    await turnTo("Boards");
    expect(workspace.get().task).toEqual({ type: "none" });
  });

  it("T-PANEL-12 open the first document when the last one was deleted meanwhile", async () => {
    const fake = await open();
    act(() => openDocument(PIN));
    await turnTo("Boards");
    await changeAs(fake, "agent", [
      { type: "delete_assembly", assembly: IDS.assembly },
      { type: "delete_part", part: IDS.pin },
    ]);
    await turnTo("Parts");
    expect(shown()).toEqual(PLATE);
  });

  it("T-PANEL-12 stay in a mode without documents until it gets one", async () => {
    const fake = await open(withoutDrawings);
    await turnTo("Drawings");
    expect([chosen(), shown()]).toEqual([["Drawings"], null]);
    await changeAs(fake, "agent", [{ type: "rename_part", part: IDS.bracket, name: "Lid" }]);
    expect([chosen(), shown()]).toEqual([["Drawings"], null]);
    await changeAs(fake, "agent", [NEW_DRAWING]);
    expect([chosen(), shown()]).toEqual([["Drawings"], { type: "drawing", id: id(900) }]);
  });

  it("T-PANEL-12 follow the first document of an empty project, whatever it is", async () => {
    const fake = await open(withNothing);
    expect([chosen(), shown()]).toEqual([["Parts"], null]);
    await changeAs(fake, "agent", [NEW_DRAWING]);
    expect(chosen()).toEqual(["Drawings"]);
  });

  it("T-PANEL-12 forget what was open when a project is opened", async () => {
    const fake = await open();
    act(() => openDocument(PIN));
    await turnTo("Boards");
    const { info } = fake;
    if (!info) throw new Error("No project is open.");
    await act(() => enterProject(info));
    expect([chosen(), shown()]).toEqual([["Parts"], PLATE]);
    expect(Object.keys(workspace.get().latest)).toEqual(["part"]);
  });

  it("T-PANEL-07 tell how much is wrong with all circuits or boards", async () => {
    const fake = await open();
    await spoil(fake, CIRCUIT, [HOLES, HOLES]);
    await spoil(fake, BOARD, [TOUCHING, OPEN, HOLES]);
    const [circuits, boards] = tabs().slice(3);
    expect([circuits?.title, circuits?.textContent]).toEqual(["2 warnings", "Circuits2"]);
    expect([boards?.title, boards?.textContent]).toEqual(["2 errors, 1 warning", "Boards2"]);
    await submit("Boards, 2 errors, 1 warning");
    expect(shown()).toEqual(BOARD);
    await spoil(fake, BOARD, []);
    expect(tabs().at(-1)?.textContent).toBe("Boards");
  });
});
