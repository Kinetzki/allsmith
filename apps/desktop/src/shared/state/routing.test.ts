import { describe, expect, it } from "vitest";

import { BOARD, CIRCUIT, electronics, ITEMS } from "../../../test/support/electronics";
import { openSample, settle } from "../../../test/support/open";
import type { RoutingReport } from "../contract";
import { hearOfRouting, routing, startRouting } from "./routing";
import { apply, enterProject } from "./session";

const running = (rounds: number, content: object = {}): RoutingReport =>
  ({ job: "job", board: ITEMS.board, actor: "agent", rounds, open_connections: 9, unplaced: [], state: "running", ...content }) as RoutingReport;

const open = () => openSample((project) => Object.assign(project, electronics()));

describe("what the window knows of the router", () => {
  it.each<[string, RoutingReport, RoutingReport, boolean]>([
    ["a later round", running(1), running(2), true],
    ["the same round once more", running(1), running(1, { open_connections: 7 }), true],
    ["an earlier round", running(2), running(1), false],
    ["the result on its way", running(2), running(2, { state: "applying" }), true],
    ["a round that is over since the result is on its way", running(2, { state: "applying" }), running(2), false],
    ["the end", running(2, { state: "applying" }), running(2, { state: "unchanged" }), true],
    ["a round of a job that has ended", running(2, { state: "unchanged" }), running(2), false],
    ["another job", running(4), running(1, { job: "next" }), true],
  ])("T-BOARDUI-03 takes over %s only when it is newer", async (_, before, after, isNewer) => {
    await open();
    hearOfRouting(before);
    hearOfRouting(after);
    expect(routing.get().report).toBe(isNewer ? after : before);
  });

  it("T-BOARDUI-03 forgets it with the project", async () => {
    const fake = await open();
    await startRouting(ITEMS.board, null);
    expect(routing.get().openAtStart).toBe(28);
    fake.router.giveUp();
    if (fake.info) await enterProject(fake.info);
    await settle();
    expect(routing.get()).toMatchObject({ report: null, startedAt: null, openAtStart: null });
  });

  it("T-BOARDUI-03 locks nothing of a board that it does not work on", async () => {
    const fake = await open();
    fake.router.start("agent", ITEMS.board);
    await expect(apply([{ type: "rename_circuit", circuit: CIRCUIT.id, name: "Lamp" }])).rejects.toMatchObject({ code: "BOARD_BUSY" });
    await expect(apply([{ type: "rename_board", board: BOARD.id, name: "Lamp" }])).rejects.toMatchObject({ code: "BOARD_BUSY" });
    await apply([{ type: "rename_project", name: "Lamp" }]);
    expect(fake.project.name).toBe("Lamp");
  });
});
