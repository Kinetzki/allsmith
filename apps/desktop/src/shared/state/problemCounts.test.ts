import { describe, expect, it } from "vitest";

import { BOARD, CIRCUIT, electronics, ITEMS } from "../../../test/support/electronics";
import { holdBack } from "../../../test/support/form";
import { changeAs, openSample, settle, settleBoard } from "../../../test/support/open";
import { problem } from "../../../test/support/problems";
import type { FakeBackend } from "../../dev/fakeBackend";
import { IDS } from "../../dev/sample";
import type { Command, ProblemCounts } from "../contract";
import { problemCountsOf } from "./problemCounts";
import { enterProject, leaveProject } from "./session";

const RENAME_CIRCUIT: Command = { type: "rename_circuit", circuit: ITEMS.circuit, name: "Lamp" };
const RENAME_BOARD: Command = { type: "rename_board", board: ITEMS.board, name: "Lamp board" };
const RENAME_PART: Command = { type: "rename_part", part: IDS.pin, name: "Pin" };
const NONE = { errors: 0, warnings: 0, accepted: 0 };

async function open(): Promise<FakeBackend> {
  const fake = await openSample((project) => Object.assign(project, electronics()));
  await settle();
  return fake;
}

const timesAsked = (fake: FakeBackend) => fake.count("query_problem_counts");

/** Holds back the counts from now on. The first answer tells of one error on the board, the next of two, and so on. */
function holdBackCounts(fake: FakeBackend) {
  let errors = 0;
  return holdBack(fake, "query_problem_counts", (): ProblemCounts[] => [
    { item: BOARD, is_settled: true, ...NONE, errors: (errors += 1) },
  ]);
}

describe("the number of problems", () => {
  it("is asked for when a project is opened, after a change, and once the board has settled", async () => {
    const fake = await open();
    expect([timesAsked(fake), problemCountsOf(ITEMS.board)]).toEqual([1, { item: BOARD, is_settled: true, ...NONE }]);

    fake.settlingTime = null;
    await changeAs(fake, "agent", [RENAME_BOARD]);
    expect(timesAsked(fake)).toBe(2);
    expect(problemCountsOf(ITEMS.board)?.is_settled).toBe(false);

    fake.problems.set(ITEMS.board, [problem()]);
    await settleBoard(fake, ITEMS.board);
    expect(timesAsked(fake)).toBe(3);
    expect(problemCountsOf(ITEMS.board)).toEqual({ item: BOARD, is_settled: true, ...NONE, errors: 1 });

    fake.problems.set(ITEMS.circuit, [problem({ severity: "warning" })]);
    await changeAs(fake, "user", [RENAME_CIRCUIT]);
    expect(timesAsked(fake)).toBe(4);
    expect(problemCountsOf(ITEMS.circuit)).toEqual({ item: CIRCUIT, is_settled: true, ...NONE, warnings: 1 });
  });

  it("is not asked for when only parts change", async () => {
    const fake = await open();
    await changeAs(fake, "agent", [RENAME_PART]);
    expect(timesAsked(fake)).toBe(1);
  });

  it("is asked for once more for everything that happens while an answer is missing", async () => {
    const fake = await open();
    const answer = holdBackCounts(fake);
    for (const name of ["Lamp", "Torch", "Beacon"]) await changeAs(fake, "agent", [{ ...RENAME_CIRCUIT, name }]);
    expect(timesAsked(fake)).toBe(2);
    await answer();
    await answer();
    expect(timesAsked(fake)).toBe(3);
    expect(problemCountsOf(ITEMS.board)?.errors).toBe(2);
  });

  it("is asked for again when the project is loaded anew, and an older answer is dropped", async () => {
    const fake = await open();
    const answer = holdBackCounts(fake);
    await changeAs(fake, "agent", [RENAME_BOARD]);
    await enterProject(fake.info!);
    await answer();
    expect(problemCountsOf(ITEMS.board)).toBeUndefined();
    await answer();
    expect(problemCountsOf(ITEMS.board)?.errors).toBe(2);
  });

  it("is forgotten when the project is closed, also when it comes only then", async () => {
    const fake = await open();
    const answer = holdBackCounts(fake);
    await changeAs(fake, "agent", [RENAME_BOARD]);
    leaveProject();
    expect(problemCountsOf(ITEMS.board)).toBeUndefined();
    await answer();
    expect(problemCountsOf(ITEMS.board)).toBeUndefined();
  });
});
