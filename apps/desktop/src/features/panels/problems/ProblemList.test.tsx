import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { BOARD, CIRCUIT, ITEMS } from "../../../../test/support/electronics";
import { press } from "../../../../test/support/form";
import { changeAs, settle, settleBoard } from "../../../../test/support/open";
import {
  accepted,
  chosen,
  HOLES,
  NEAR,
  OPEN,
  openList,
  openTab,
  outline,
  problem,
  row,
  spoil,
  tab,
  TOUCHING,
} from "../../../../test/support/problems";
import type { Command, Problem } from "../../../shared/contract";
import { clickItem } from "../../../shared/state/itemSelection";
import { enterProject } from "../../../shared/state/session";

const HINT = "Updating copper areas and checks…";
const NOTHING_WRONG = "Nothing needs your attention here.";
const HOSTILE = '<img src=x onerror="alert(1)">';
const RENAME_BOARD: Command = { type: "rename_board", board: ITEMS.board, name: "Lamp board" };

const many = (amount: number, content: Partial<Problem>): Problem[] =>
  Array.from({ length: amount }, (_, index) => problem({ items: [`track:${index}`], ...content }));

describe("T-PANEL-07 the list of problems", () => {
  it("T-PANEL-07 gives rule, place and severity, errors first", async () => {
    await openList(BOARD, [HOLES, TOUCHING, OPEN, NEAR]);
    expect(outline()).toEqual([
      "Errors (3)",
      "Copper too close 2",
      "The track of LED touches R1. | F.Cu",
      "The via of GND is too close to R2. | B.Cu",
      "Open connection 1",
      "R1 still has to be connected to R2.",
      "Warnings (1)",
      "Holes too close 1",
      "The holes of two vias are too close.",
    ]);
    expect(tab("Problems").getAttribute("aria-label")).toBe("Problems: 3 errors, 1 warning");
    expect(tab("Problems").textContent).toBe("Problems31");
  });

  it("T-PANEL-07 keeps accepted ones apart and closed, with their notes", async () => {
    await openList(CIRCUIT, [accepted(HOLES, "The factory can do it."), TOUCHING, accepted(OPEN, "Joined by a wire.")]);
    const open = ["Errors (1)", "Copper too close 1", "The track of LED touches R1. | F.Cu"];
    expect(outline()).toEqual([...open, "Accepted (2)"]);
    expect(screen.queryByText("Joined by a wire.")).toBeNull();
    press("Accepted (2)");
    expect(outline()).toEqual([
      ...open,
      "Accepted (2)",
      "Open connection 1",
      "R1 still has to be connected to R2.",
      "Holes too close 1",
      "The holes of two vias are too close.",
    ]);
    expect(row("R1 still").closest("li")?.textContent).toContain("Joined by a wire.");
    expect(row("The holes").closest("li")?.textContent).toContain("The factory can do it.");
    press("Accepted (2)");
    expect(outline()).toEqual([...open, "Accepted (2)"]);
  });

  it.each<[string, Problem[], string[]]>([
    ["at all", [], []],
    ["but what is accepted", [accepted(OPEN)], ["Accepted (1)"]],
  ])("T-PANEL-07 is friendly when there is nothing %s", async (_, problems, rest) => {
    await openList(BOARD, problems);
    expect(screen.getByText(NOTHING_WRONG)).toBeDefined();
    expect(outline()).toEqual(rest);
  });

  it("shows the first 50 of each rule, and more of one when asked to", async () => {
    await openList(BOARD, [
      ...many(501, { text: "a track" }),
      ...many(51, { rule: "hole_to_hole", title: "Holes too close", text: "a hole" }),
      ...many(50, { rule: "unconnected_items", title: "Open connection", text: "a pad" }),
    ]);
    const shown = () => ["A track.", "A hole.", "A pad."].map((text) => screen.queryAllByText(text).length);
    const showMore = () => screen.queryAllByText("Show more");
    expect(shown()).toEqual([50, 50, 50]);
    expect(outline().filter((line) => /\d/.test(line))).toEqual([
      "Errors (602)",
      "Copper too close 501",
      "Holes too close 51",
      "Open connection 50",
    ]);
    const steps = [];
    for (let [more] = showMore(); more; [more] = showMore()) {
      fireEvent.click(more);
      steps.push(shown());
    }
    expect(steps).toEqual([
      [500, 50, 50],
      [501, 50, 50],
      [501, 51, 50],
    ]);
  });

  it("shows whatever stands in a document as text", async () => {
    const hostile = problem({ title: HOSTILE, text: HOSTILE, layer: HOSTILE });
    await openList(BOARD, [hostile, accepted({ ...hostile, rule: "other" }, HOSTILE)]);
    press("Accepted (1)");
    expect(document.querySelector("img")).toBeNull();
    expect(screen.getAllByText(HOSTILE, { exact: false })).toHaveLength(7);
  });
});

describe("T-BOARDUI-45 the check of currents", () => {
  const NARROW = problem({
    severity: "warning",
    rule: "track_too_narrow_for_current",
    title: "Track too narrow for its current",
    items: ["track:1"],
    layer: "F.Cu",
    text: "the track of LED is 0.2 mm wide, but for 3 A it needs at least 1.026 mm to get no more than 20 K warmer by IPC-2152 and IPC-2221",
    sizes: { measured: 0.2, needed: 1.026 },
  });
  const LEFT_OUT = ["currents, because no net class has one", "narrow places in the copper areas of GND"];

  it("T-BOARDUI-45 warns with the width that is there and the one that is needed", async () => {
    await openList(BOARD, [NARROW]);
    const [amount, rule, row] = outline();
    expect([amount, rule]).toEqual(["Warnings (1)", "Track too narrow for its current 1"]);
    expect(row).toMatch(/^The track of LED is 0\.2 mm wide, but for 3 A it needs at least 1\.026 mm .* \| F\.Cu$/);
  });

  it("T-BOARDUI-45 says what it left out, also when nothing is wrong", async () => {
    const { fake } = await openList(BOARD, []);
    expect(outline()).toEqual([]);
    fake.notJudged.set(ITEMS.board, LEFT_OUT);
    await changeAs(fake, "agent", [RENAME_BOARD]);
    expect(screen.getByText(NOTHING_WRONG)).toBeDefined();
    expect(outline()).toEqual(["Not checked (2)"]);
    const said = () => within(screen.getByRole("region", { name: "Not checked" })).queryAllByRole("listitem");
    expect(said()).toEqual([]);
    press("Not checked (2)");
    expect(said().map(({ textContent }) => textContent)).toEqual([
      "Currents, because no net class has one.",
      "Narrow places in the copper areas of GND.",
    ]);
  });
});

describe("a problem that is clicked", () => {
  it("is shown, and stays marked until something else is selected", async () => {
    const { fake, onShow } = await openList(BOARD, [TOUCHING, NEAR]);
    fireEvent.click(row("The via of GND"));
    expect(onShow.mock.calls).toEqual([[NEAR]]);
    expect(chosen()).toEqual(["The via of GND is too close to R2."]);

    await changeAs(fake, "agent", [RENAME_BOARD]);
    expect(chosen()).toEqual(["The via of GND is too close to R2."]);
    fireEvent.click(row("The track of LED"));
    expect(chosen()).toEqual(["The track of LED touches R1."]);
    act(() => clickItem("track:7", false));
    expect(chosen()).toEqual([]);
  });

  it("is the only one that is marked, even when others have the same rule and items", async () => {
    const piece = (text: string) => problem({ rule: "isolated_copper", items: ["area:1"], text });
    await openList(BOARD, [piece("the left piece"), piece("the right piece")]);
    fireEvent.click(row("The right piece"));
    expect(chosen()).toEqual(["The right piece."]);
  });
});

describe("following the app", () => {
  it("asks again after a change and once the board has settled, and says that this is still to come", async () => {
    const { fake } = await openList(BOARD, [TOUCHING]);
    fake.settlingTime = null;
    const [last, times] = [outline(), fake.count("query_problems")];
    await changeAs(fake, "agent", [RENAME_BOARD]);
    expect(fake.count("query_problems")).toBe(times + 1);
    expect(screen.getByRole("status").textContent).toBe(HINT);
    expect(outline()).toEqual(last);

    fake.problems.set(ITEMS.board, [HOLES]);
    await settleBoard(fake, ITEMS.board);
    expect(fake.count("query_problems")).toBe(times + 2);
    expect(screen.queryByRole("status")).toBeNull();
    expect(outline()).toEqual(["Warnings (1)", "Holes too close 1", "The holes of two vias are too close."]);
  });

  it("does not take back that nothing is wrong each time the board is checked again", async () => {
    const { fake } = await openList(BOARD, []);
    fake.settlingTime = null;
    await changeAs(fake, "agent", [RENAME_BOARD]);
    expect(screen.getByRole("status").textContent).toBe(HINT);
    expect(screen.getByText(NOTHING_WRONG)).toBeDefined();
  });

  it("asks nothing for changes of something else, nor while the details are open", async () => {
    const { fake } = await openList(CIRCUIT, [TOUCHING]);
    const before = fake.count("query_problems");
    await changeAs(fake, "agent", [RENAME_BOARD]);
    await openTab("Details");
    await spoil(fake, CIRCUIT, [OPEN]);
    expect(fake.count("query_problems")).toBe(before);
    await openTab("Problems");
    expect(outline()).toEqual(["Errors (1)", "Open connection 1", "R1 still has to be connected to R2."]);
  });

  it("asks again when the project was loaded anew", async () => {
    const { fake } = await openList(CIRCUIT, [TOUCHING]);
    fake.problems.set(ITEMS.circuit, [HOLES]);
    await act(() => enterProject(fake.info!));
    await settle();
    await openTab("Problems");
    expect(outline()).toEqual(["Warnings (1)", "Holes too close 1", "The holes of two vias are too close."]);
  });

  it("keeps the last list and says why when it cannot be refreshed", async () => {
    const { fake } = await openList(CIRCUIT, [TOUCHING]);
    const before = outline();
    fake.refuse("query_problems", { code: "INTERNAL", message: "the check has stopped" });
    await spoil(fake, CIRCUIT, []);
    expect(screen.getByRole("alert").textContent).toBe("The list could not be refreshed. The check has stopped.");
    expect(outline()).toEqual(before);
  });
});
