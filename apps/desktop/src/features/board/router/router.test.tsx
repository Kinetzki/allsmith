import { act, screen, within } from "@testing-library/react";
import { describe, expect, it, onTestFinished, vi } from "vitest";

import { AT_R1, openBoard as openAnyBoard, R1, sentBoardEdits, sentMoves, shownBoard, TRACK, withoutEdge } from "../../../../test/support/boardPage";
import { openTool } from "../../../../test/support/circuitPage";
import { BOARD, CIRCUIT, ITEMS } from "../../../../test/support/electronics";
import { click, open } from "../../../../test/support/flat";
import { doubleClick, fill, holdBack, press, submit } from "../../../../test/support/form";
import { key } from "../../../../test/support/mouse";
import { changeAs, settle } from "../../../../test/support/open";
import { OPEN, problem } from "../../../../test/support/problems";
import type { FakeBackend } from "../../../dev/fakeBackend";
import type { RoutingReport, SessionError } from "../../../shared/contract";
import { itemSelection } from "../../../shared/state/itemSelection";
import { enterProject, leaveProject, undo } from "../../../shared/state/session";
import { openDocument } from "../../../shared/state/workspace";

type Opened = Awaited<ReturnType<typeof openAnyBoard>>;

/** A board with one open connection, unless a test prepares others. */
async function openBoard(...prepare: Parameters<typeof openAnyBoard>): Promise<Opened> {
  const opened = await openAnyBoard(...prepare);
  opened.fake.problems.set(ITEMS.board, [OPEN]);
  return opened;
}

const PROJECT = { folder: "C:\\Projects\\Bracket", recovery: "none", is_drive_fragile: false } as const;

const panel = () => screen.queryByRole("region", { name: "Router" });
const inPanel = () => within(screen.getByRole("region", { name: "Router" }));

/** What the panel says, line by line. */
const said = () =>
  [...(panel()?.querySelectorAll("p, dl > div") ?? [])].map((line) =>
    line.matches("p") ? line.textContent : [...line.children].map(({ textContent }) => textContent).join(": "),
  );

const started = (fake: FakeBackend) =>
  fake.calls.filter(({ command }) => command === "routing_start").map(({ args }) => args);

async function finishRound(fake: FakeBackend): Promise<void> {
  act(() => fake.router.finishRound());
  await settle();
  await settle();
}

async function startAsUser(): Promise<void> {
  press("Route…");
  await settle();
  await submit("Start");
}

/** The window hears of a job of an agent only when its first round is over. */
async function startAsAgent({ fake }: Opened): Promise<void> {
  fake.router.start("agent", ITEMS.board);
  await finishRound(fake);
}

/** The project is opened in this window while a job is in its third round. */
async function openInTheMiddle(actor: "user" | "agent", { fake }: Opened): Promise<void> {
  act(leaveProject);
  const report = fake.router.start(actor, ITEMS.board);
  fake.router.report = { ...report, rounds: 2, open_connections: 9 };
  await act(() => enterProject(PROJECT));
  act(() => openDocument(BOARD));
  await settle();
}

async function type(label: string, text: string): Promise<void> {
  const input = screen.getByLabelText(label);
  act(() => input.focus());
  fill(label, text);
  act(() => input.blur());
  await settle();
}

const enabled = (names: string[]) => names.filter((name) => !screen.getByRole<HTMLButtonElement>("button", { name }).disabled);

const TOOLS = ["Track", "Via", "Copper area", "Footprint", "Text", "Draw", "Measure"];
const FOR_EDITING = [...TOOLS, "Move", "Turn", "Flip", "Lock", "Delete", "Arrange"];

describe("what the router is to do", () => {
  it("T-BOARDUI-03 is all open connections of the board, with their number", async () => {
    const { fake } = await openBoard();
    fake.problems.set(ITEMS.board, [OPEN, { ...OPEN, items: ["pad:2", "pad:3"] }, problem({ items: ["track:1"] })]);
    press("Route…");
    await settle();
    expect(screen.getByRole("option", { name: "All open connections (2)" })).toBeDefined();
    await submit("Start");
    expect(started(fake)).toEqual([{ board: ITEMS.board, nets: null }]);
  });

  it.each([
    [499, "All open connections (499)"],
    [500, "All open connections (500 or more)"],
  ])("T-BOARDUI-03 counts %i listed connections as far as the app lists them", async (amount, option) => {
    const { fake } = await openBoard();
    const connections = Array.from({ length: amount }, (_, index) => ({ ...OPEN, items: [`pad:${index}`, "pad:next"] }));
    fake.problems.set(ITEMS.board, connections);
    press("Route…");
    await settle();
    expect(inPanel().getAllByRole("option").map(({ textContent }) => textContent)).toEqual([option, "Selected nets"]);
  });

  it("T-BOARDUI-03 is the nets of what is selected, without those taken out, and those that were typed", async () => {
    const { fake, renderer } = await openBoard(({ boards: [board] }) => {
      const size = { diameter: 0.6, hole: 0.3 };
      board?.vias.push({ id: ITEMS.missing, net: "GND", at: [30, 10], ...size, from: "F.Cu", to: "B.Cu", rings: "all" });
    });
    const nets = () => [...screen.getByRole("list", { name: "Nets to route" }).children].map(({ textContent }) => textContent);
    press("Route…");
    fill("Route", "Selected nets");
    await settle();
    expect(screen.queryByRole("list", { name: "Nets to route" })).toBeNull();
    expect(enabled(["Start"])).toEqual([]);
    await click(renderer, TRACK);
    await settle();
    expect(nets()).toEqual(["LED"]);

    await type("Add a net", "GND");
    expect(nets()).toEqual(["GND", "LED"]);
    press("Leave LED out");
    expect(nets()).toEqual(["GND"]);
    await submit("Start");
    expect(started(fake)).toEqual([{ board: ITEMS.board, nets: ["GND"] }]);
  });

  it("T-PANEL-23 loses a net with every click, also with the second one of a double click", async () => {
    await openBoard();
    press("Route…");
    fill("Route", "Selected nets");
    await type("Add a net", "GND");
    await type("Add a net", "LED");
    await doubleClick(() => screen.getAllByRole("button", { name: /^Leave .* out$/ })[0]);
    expect(screen.queryByRole("list", { name: "Nets to route" })).toBeNull();
  });

  it("T-BOARDUI-03 is no net that the board does not have", async () => {
    await openBoard();
    press("Route…");
    fill("Route", "Selected nets");
    await type("Add a net", "VCC");
    expect(inPanel().getByRole("alert").textContent).toBe("This board has no net called VCC.");
    expect(enabled(["Start"])).toEqual([]);
  });

  it("T-BOARDUI-03 leaves out components without a place, and warns of them", async () => {
    await openBoard();
    press("Route…");
    await settle();
    expect(said()).toEqual(["R10 has no place yet. The router leaves it out."]);
  });

  it("T-BOARDUI-03 is nothing when every connection is made", async () => {
    const { fake } = await openBoard();
    fake.problems.set(ITEMS.board, []);
    press("Route…");
    await settle();
    expect(said()).toContain("Every connection is made.");
    expect(enabled(["Start"])).toEqual([]);
  });

  it.each<[SessionError["code"], string, string]>([
    ["NOTHING_TO_ROUTE", "there is nothing to route", "There is nothing to route."],
    ["ROUTER_UNAVAILABLE", "the router is missing", "The router is missing."],
    ["ROUTER_BUSY", "the router is already working in this project", "The router is already working in this project."],
  ])("T-BOARDUI-03 says why nothing starts: %s", async (code, message, shown) => {
    const { fake } = await openBoard();
    fake.refuse("routing_start", { code, message });
    await startAsUser();
    expect(inPanel().getByRole("alert").textContent).toBe(shown);
    expect(enabled(["Start", ...TOOLS])).toEqual(["Start", ...TOOLS]);
  });

  it("T-BOARDUI-03 says that a board without an edge cannot be routed", async () => {
    await openBoard(withoutEdge);
    await startAsUser();
    expect(inPanel().getByRole("alert").textContent).toBe("The board has no outline: nothing is drawn yet.");
  });

  it("T-BOARDUI-03 is put away by its button, by Close and by another tool", async () => {
    await openBoard();
    press("Route…");
    expect(panel()).not.toBeNull();
    press("Route…");
    expect(panel()).toBeNull();
    press("Route…");
    press("Close");
    expect(panel()).toBeNull();
    press("Route…");
    press("Via");
    expect(panel()).toBeNull();
  });
});

const UNTIL_DONE = "Until it is done, the board cannot be changed. Stop keeps what is routed.";
const LEFT_OUT = "Left out without a place: R10.";
const AS_USER = "The router is working on this board.";
const AS_AGENT = "An agent is routing this board.";

describe("a running router", () => {
  it.each<[string, (opened: Opened) => Promise<void>, string[]]>([
    [
      "that was just started here",
      startAsUser,
      [AS_USER, "Round: 1", "Still open: 28 of 28 connections", "Time: 0:00", LEFT_OUT, UNTIL_DONE],
    ],
    [
      "that has finished a round, started here,",
      async (opened) => {
        await startAsUser();
        await finishRound(opened.fake);
      },
      [AS_USER, "Round: 2", "Still open: 17 of 28 connections", "Time: 0:00", LEFT_OUT, UNTIL_DONE],
    ],
    ["that an agent started", startAsAgent, [AS_AGENT, "Round 2, still open: 17 connections", UNTIL_DONE]],
    [
      "that the window finds at work, started by the user,",
      (opened) => openInTheMiddle("user", opened),
      [AS_USER, "Round: 3", "Still open: 9 connections", LEFT_OUT, UNTIL_DONE],
    ],
    [
      "that the window finds at work, started by an agent,",
      (opened) => openInTheMiddle("agent", opened),
      [AS_AGENT, "Round 3, still open: 9 connections", UNTIL_DONE],
    ],
  ])("T-BOARDUI-03 %s shows how far it is, and can be stopped", async (_, begin, lines) => {
    const opened = await openBoard();
    await begin(opened);
    expect(said()).toEqual(lines);
    expect(enabled(["Stop"])).toEqual(["Stop"]);
    expect(screen.queryByRole("progressbar")).toBeNull();
  });

  it("T-BOARDUI-03 shows the time since the start", async () => {
    vi.useFakeTimers({ toFake: ["Date", "setInterval", "clearInterval"] });
    onTestFinished(() => void vi.useRealTimers());
    await openBoard();
    await startAsUser();
    act(() => void vi.advanceTimersByTime(65_000));
    expect(said()).toContain("Time: 1:05");
  });

  it("T-BOARDUI-03 has editing off, and on again afterwards", async () => {
    const { fake, renderer, mouse } = await openBoard();
    await click(renderer, R1);
    expect(enabled(FOR_EDITING)).toEqual(FOR_EDITING);
    await startAsUser();
    expect(enabled(FOR_EDITING)).toEqual([]);
    for (const name of ["x", "v", "z", "a", "t", "m", "r", "f", "l", "Delete"]) await key(name);
    expect(openTool()).toEqual(["Select", "Route…"]);
    await mouse.drag(AT_R1, [20, 20], R1);
    expect(sentMoves(fake)).toEqual([]);
    expect(sentBoardEdits(fake)).toEqual([]);

    await submit("Stop");
    await settle();
    await click(renderer, R1);
    expect(enabled(FOR_EDITING)).toEqual(FOR_EDITING);
    await key("v");
    expect(openTool()).toEqual(["Via"]);
  });

  it("T-BOARDUI-03 leaves the details of what is selected to read only", async () => {
    const { fake, renderer } = await openBoard();
    const inputs = () => [...document.querySelectorAll<HTMLInputElement>(".fl-details input, .fl-details select")];
    await click(renderer, TRACK);
    expect(inputs()).not.toEqual([]);
    expect(inputs().filter((input) => input.matches(":disabled"))).toEqual([]);
    await startAsUser();
    expect(inputs().filter((input) => !input.matches(":disabled"))).toEqual([]);
    act(() => void fake.router.stop());
    await settle();
    await settle();
    expect(inputs().filter((input) => input.matches(":disabled"))).toEqual([]);
  });

  it("T-BOARDUI-03 lets the user go on selecting", async () => {
    const { renderer } = await openBoard();
    await startAsUser();
    await click(renderer, TRACK);
    expect(itemSelection.get().selected).toEqual([TRACK]);
    await click(renderer, R1);
    expect(itemSelection.get().selected).toEqual([R1]);
  });

  it("T-BOARDUI-03 has what was in hand put down when an agent starts it", async () => {
    const opened = await openBoard();
    await key("x");
    await opened.mouse.click([10, 10]);
    await startAsAgent(opened);
    expect(openTool()).toEqual(["Select", "Route…"]);
    await opened.mouse.click([20, 10]);
    expect(sentBoardEdits(opened.fake)).toEqual([]);
  });

  it("T-BOARDUI-03 leaves the board setup to read only, and says why", async () => {
    await openBoard();
    await startAsUser();
    press("Board setup");
    await settle();
    const setup = screen.getByRole("dialog");
    expect(setup.textContent).toContain("The router is working on this board. Until it is done, nothing here can be changed.");
    expect(setup.querySelectorAll("[role=tabpanel] :is(input, select):not(:disabled)")).toHaveLength(0);
  });

  it("T-BOARDUI-03 is found by a refused change when an agent has only just started it", async () => {
    const { fake, renderer } = await openBoard();
    fake.router.start("agent", ITEMS.board);
    await click(renderer, R1);
    expect(panel()).toBeNull();
    await key("Delete");
    await settle();
    expect(said()).toEqual([AS_AGENT, "Round 1, still open: 28 of 28 connections", UNTIL_DONE]);
    expect(enabled(FOR_EDITING)).toEqual([]);
  });

  it("T-BOARDUI-03 locks the schematic of its board, and gives it back", async () => {
    const { fake, renderer } = await open(CIRCUIT);
    const tools = ["Wire", "Text"];
    expect(enabled(tools)).toEqual(tools);
    fake.router.start("agent", ITEMS.board);
    await finishRound(fake);
    expect(enabled(tools)).toEqual([]);
    await key("w");
    expect(openTool()).toEqual(["Select"]);
    await click(renderer, `unit:${ITEMS.r1}:1`);
    expect(itemSelection.get().selected).toEqual([`unit:${ITEMS.r1}:1`]);
    await key("Delete");
    expect(fake.applied).toEqual([]);
    act(() => void fake.router.stop());
    await settle();
    await settle();
    expect(enabled(tools)).toEqual(tools);
  });

  it("T-BOARDUI-03 leaves another board alone, which has to wait for it", async () => {
    const { fake } = await openBoard(({ boards }) => {
      const [first] = boards;
      if (first) boards.push({ ...structuredClone(first), id: ITEMS.missing, name: "Other", circuit: null });
    });
    fake.router.start("agent", ITEMS.missing);
    await finishRound(fake);
    expect(panel()).toBeNull();
    expect(enabled(TOOLS)).toEqual(TOOLS);
    press("Route…");
    await settle();
    expect(said()).toContain("The router is still working on Other. It does one board at a time.");
    expect(enabled(["Start"])).toEqual([]);
  });

  it("T-BOARDUI-03 goes on while an agent changes something else", async () => {
    const { fake } = await openBoard();
    await startAsUser();
    await changeAs(fake, "agent", [{ type: "rename_project", name: "Lamp" }]);
    expect(said()[0]).toBe(AS_USER);
  });
});

const done = (content: object) => ({
  state: "done",
  revision: 2,
  rounds: 4,
  tracks: 0,
  vias: 0,
  left_out: 0,
  failure: null,
  open_connections: 0,
  ...content,
});

const failure = (message: string): SessionError => ({ code: "INTERNAL", message, details: null });

describe("a router that is done", () => {
  it.each<["user" | "agent", string, object, string[]]>([
    [
      "user",
      "some connections are open",
      done({ tracks: 42, vias: 6, open_connections: 3 }),
      ["42 tracks and 6 vias added, 3 connections are still open."],
    ],
    ["user", "nothing is open", done({ tracks: 1 }), ["1 track added, no connection is left open."]],
    [
      "agent",
      "pieces were left out",
      done({ tracks: 42, vias: 6, open_connections: 1, left_out: 5 }),
      [
        "42 tracks and 6 vias added, 1 connection is still open.",
        "5 pieces were left out because they would have broken a rule.",
      ],
    ],
    [
      "user",
      "it ended early",
      done({ tracks: 2, vias: 1, open_connections: 4, left_out: 1, failure: failure("the router ran out of memory") }),
      [
        "2 tracks and 1 via added, 4 connections are still open.",
        "1 piece was left out because it would have broken a rule.",
        "The router ended early. The router ran out of memory.",
      ],
    ],
    ["agent", "it found no way", done({ open_connections: 4 }), ["The router has found no way. 4 connections are still open."]],
    [
      "user",
      "nothing has changed",
      { state: "unchanged", rounds: 0, open_connections: 28 },
      ["The router was stopped before its first round was over. The board is as it was."],
    ],
    [
      "agent",
      "it has failed",
      { state: "failed", rounds: 1, open_connections: 17, error: failure("the router answered nothing") },
      ["The router has failed. The board is as it was.", "The router answered nothing."],
    ],
  ])("T-BOARDUI-03 tells of a job of the %s that %s, until it is read", async (actor, _, end, lines) => {
    const { fake } = await openBoard();
    fake.router.start(actor, ITEMS.board);
    await finishRound(fake);
    act(() => fake.router.tell({ ...fake.router.report, ...end } as RoutingReport));
    await settle();
    expect(said()).toEqual(lines);
    press("Close");
    expect(panel()).toBeNull();
  });

  it("T-BOARDUI-03 is no news to a window that has not seen it at work", async () => {
    const opened = await openBoard();
    await startAsAgent(opened);
    act(() => void opened.fake.router.stop());
    act(leaveProject);
    await act(() => enterProject(PROJECT));
    act(() => openDocument(BOARD));
    await settle();
    expect(screen.getByRole("toolbar", { name: "Board" })).toBeDefined();
    expect(opened.fake.count("routing_report")).toBe(2);
    expect(panel()).toBeNull();
  });

  it("T-BOARDUI-03 has done all its work in one step", async () => {
    const { fake } = await openBoard();
    const before = shownBoard();
    await startAsUser();
    for (let round = 0; round < 4; round += 1) await finishRound(fake);
    expect(said()[0]).toBe("42 tracks and 6 vias added, 3 connections are still open.");
    expect(shownBoard().tracks).toHaveLength(before.tracks.length + 42);
    expect(shownBoard().vias).toHaveLength(before.vias.length + 6);
    await act(undo);
    expect(shownBoard()).toEqual(before);
  });
});

describe("stopping the router", () => {
  it.each<["user" | "agent"]>([["user"], ["agent"]])("T-BOARDUI-03 ends the job of the %s with what it has", async (actor) => {
    const { fake } = await openBoard();
    fake.router.start(actor, ITEMS.board);
    await finishRound(fake);
    const release = holdBack(fake, "routing_stop", () => fake.router.stop());
    press("Stop");
    await settle();
    expect(enabled(["Stopping…"])).toEqual([]);
    await release();
    await settle();
    expect(said()[0]).toBe("42 tracks and 6 vias added, 17 connections are still open.");
  });

  it("T-BOARDUI-03 can be tried again when it does not work", async () => {
    const { fake } = await openBoard();
    await startAsUser();
    fake.refuse("routing_stop", { code: "INTERNAL", message: "the router does not answer" });
    await submit("Stop");
    expect(inPanel().getByRole("alert").textContent).toBe("The router does not answer.");
    expect(enabled(["Stop"])).toEqual(["Stop"]);
  });

  it("T-BOARDUI-03 is too late while the result comes onto the board", async () => {
    const { fake } = await openBoard();
    await startAsUser();
    await finishRound(fake);
    act(() => fake.router.tell({ ...fake.router.report, state: "applying" } as RoutingReport));
    await settle();
    expect(said()).toContain("The result comes onto the board now.");
    expect(said()).toContain("Round: 1");
    expect(enabled(["Stop"])).toEqual([]);
  });
});
