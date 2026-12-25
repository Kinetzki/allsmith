import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { BOARD, CIRCUIT } from "../../../../test/support/electronics";
import { accepted, HOLES, OPEN, openList, problem, spoil, tab, TOUCHING } from "../../../../test/support/problems";
import type { CheckedItem, Problem } from "../../../shared/contract";
import { ProjectBrowser } from "../project/ProjectBrowser";

const TWELVE = Array.from({ length: 12 }, (_, index) => problem({ severity: "warning", items: [`via:${index}`] }));

/** The tree beside the open list of a circuit or board. */
async function openTree(item: CheckedItem, problems: Problem[]) {
  render(<ProjectBrowser />);
  return (await openList(item, problems)).fake;
}

const markOf = (name: string) => screen.queryByRole("button", { name: new RegExp(` in ${name}$`) });

describe("T-PANEL-07 the mark in the tree", () => {
  it.each<[string, string, CheckedItem, Problem[], string, string, string]>([
    ["errors", "Blinker", CIRCUIT, [TOUCHING, HOLES, OPEN], "2 errors, 1 warning", "error", "2"],
    ["errors", "Blinker board", BOARD, [TOUCHING, accepted(OPEN)], "1 error", "error", "1"],
    ["warnings", "Blinker", CIRCUIT, [HOLES, accepted(OPEN)], "1 warning", "warning", "1"],
    ["warnings", "Blinker board", BOARD, TWELVE, "12 warnings", "warning", "12"],
  ])("T-PANEL-07 tells of %s in %s", async (_, name, item, problems, title, severity, amount) => {
    await openTree(item, problems);
    const mark = markOf(name);
    expect([mark?.title, mark?.textContent]).toEqual([title, amount]);
    expect(mark?.querySelector(`.pn-${severity}`)).not.toBeNull();
    expect(screen.getAllByRole("button", { name: / in Blinker/ })).toEqual([mark]);
  });

  it.each<[string, string, CheckedItem, Problem[]]>([
    ["nothing is wrong", "Blinker", CIRCUIT, []],
    ["everything is accepted", "Blinker board", BOARD, [accepted(OPEN), accepted(HOLES)]],
  ])("T-PANEL-07 is not there when %s with %s", async (_, name, item, problems) => {
    await openTree(item, problems);
    expect(markOf(name)).toBeNull();
    expect(tab("Problems").textContent).toBe("Problems");
  });

  it("stays as it was when the problems cannot be counted, and the tree says why", async () => {
    const fake = await openTree(BOARD, [TOUCHING]);
    fake.refuse("query_problem_counts", { code: "INTERNAL", message: "the checks have stopped" });
    await spoil(fake, BOARD, []);
    expect(screen.getByRole("alert").textContent).toBe("The problems could not be counted. The checks have stopped.");
    expect(markOf("Blinker board")?.title).toBe("1 error");
    fake.off("query_problem_counts");
    await spoil(fake, BOARD, []);
    expect([screen.queryByRole("alert"), markOf("Blinker board")]).toEqual([null, null]);
  });
});
