import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { ASSEMBLY, BRACKET, open, PIN, shape } from "../../../../test/support/assembly";
import {
  boxed,
  COIL,
  DELETE_BOARD,
  heightOf,
  LOADING,
  ON_BOARD,
  onlyBoard,
  PLACE,
  REMOVE_EDGE,
  withBoard,
  withBoardInAssembly,
} from "../../../../test/support/boardInAssembly";
import { enter, reasons } from "../../../../test/support/details";
import { ITEMS } from "../../../../test/support/electronics";
import { fill, holdBack, pickOn, press, submit } from "../../../../test/support/form";
import { readable } from "../../../../test/support/ids";
import { changeAs, settle } from "../../../../test/support/open";
import { IDS } from "../../../dev/sample";
import type { InterferenceReport } from "../../../shared/contract";
import { selection } from "../../../shared/state/selection";
import { startTask, workspace } from "../../../shared/state/workspace";

const J1 = { instance: PLACE, item: ON_BOARD.j1 };
const L1 = { instance: PLACE, item: ON_BOARD.l1 };

const report = (content: Partial<InterferenceReport>): InterferenceReport => ({
  overlaps: [],
  unknown_heights: [],
  boxes: [],
  without_body: {},
  ...content,
});

const panel = (name: string) => screen.getByRole("region", { name });
const texts = (name: string) => [...panel(name).querySelectorAll("p")].map(({ textContent }) => textContent);
const row = (name: string) => screen.getByRole("button", { name }).closest("li")!;
const line = () => screen.getByRole("button", { name: "Show the list" }).parentElement?.querySelector("p")?.textContent;

async function check() {
  press("Interference");
  await settle();
  await settle();
}

describe("T-PANEL-06 a board in an assembly", () => {
  it("T-PANEL-06 offers boards below parts and puts one in", async () => {
    const fake = await open(withBoard);
    act(() => startTask({ type: "insert_part" }));
    const groups = [...screen.getByLabelText("Part or board").querySelectorAll("optgroup")];
    expect(groups.map(({ label, children }) => [label, ...[...children].map(({ textContent }) => textContent)])).toEqual([
      ["Parts", "Bracket plate", "Pin block"],
      ["Boards", "Blinker board"],
    ]);
    fill("Part or board", "Blinker board");
    await submit("Insert");
    expect(readable(fake.applied[0]?.commands)).toEqual([
      {
        type: "add_instance",
        assembly: ASSEMBLY,
        instance: { ...onlyBoard(), id: "#1", placement: { translation: [0, 0, 0], rotation: [0, 0, 0, 1] } },
      },
    ]);
    // It has no name of its own, so it goes by that of the board.
    expect(row("Blinker board")).toBeDefined();
  });

  it("T-PANEL-06 can start an assembly with a board when there are no parts", async () => {
    const fake = await open((project) => {
      withBoard(project);
      project.parts = [];
      for (const assembly of project.assemblies) assembly.instances = [];
    });
    act(() => startTask({ type: "insert_part" }));
    await submit("Insert");
    expect(fake.applied[0]?.commands[0]).toMatchObject({ instance: { board: ITEMS.board, grounded: true } });
  });

  it("T-PANEL-06 places a board like a part", async () => {
    const fake = await open(withBoardInAssembly);
    fireEvent.click(screen.getByRole("button", { name: "Blinker board" }));
    fill("Position Z", "14");
    await submit("Apply");
    expect(fake.applied[0]?.commands).toEqual([
      {
        type: "place_instance",
        assembly: ASSEMBLY,
        instance: PLACE,
        placement: { translation: [0, 60, 14], rotation: [0, 0, 0, 1] },
        grounded: false,
      },
    ]);
  });

  it("T-PANEL-06 joins a face of the plate with one of a part", async () => {
    const fake = await open(withBoardInAssembly);
    press("Joint");
    await pickOn({ part: IDS.bracket }, "face", 1, BRACKET);
    await pickOn({ board: ITEMS.board }, "face", 0, PLACE);
    expect(screen.getByText("Face of Blinker board")).toBeDefined();
    await submit("Add");
    expect(fake.applied[0]?.commands[0]).toMatchObject({
      type: "add_joint",
      joint: {
        parent: { instance: BRACKET, at: shape("face", `${IDS.plate}/top`) },
        child: { instance: PLACE, at: shape("face", `${ITEMS.board}/bottom`) },
      },
    });
  });

  it("T-PANEL-06 marks the place of a deleted board, whose joints and overlaps can still be named", async () => {
    const fake = await open(withBoardInAssembly);
    await changeAs(fake, "agent", [DELETE_BOARD]);
    expect(row("a deleted board").textContent).toContain("Its board was deleted.");
    expect(screen.queryByRole("button", { name: "Show the list" })).toBeNull();
    fake.on("query_interference", () =>
      report({ overlaps: [{ a: PLACE, a_component: { item: ON_BOARD.j1, reference: "J1" }, b: PIN, b_component: null, volume: 2 }] }),
    );
    await check();
    expect(screen.getByRole("button", { name: "J1 on a deleted board and Pin block 1" })).toBeDefined();
  });

  it("T-PANEL-06 says why a board has no body, and leads to it", async () => {
    const fake = await open(withBoardInAssembly);
    await changeAs(fake, "agent", [REMOVE_EDGE]);
    expect(row("Blinker board").textContent).toContain("The board has no edge yet.");
    await check();
    expect(texts("Interference")).toEqual([
      "No overlaps found. 1 board was not compared.",
      "Blinker board was not compared. The board has no edge yet.",
    ]);
    fireEvent.click(within(row("Blinker board")).getByRole("button", { name: "Open the board" }));
    expect(workspace.get().document).toEqual({ type: "board", id: ITEMS.board });
  });

  it("T-PANEL-06 counts a board as one row of the bill of materials", async () => {
    await open((project) => {
      withBoardInAssembly(project);
      project.assemblies[0]?.instances.push({ ...onlyBoard(), id: "another" });
    });
    press("Materials");
    await settle();
    const [, ...rows] = screen.getAllByRole("row");
    expect(rows.map(({ textContent }) => textContent)).toEqual(["Bracket plate1", "Pin block1", "Blinker board2"]);
  });
});

describe("T-PANEL-06 interference with a board", () => {
  const J1_AND_PIN = { a: PIN, a_component: null, b: PLACE, b_component: { item: ON_BOARD.j1, reference: "J1" }, volume: 12 };
  const PLATE_AND_PIN = { a: PIN, a_component: null, b: PLACE, b_component: null, volume: 3 };

  it("T-PANEL-06 names the component first, and selects it at a click", async () => {
    const fake = await open(withBoardInAssembly);
    fake.on("query_interference", () => report({ overlaps: [J1_AND_PIN, PLATE_AND_PIN] }));
    await check();
    const [, ...rows] = screen.getAllByRole("row");
    expect(rows.map(({ textContent }) => textContent)).toEqual([
      "J1 on Blinker board and Pin block 112\u00a0mm³",
      "Pin block 1 and Blinker board3\u00a0mm³",
    ]);
    press("J1 on Blinker board and Pin block 1");
    expect(selection.get().component).toEqual(J1);
    expect(screen.getByRole("button", { name: /^J1 on/ }).getAttribute("aria-current")).toBe("true");
  });

  it("T-PANEL-06 lists unknown heights next to the overlaps, with a field for the height", async () => {
    const fake = await open(withBoardInAssembly);
    const unknown_heights = [boxed(ON_BOARD.l1, "L1", false), boxed(ON_BOARD.l2, "L2", false)];
    fake.on("query_interference", () => report({ overlaps: [J1_AND_PIN], unknown_heights }));
    await check();
    expect(screen.getAllByRole("row")).toHaveLength(2);
    const missing = within(panel("Not compared"));
    expect(missing.getByText("2 components were not compared, because nobody has entered how high they are.")).toBeDefined();
    expect(missing.getByRole("group", { name: /^Its footprint has no 3D shape\./ })).toBeDefined();
    fireEvent.click(missing.getByRole("button", { name: "L1" }));
    expect(selection.get().component).toEqual(L1);
    await enter("Height", "3 mm");
    expect(fake.applied.map(({ commands }) => commands)).toEqual([[heightOf(COIL, 3)]]);
    expect(screen.getByText("The assembly has changed since this was checked.")).toBeDefined();
    // What was found stays, so that the other heights can be entered as well.
    expect(screen.getAllByRole("row")).toHaveLength(2);
  });

  it.each<[string, Partial<InterferenceReport>, string]>([
    ["everything was compared", {}, "No parts overlap."],
    ["a height is unknown", { unknown_heights: [boxed(ON_BOARD.l1, "L1", false)] }, "No overlaps found. 1 component was not compared."],
    [
      "heights are unknown and a board has no body",
      { unknown_heights: [boxed(ON_BOARD.l1, "L1", false), boxed(ON_BOARD.l2, "L2", false)], without_body: { [PLACE]: "gone" } },
      "No overlaps found. 2 components and 1 board were not compared.",
    ],
  ])("T-PANEL-06 says what it found when %s", async (_, content, text) => {
    const fake = await open(withBoardInAssembly);
    fake.on("query_interference", () => report(content));
    await check();
    expect(texts("Interference")[0]).toBe(text);
  });

  it("T-PANEL-06 says how many were compared as boxes", async () => {
    const fake = await open(withBoardInAssembly);
    fake.on("query_interference", () => report({ boxes: [boxed(ON_BOARD.j1, "J1", true, LOADING)] }));
    await check();
    expect(texts("Interference")).toEqual([
      "No parts overlap.",
      "1 component was compared as boxes, because their 3D shapes are not loaded.",
    ]);
  });

  it("T-PANEL-06 stays usable while it is checking, and marks an answer that came too late", async () => {
    const fake = await open(withBoardInAssembly);
    const answer = holdBack(fake, "query_interference", () => report({}));
    press("Interference");
    expect(screen.getByText("Checking…")).toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: "Delete Pin block 1" }));
    await settle();
    expect(fake.applied).toHaveLength(1);
    await answer();
    expect(texts("Interference")).toEqual(["No parts overlap.", "The assembly has changed since this was checked."]);
  });
});

describe("T-PANEL-06 components without a 3D shape", () => {
  it("T-PANEL-06 counts them below the tools and lists them by reason and footprint", async () => {
    await open(withBoardInAssembly);
    expect(line()).toBe("3 components have no 3D shape.");
    press("Show the list");
    const list = panel("Shown as boxes");
    expect([...list.querySelectorAll("h3")].map(({ textContent }) => textContent)).toEqual(["Its footprint has no 3D shape. 3"]);
    const kinds = ["Header 1x02", "Coil 5 mm"].map((name) => within(within(list).getByRole("group", { name })));
    expect(kinds.map((kind) => kind.getAllByRole("button").map(({ textContent }) => textContent))).toEqual([["J1"], ["L1", "L2"]]);
    fireEvent.click(within(list).getByRole("button", { name: "L1" }));
    expect(selection.get().component).toEqual(L1);
    expect(within(list).getByRole("button", { name: "L1" }).getAttribute("aria-current")).toBe("true");
  });

  it("T-PANEL-06 is silent when nothing is shown as a box", async () => {
    const fake = await open();
    expect(screen.queryByRole("button", { name: "Show the list" })).toBeNull();
    expect(fake.count("query_boxed_components")).toBe(0);
    act(() => startTask({ type: "boxed_components" }));
    expect(texts("Shown as boxes")).toEqual(["No component is shown as a box."]);
  });

  it("T-PANEL-06 says how many 3D shapes are still loading, until they are there", async () => {
    const fake = await open((project) => {
      withBoardInAssembly(project);
    });
    fake.loading.add(ITEMS.resistorFootprint).add(ITEMS.holeFootprint);
    await act(() => fake.emit({ type: "shapes_loaded", boards: [ITEMS.board] }));
    await settle();
    expect(line()).toBe("The 3D shapes of 2 components are still loading. 3 components have no 3D shape.");
    press("Show the list");
    // What will be there soon needs no attention, so it comes last.
    const reasons = [...panel("Shown as boxes").querySelectorAll("h3 > span:first-child")];
    expect(reasons.map(({ textContent }) => textContent)).toEqual(["Its footprint has no 3D shape.", "Its 3D shape is still loading."]);
    await act(() => fake.loadShapes());
    await settle();
    expect(line()).toBe("3 components have no 3D shape.");
  });

  it("T-PANEL-06 asks for the list again only for boards that stand here, and once for many events", async () => {
    const fake = await open(withBoardInAssembly);
    const asked = () => fake.count("query_boxed_components");
    const before = asked();
    await act(() => fake.emit({ type: "shapes_loaded", boards: [IDS.joint] }));
    await settle();
    expect(asked()).toBe(before);
    const answer = holdBack(fake, "query_boxed_components", () => [boxed(ON_BOARD.l1, "L1", false)]);
    for (let count = 0; count < 5; count += 1) await act(() => fake.emit({ type: "shapes_loaded", boards: [ITEMS.board] }));
    expect(asked()).toBe(before + 1);
    await answer();
    await answer();
    expect(asked()).toBe(before + 2);
    expect(line()).toBe("1 component has no 3D shape.");
  });

  it("T-PANEL-06 says when the list could not be read, and keeps what it knew", async () => {
    const fake = await open(withBoardInAssembly);
    fake.refuse("query_boxed_components", { code: "INTERNAL", message: "the session is gone" });
    await act(() => fake.emit({ type: "shapes_loaded", boards: [ITEMS.board] }));
    await settle();
    expect(line()).toBe("3 components have no 3D shape. The list of boxes could not be refreshed.");
    press("Show the list");
    expect(reasons()).toEqual(["The list of boxes could not be refreshed. The session is gone."]);
  });

  it("T-PANEL-06 tells components on two boards apart", async () => {
    await open((project) => {
      withBoardInAssembly(project);
      project.assemblies[0]?.instances.push({ ...onlyBoard(), id: "another", name: "Spare board" });
    });
    press("Show the list");
    const buttons = within(screen.getByRole("group", { name: "Header 1x02" })).getAllByRole("button");
    expect(buttons.map(({ textContent }) => textContent)).toEqual(["J1 on Blinker board", "J1 on Spare board"]);
  });
});
