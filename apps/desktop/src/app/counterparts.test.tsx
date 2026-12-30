import { act, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { onlyElectronics, startWithFlatView } from "../../test/support/app";
import { board, BOARD, CIRCUIT, electronics, ITEMS } from "../../test/support/electronics";
import { click, lendRenderer } from "../../test/support/flat";
import { submit, turnTo } from "../../test/support/form";
import { settle } from "../../test/support/open";
import { id } from "../dev/sample";
import { openPageOf } from "../features/circuit";
import type { Circuit, Component, Project } from "../shared/contract";
import { itemSelection } from "../shared/state/itemSelection";
import { type DocumentRef, openDocument, workspace } from "../shared/state/workspace";

const TO_BOARD = "Show on the board";
const TO_CIRCUIT = "Show in the circuit";
const R1 = `unit:${ITEMS.r1}:1`;
const ALL_OF_LED = [`pin:${ITEMS.r1}:1`, `wire:${ITEMS.wire}`, `label:${ITEMS.label}`];
const SECOND_BOARD = { type: "board", id: id(560) } as const;

const selected = () => itemSelection.get().selected;
const place = () => [workspace.get().document?.id, selected()];
const offered = (name: string) => screen.queryByRole("button", { name }) !== null;

/** Starts with the circuit of the sample, and a view for the board that opens after it. */
async function startInCircuit(prepare: (circuit: Circuit, project: Project) => void = () => undefined) {
  const { fake, renderer } = await startWithFlatView((project) => {
    onlyElectronics()(project);
    const [circuit] = project.circuits;
    if (circuit) prepare(circuit, project);
  });
  const next = lendRenderer();
  return { fake, renderer, next };
}

/** The same, but the board is open. */
async function startOnBoard(prepare?: (circuit: Circuit, project: Project) => void) {
  const { fake, next } = await startInCircuit(prepare);
  await turnTo("Boards");
  lendRenderer();
  return { fake, renderer: next };
}

async function follow(name: string): Promise<void> {
  await submit(name);
  await settle();
  await settle();
}

async function openAndSelect(document: DocumentRef, item: string): Promise<void> {
  act(() => openDocument(document));
  await settle();
  act(() => itemSelection.set({ selected: [item] }));
  await settle();
}

const change = (circuit: Circuit, component: string, changed: Partial<Component>) =>
  Object.assign(circuit.components.find((one) => one.id === component) ?? {}, changed);

describe("T-CIRCUITUI-32 from the circuit to its board", () => {
  it("T-CIRCUITUI-32 opens the board at a component, where it is selected", async () => {
    const { renderer, next } = await startInCircuit();
    await click(renderer, R1);
    await follow(TO_BOARD);
    expect(place()).toEqual([ITEMS.board, [`component:${ITEMS.r1}`]]);
    expect(next.last("show")).toBeDefined();
  });

  it.each([
    ["a wire", `wire:${ITEMS.wire}`, "LED"],
    ["a pin", `pin:${ITEMS.r1}:1`, "LED"],
    ["a name", `label:${ITEMS.label}`, "LED"],
    ["a supply symbol", `supply:${ITEMS.supply}`, "GND"],
  ])("T-CIRCUITUI-32 lights up the net of %s on the board", async (_, item, net) => {
    const { renderer } = await startInCircuit((circuit) => {
      const pin = (name: string) => ({ type: "net", net: name, length: 2.54 }) as const;
      change(circuit, ITEMS.r1, { pins: { "1": pin("LED"), "2": pin("GND") } });
    });
    await click(renderer, item);
    await settle();
    await follow(TO_BOARD);
    expect(place()).toEqual([ITEMS.board, [`net:${net}`]]);
  });

  it("T-CIRCUITUI-32 says so when the board has nothing of the net", async () => {
    const { renderer } = await startInCircuit();
    await click(renderer, `supply:${ITEMS.supply}`);
    await settle();
    await follow(TO_BOARD);
    expect(place()).toEqual([ITEMS.board, []]);
    expect(screen.getByRole("alert").textContent).toBe("Nothing on this board belongs to the net GND.");
  });

  it("T-CIRCUITUI-32 does not offer it for what does not belong on the board", async () => {
    const { renderer } = await startInCircuit((circuit) => {
      change(circuit, ITEMS.r2, { presence: { on_board: false, in_bill: true, in_placement: true } });
    });
    await click(renderer, `unit:${ITEMS.r2}:1`);
    expect(offered(TO_BOARD)).toBe(false);
    await click(renderer, R1);
    expect(offered(TO_BOARD)).toBe(true);
    await click(renderer, `pin:${ITEMS.r1}:2`);
    await settle();
    expect(offered(TO_BOARD)).toBe(false);
  });

  it("T-CIRCUITUI-32 does not offer it to a circuit that has no board", async () => {
    const { renderer } = await startInCircuit((_, project) => void (project.boards = []));
    await click(renderer, R1);
    expect(offered(TO_BOARD)).toBe(false);
    await click(renderer, `label:${ITEMS.label}`);
    expect([offered("Rename the net…"), offered(TO_BOARD)]).toEqual([true, false]);
  });

  it("T-CIRCUITUI-32 prefers the board that was open last", async () => {
    await startInCircuit((_, project) => {
      project.boards.push(board(SECOND_BOARD.id, "Second board", { circuit: ITEMS.circuit }));
    });
    for (const last of [BOARD, SECOND_BOARD]) {
      await openAndSelect(last, `component:${ITEMS.r2}`);
      await openAndSelect(CIRCUIT, R1);
      await follow(TO_BOARD);
      expect(place()).toEqual([last.id, [`component:${ITEMS.r1}`]]);
    }
  });
});

describe("T-BOARDUI-48 from the board to its circuit", () => {
  it("T-BOARDUI-48 opens the page of a component, where it is selected", async () => {
    const { renderer } = await startOnBoard();
    await click(renderer, `component:${ITEMS.r1}`);
    await follow(TO_CIRCUIT);
    expect(place()).toEqual([ITEMS.circuit, [R1]]);
  });

  it("T-BOARDUI-48 opens another page when the component stands there", async () => {
    const { renderer } = await startOnBoard();
    await click(renderer, `component:${ITEMS.r10}`);
    await follow(TO_CIRCUIT);
    const [circuit] = electronics().circuits;
    expect(place()).toEqual([ITEMS.circuit, [`unit:${ITEMS.r10}:1`]]);
    expect(circuit && openPageOf(circuit)?.name).toBe("Power");
  });

  it("T-BOARDUI-48 selects everything that the page has of a net", async () => {
    const { renderer } = await startOnBoard();
    await click(renderer, `track:${ITEMS.track}`);
    await follow(TO_CIRCUIT);
    expect(place()).toEqual([ITEMS.circuit, ALL_OF_LED]);
  });

  it("T-BOARDUI-48 leads there from the net itself, also to another page", async () => {
    const { renderer } = await startOnBoard((circuit) => {
      const [main, power] = circuit.pages;
      power?.labels.push(...(main?.labels.splice(0) ?? []));
      change(circuit, ITEMS.r1, { pins: {} });
    });
    await click(renderer, `track:${ITEMS.track}`);
    await submit("Show the whole net");
    await settle();
    await follow(TO_CIRCUIT);
    expect(place()).toEqual([ITEMS.circuit, [`label:${ITEMS.label}`]]);
  });

  it("T-BOARDUI-48 is not offered for what is only on the board, or stands on no page", async () => {
    const { renderer } = await startOnBoard((circuit) => change(circuit, ITEMS.r1, { units: [] }));
    for (const item of [`loose:${ITEMS.hole}`, `component:${ITEMS.r1}`, `via:${ITEMS.via}`]) {
      await click(renderer, item);
      await settle();
      expect(offered(TO_CIRCUIT)).toBe(false);
    }
    await click(renderer, `component:${ITEMS.r10}`);
    expect(offered(TO_CIRCUIT)).toBe(true);
  });

  it("T-BOARDUI-48 goes to the pane that shows the circuit already, and back", async () => {
    await startWithFlatView(onlyElectronics());
    const left = workspace.get().active;
    await submit("Split the view to the right");
    const right = workspace.get().active;
    await openAndSelect(BOARD, `component:${ITEMS.r1}`);
    await follow(TO_CIRCUIT);
    expect([workspace.get().active, ...place()]).toEqual([left, ITEMS.circuit, [R1]]);
    await follow(TO_BOARD);
    expect([workspace.get().active, ...place()]).toEqual([right, ITEMS.board, [`component:${ITEMS.r1}`]]);
  });
});
