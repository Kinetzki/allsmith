import { describe, expect, it } from "vitest";

import { BOARD, CIRCUIT, electronics, ITEMS } from "../../test/support/electronics";
import { settle } from "../../test/support/open";
import { HOLES, OPEN, problem, TOUCHING } from "../../test/support/problems";
import type { Command, SessionEvent } from "../shared/contract";
import { backend } from "../shared/ipc/backend";
import { FakeBackend } from "./fakeBackend";
import { sampleProject } from "./sample";

const { change, exchange, query } = backend;
const OF_CIRCUIT = problem({ items: ["pin:1"], text: "pin 1 is not connected" });
const NO_OUTLINE: Command = {
  type: "edit_board",
  board: ITEMS.board,
  edits: [{ type: "set_outline", outline: { type: "none" } }],
};

function open(): FakeBackend {
  const fake = new FakeBackend({ ...sampleProject(), ...electronics() }).install();
  fake.problems.set(ITEMS.circuit, [OF_CIRCUIT]);
  fake.problems.set(ITEMS.board, [HOLES, TOUCHING, OPEN]);
  return fake;
}

const refused = (code: string, message: string) => expect.objectContaining({ code, message });
const accept = (note: string) => change.acceptProblem(BOARD, OPEN.rule, OPEN.items.toReversed(), note);
const takeBack = () => change.takeBackAccepted(BOARD, OPEN.rule, OPEN.items);
const listed = async () => (await query.problems(BOARD)).problems.map(({ rule, note }) => [rule, note]);

describe("the stand-in for the app with problems", () => {
  it("lists what was prepared, errors first, and counts it for every circuit and board", async () => {
    open();
    expect(await query.problems(BOARD)).toEqual({ is_settled: true, problems: [TOUCHING, OPEN, HOLES], not_judged: [] });
    await accept("Fine.");
    await settle();
    expect(await query.problemCounts()).toEqual([
      { item: CIRCUIT, is_settled: true, errors: 1, warnings: 0, accepted: 0 },
      { item: BOARD, is_settled: true, errors: 1, warnings: 1, accepted: 1 },
    ]);
  });

  it("accepts a problem by its rule and items, and takes that back, each in one step", async () => {
    const fake = open();
    await accept("Fine.");
    expect(fake.project.boards[0]?.accepted).toEqual([{ rule: OPEN.rule, items: OPEN.items, looks: "", note: "Fine." }]);
    await accept("Joined by a wire.");
    expect(await listed()).toContainEqual([OPEN.rule, "Joined by a wire."]);
    expect(fake.snapshot().undo?.label).toBe("Accept problem");
    await takeBack();
    expect(fake.snapshot().undo?.label).toBe("Take back accepted problem");
    expect(await listed()).toContainEqual([OPEN.rule, null]);
    await change.undo();
    expect(await listed()).toContainEqual([OPEN.rule, "Joined by a wire."]);
  });

  it("refuses an empty note, and what is not there", async () => {
    const fake = open();
    await expect(accept(" ")).rejects.toEqual(refused("INVALID_ARGS", "note: must not be empty."));
    await expect(change.acceptProblem(CIRCUIT, OPEN.rule, OPEN.items, "Fine.")).rejects.toEqual(
      refused("NOT_FOUND", "This problem no longer exists."),
    );
    await expect(takeBack()).rejects.toEqual(refused("NOT_FOUND", "This problem is not accepted."));
    expect(fake.revision).toBe(1);
  });

  it("says of every changed board when it has settled, and of others nothing", async () => {
    const fake = open();
    const events: SessionEvent[] = [];
    await backend.on.session((event) => void events.push(event));
    fake.settlingTime = null;
    await change.apply([{ type: "rename_circuit", circuit: ITEMS.circuit, name: "Lamp" }]);
    fake.settle(ITEMS.board);
    await change.apply([{ type: "rename_board", board: ITEMS.board, name: "Lamp board" }]);
    expect((await query.problems(BOARD)).is_settled).toBe(false);
    fake.settle(ITEMS.board);
    expect((await query.problems(BOARD)).is_settled).toBe(true);
    expect(events.map(({ type }) => type)).toEqual(["changed", "changed", "settled"]);
    expect(events.at(-1)).toEqual({ type: "settled", revision: 3, board: ITEMS.board });
  });
});

describe("the factory files of the stand-in", () => {
  const exportBoard = (despiteProblems: boolean) => exchange.exportTo(BOARD, "fabrication", despiteProblems);

  it("are refused as long as board or circuit have errors, unless that is wanted", async () => {
    const fake = open();
    await expect(exportBoard(false)).rejects.toMatchObject({
      code: "BOARD_HAS_PROBLEMS",
      message: "The board and its schematic have 3 errors.",
      details: { total: 3, problems: [TOUCHING, OPEN, OF_CIRCUIT] },
    });
    expect(await exportBoard(true)).toMatchObject({ path: "C:\\Projects\\Bracket\\board.zip" });
    fake.problems = new Map([[ITEMS.board, [HOLES]]]);
    expect(await exportBoard(false)).toMatchObject({ path: "C:\\Projects\\Bracket\\board.zip" });
  });

  it.each([false, true])("are refused in any case without an outline (%s)", async (despiteProblems) => {
    open();
    await change.apply([NO_OUTLINE]);
    await expect(exportBoard(despiteProblems)).rejects.toEqual(
      refused("NO_OUTLINE", "The board has no outline: nothing is drawn yet."),
    );
  });

  it("name only the first 20 of many errors", async () => {
    const fake = open();
    const many = Array.from({ length: 30 }, (_, index) => problem({ items: [`track:${index}`] }));
    fake.problems = new Map([[ITEMS.board, many]]);
    await expect(exportBoard(false)).rejects.toMatchObject({ details: { total: 30, problems: many.slice(0, 20) } });
  });
});
