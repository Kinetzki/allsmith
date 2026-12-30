import { act, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { open } from "../../../../test/support/assembly";
import { ON_BOARD, onlyBoard, PLACE, TAKE_R1_OFF, withBoardInAssembly } from "../../../../test/support/boardInAssembly";
import { ITEMS } from "../../../../test/support/electronics";
import { facts } from "../../../../test/support/flat";
import { press } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import type { Project } from "../../../shared/contract";
import { selectComponent, selection } from "../../../shared/state/selection";

const remark = () => screen.queryByText(/^allsmith has made up a simple body/)?.textContent;

async function pick(item: string, prepare?: (project: Project) => void) {
  const fake = await open((project) => {
    withBoardInAssembly(project);
    prepare?.(project);
  });
  act(() => selectComponent({ instance: PLACE, item }));
  return fake;
}

describe("T-VIEW-04 the details of a component on a board", () => {
  it("T-VIEW-04 are its reference, value, footprint and board", async () => {
    await pick(ON_BOARD.r1);
    expect(screen.getByRole("region", { name: "R1" })).toBeDefined();
    expect(facts()).toEqual([
      ["Reference", "R1"],
      ["Value", "10k"],
      ["Footprint", "R_0603"],
      ["Board", "Blinker board"],
    ]);
  });

  it("T-VIEW-04 tell a simple body from a shape: only that has a reason and a height", async () => {
    await pick(ON_BOARD.r1);
    expect(remark()).toBeUndefined();
    expect(screen.queryByLabelText("Height")).toBeNull();
    act(() => selectComponent({ instance: PLACE, item: ON_BOARD.j1 }));
    expect(remark()).toBe("allsmith has made up a simple body for it. Its footprint has no 3D shape.");
    expect(screen.getByLabelText<HTMLInputElement>("Height").value).toBe("8.5");
  });

  it("T-VIEW-04 no longer speak of a simple body once the 3D shape is there", async () => {
    const fake = await pick(ON_BOARD.r1);
    fake.loading.add(ITEMS.resistorFootprint);
    await act(() => fake.emit({ type: "shapes_loaded", boards: [ITEMS.board] }));
    await settle();
    expect(remark()).toBe("allsmith has made up a simple body for it. Its 3D shape is still loading.");
    await act(() => fake.loadShapes());
    await settle();
    expect(remark()).toBeUndefined();
  });

  it("T-VIEW-04 name a loose footprint without a reference by its footprint", async () => {
    await pick(ON_BOARD.h1, ({ boards }) => {
      for (const loose of boards[0]?.loose ?? []) Object.assign(loose, { reference: "", value: "" });
    });
    expect(screen.getByRole("region", { name: "MountingHole" })).toBeDefined();
    expect(facts().slice(0, 2)).toEqual([["Reference", "None"], ["Value", "None"]]);
  });

  it("T-VIEW-04 go with the selection", async () => {
    await pick(ON_BOARD.r1);
    press("Clear the selection");
    expect(selection.get().component).toBeNull();
    expect(facts()).toEqual([]);
  });

  it("T-VIEW-04 are gone with the component", async () => {
    const fake = await pick(ON_BOARD.r1);
    await changeAs(fake, "agent", [TAKE_R1_OFF]);
    expect(facts()).toEqual([]);
  });

  it("T-VIEW-04 know the same component on two places of a board apart", async () => {
    await pick(ON_BOARD.j1, ({ assemblies }) => void assemblies[0]?.instances.push({ ...onlyBoard(), id: "another", name: "Spare" }));
    press("Show the list");
    const current = screen.getAllByRole("button", { name: /^J1 on/ }).filter((row) => row.getAttribute("aria-current") === "true");
    expect(current.map(({ textContent }) => textContent)).toEqual(["J1 on Blinker board"]);
  });
});
