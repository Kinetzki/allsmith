import { act, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { letRouterWork } from "../../../test/support/circuitPage";
import { CIRCUIT, ITEMS } from "../../../test/support/electronics";
import { click, open } from "../../../test/support/flat";
import { submit } from "../../../test/support/form";
import { settle } from "../../../test/support/open";
import type { Place } from "../../shared/contract";
import { itemSelection } from "../../shared/state/itemSelection";
import { session } from "../../shared/state/session";
import { onPointedOut } from "../../shared/state/simulationPanel";
import { openPageOf, turnToComponent, turnToNet } from ".";

const WIRE = `wire:${ITEMS.wire}`;
const LABEL = `label:${ITEMS.label}`;
const SUPPLY = `supply:${ITEMS.supply}`;
const PIN = `pin:${ITEMS.r1}:1`;
const R1 = `unit:${ITEMS.r1}:1`;

let stopListening = () => {};
afterEach(() => stopListening());

/** Opens the page and writes down what is pointed out there. */
async function openAndListen() {
  const places: Place[] = [];
  stopListening = onPointedOut((place) => places.push(place));
  return { ...(await open(CIRCUIT)), places };
}

const selected = () => itemSelection.get().selected;
const shown = () => {
  const project = session.get().snapshot?.project;
  const circuit = project?.circuits[0];
  if (!project || !circuit) throw new Error("There is no circuit.");
  return { project, circuit };
};
const pageName = () => openPageOf(shown().circuit)?.name;
const note = () => screen.queryByText(/any more/)?.textContent;

describe("T-CIRCUITUI-11: a click while the simulation is open", () => {
  it("tells the net or the pin, and selects as usual", async () => {
    const { renderer, places } = await openAndListen();
    await submit("Simulate");
    for (const item of [WIRE, LABEL, SUPPLY, PIN]) {
      await click(renderer, item);
      await settle();
      expect(selected()).toEqual([item]);
    }
    expect(places).toEqual([{ net: "LED" }, { net: "LED" }, { net: "GND" }, { pin: "R1.1" }]);
  });

  it("tells nothing of a component or an empty place", async () => {
    const { renderer, places } = await openAndListen();
    await submit("Simulate");
    await click(renderer, R1);
    expect(selected()).toEqual([R1]);
    await click(renderer, undefined);
    expect([selected(), places]).toEqual([[], []]);
  });

  it("only selects when the simulation is closed", async () => {
    const { renderer, places } = await openAndListen();
    await submit("Simulate");
    await submit("Simulate");
    await click(renderer, PIN);
    await click(renderer, WIRE);
    await settle();
    expect([selected(), places]).toEqual([[WIRE], []]);
  });

  it("works while the router keeps the circuit from being changed", async () => {
    const { fake, renderer, places } = await openAndListen();
    await submit("Simulate");
    await letRouterWork(fake);
    await click(renderer, PIN);
    expect(places).toEqual([{ pin: "R1.1" }]);
  });

  it("says over the page why the net could not be read", async () => {
    const { fake, renderer, places } = await openAndListen();
    await submit("Simulate");
    fake.refuse("query_nets", { code: "INTERNAL", message: "something broke" });
    await click(renderer, WIRE);
    await settle();
    expect(screen.getByText("Something broke.")).toBeTruthy();
    expect(places).toEqual([]);
  });
});

describe("the way from the simulation to the schematic", () => {
  it("opens the page of a component and selects it", async () => {
    await open(CIRCUIT);
    const { project, circuit } = shown();
    act(() => turnToComponent(project, circuit, ITEMS.r10));
    await settle();
    expect([pageName(), selected()]).toEqual(["Power", [`unit:${ITEMS.r10}:1`]]);
  });

  it("selects all that the page has of a net, and says when there is no such net", async () => {
    await open(CIRCUIT);
    const { project, circuit } = shown();
    await act(() => turnToNet(project, circuit, "LED"));
    expect(selected()).toEqual([PIN, WIRE, LABEL]);
    await act(() => turnToNet(project, circuit, "OUT"));
    expect(note()).toBe("The circuit has no net OUT any more.");
  });
});
