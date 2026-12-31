import { act, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { choose, start, text } from "../../test/support/app";
import { ASSEMBLY, boxed, COIL, heightOf, ON_BOARD, PLACE, REMOVE_PLACE, withBoardInAssembly } from "../../test/support/boardInAssembly";
import { ITEMS } from "../../test/support/electronics";
import { FakeRenderer } from "../../test/support/fakeRenderer";
import { facts, lendRenderer } from "../../test/support/flat";
import { press, submit } from "../../test/support/form";
import { changeAs, settle } from "../../test/support/open";
import { IDS } from "../dev/sample";
import type { BoxedComponent, Exported } from "../shared/contract";
import { createWasmRenderer } from "../shared/renderer/wasm";
import { selectComponent } from "../shared/state/selection";
import { openDocument, workspace } from "../shared/state/workspace";

type SwitchedOff = Exported["switched_off"][number];

const PATH = "C:\\Projects\\Bracket\\case.step";
const [J1, L1, L2] = [boxed(ON_BOARD.j1, "J1", true), boxed(ON_BOARD.l1, "L1", false), boxed(ON_BOARD.l2, "L2", false)];
const PART = { type: "part", id: IDS.bracket } as const;

async function startInAssembly(prepare = withBoardInAssembly) {
  const fake = await start({ prepare });
  act(() => openDocument(ASSEMBLY));
  await settle();
  return fake;
}

async function exportWith(boxes: BoxedComponent[], unknown_heights: BoxedComponent[], switched_off: SwitchedOff[] = []) {
  const fake = await startInAssembly();
  fake.on("exchange_export", () => ({ path: PATH, boxes, unknown_heights, left_out: [], switched_off }));
  await choose("Export STEP…");
  return fake;
}

describe("T-PANEL-06 exporting an assembly with a board", () => {
  it.each<[string, BoxedComponent[], BoxedComponent[], "alert" | "status", string]>([
    ["one simple body", [J1], [], "status", "1 component is a simple body."],
    ["several simple bodies", [J1, J1], [], "status", "2 components are simple bodies."],
    ["one that is missing", [], [L1], "alert", "1 component of unknown height is missing in the file."],
    ["simple bodies and missing ones", [J1, J1, J1], [L1, L2], "alert", "3 components are simple bodies, 2 of unknown height are missing in the file."],
  ])("T-PANEL-06 says what the file holds in place of 3D shapes: %s", async (_, boxes, missing, role, said) => {
    await exportWith(boxes, missing);
    expect(text(role)).toContain(`Exported to ${PATH}. ${said}`);
  });

  it("T-PANEL-66 names steps that are switched off as well, and still leads to the list", async () => {
    const off = (feature: string) => ({ part: "Case", feature });
    await exportWith([J1], [], [off("Hole 1"), off("Rib")]);
    expect(text("status")).toContain("1 component is a simple body. Hole 1 of Case and Rib of Case are switched off.");
    const notice = document.querySelector<HTMLElement>(".ap-notice")!;
    expect(within(notice).getByRole("button", { name: "Show the list" })).toBeDefined();
  });

  it("T-PANEL-06 leads to the list, also from another document", async () => {
    await exportWith([], [L1, L2]);
    act(() => openDocument(PART));
    const notice = screen.getByRole("alert");
    press("Show the list");
    await settle();
    expect(workspace.get()).toMatchObject({ document: ASSEMBLY, task: { type: "boxed_components" } });
    expect(screen.getByRole("region", { name: "Missing 3D shapes" })).toBeDefined();
    expect(notice.isConnected).toBe(false);
  });

  it("T-PANEL-06 leads nowhere when the assembly was deleted meanwhile", async () => {
    const fake = await exportWith([], [L1]);
    act(() => openDocument(PART));
    await changeAs(fake, "agent", [{ type: "delete_assembly", assembly: IDS.assembly }]);
    press("Show the list");
    expect(workspace.get()).toMatchObject({ document: PART, task: { type: "none" } });
  });

  it("T-PANEL-06 says only where the file is when everything has a 3D shape", async () => {
    await exportWith([], []);
    expect(document.querySelector(".ap-notice")?.textContent).toBe(`Exported to ${PATH}`);
  });
});

describe("T-PANEL-44 an assembly without anything", () => {
  it("T-PANEL-44 says in the view and beside it what to begin with", async () => {
    vi.mocked(createWasmRenderer).mockImplementation(async () => new FakeRenderer());
    await startInAssembly(({ assemblies }) => assemblies.forEach((assembly) => (assembly.instances = [])));
    await settle();
    expect(screen.getAllByText("Insert a part or a board to start.")).toHaveLength(2);
  });
});

describe("T-VIEW-04 from an assembly to the board", () => {
  it("T-VIEW-04 shows a component on its board, where it is selected", async () => {
    await startInAssembly();
    act(() => selectComponent({ instance: PLACE, item: ON_BOARD.r1 }));
    lendRenderer();
    await submit("Show on the board");
    await settle();
    expect(workspace.get().document).toEqual({ type: "board", id: ITEMS.board });
    expect(facts()[0]).toEqual(["Reference", "R1"]);
  });

  it("T-VIEW-04 says below the tools how many components have no 3D shape, and follows the project", async () => {
    const fake = await startInAssembly();
    expect(screen.getByText("3 components have no 3D shape.")).toBeDefined();
    await changeAs(fake, "agent", [heightOf(COIL, 4)]);
    // A height is no 3D shape.
    expect(screen.getByText("3 components have no 3D shape.")).toBeDefined();
    await changeAs(fake, "agent", [REMOVE_PLACE]);
    expect(screen.queryByText(/no 3D shape/)).toBeNull();
  });
});
