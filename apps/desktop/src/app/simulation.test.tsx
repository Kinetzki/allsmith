import { act, fireEvent, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { callsOf, onlyElectronics, start } from "../../test/support/app";
import { ITEMS } from "../../test/support/electronics";
import type { FakeFlatRenderer } from "../../test/support/fakeFlatRenderer";
import { drawAtOnce, lendRenderer } from "../../test/support/flat";
import { submit } from "../../test/support/form";
import { settle } from "../../test/support/open";
import { savedSetup, withSetups } from "../../test/support/simulation";
import type { Project } from "../shared/contract";

const WIRE = `wire:${ITEMS.wire}`;
const SIMULATION = "Simulation";
const DIVIDER = "Divider between schematic and simulation";

const prepare = (project: Project) => {
  onlyElectronics()(project);
  withSetups(savedSetup({ shown: [{ net: "OUT" }] }))(project);
};

/** Shows the window with a circuit that can be simulated. */
async function startWithCircuit() {
  drawAtOnce();
  const renderer = lendRenderer();
  const fake = await start({ prepare });
  fake.simulator.curves = { nets: { LED: () => 5, OUT: () => 2 }, currents: {} };
  return { fake, renderer };
}

const panels = () => screen.queryAllByRole("region", { name: SIMULATION });
const listedIn = (panel: HTMLElement | undefined) =>
  within(panel ?? document.body)
    .queryAllByRole("button", { name: /^Take .* away$/ })
    .map((one) => one.getAttribute("aria-label"));
const isPressed = (name: string) => screen.getByRole("button", { name }).getAttribute("aria-pressed");
const schematics = () => screen.getAllByRole("application", { name: /^Page / });

async function clickIn(picture: HTMLElement | undefined, renderer: FakeFlatRenderer, item: string): Promise<void> {
  if (!picture) throw new Error("There is no such view.");
  renderer.under = [item];
  const at = { button: 0, clientX: 100, clientY: 100 };
  fireEvent.pointerDown(picture, at);
  fireEvent.mouseDown(picture, { ...at, detail: 1 });
  fireEvent.pointerUp(picture, at);
  fireEvent.click(picture, at);
  await settle();
  await settle();
}

beforeEach(() => {
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(694);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(244);
});

describe("the simulation below the schematic", () => {
  it("T-CIRCUITUI-11: leaves the schematic as it is, and gets the curve of a net that is clicked", async () => {
    const { fake, renderer } = await startWithCircuit();
    const [schematic] = schematics();
    expect([panels().length, isPressed("Simulate")]).toEqual([0, "false"]);
    await submit("Simulate");
    expect([panels().length, isPressed("Simulate")]).toEqual([1, "true"]);
    await submit("Run");
    act(() => fake.simulator.finish());
    await settle();
    await settle();
    expect(listedIn(panels()[0])).toEqual(["Take OUT away"]);
    await clickIn(schematic, renderer, WIRE);
    expect(listedIn(panels()[0])).toEqual(["Take OUT away", "Take LED away"]);
    await clickIn(schematic, renderer, WIRE);
    expect(listedIn(panels()[0])).toEqual(["Take OUT away"]);

    await submit("Close the simulation");
    expect([panels().length, isPressed("Simulate")]).toEqual([0, "false"]);
    expect([schematics()[0], renderer.isFree]).toEqual([schematic, false]);
    await submit("Simulate");
    expect(listedIn(panels()[0])).toEqual(["Take OUT away"]);
    expect(callsOf(fake, "simulation_start")).toHaveLength(1);
  });

  it("T-SIMUI-12: writes the numbers of the curves into a file and says where it is", async () => {
    const { fake } = await startWithCircuit();
    await submit("Simulate");
    await submit("Run");
    act(() => fake.simulator.finish());
    await settle();
    await settle();
    const job = fake.simulator.latest?.job;
    const exportThese = async () => {
      fireEvent.click(screen.getByRole("button", { name: "Export as CSV" }));
      fireEvent.click(screen.getByRole("menuitem", { name: "These curves…" }));
      await settle();
    };
    fake.on("simulation_export", () => null);
    await exportThese();
    const asked = { job, of: [{ net: "OUT" }], part: null };
    expect(callsOf(fake, "simulation_export")).toEqual([["simulation_export", asked]]);
    expect(screen.queryByText(/^Exported/)).toBeNull();

    fake.refuse("simulation_export", { code: "SAVE_FAILED", message: "the disk is full" });
    await exportThese();
    expect(screen.getByRole("alert").textContent).toContain("The disk is full.");
    fake.off("simulation_export");
    await exportThese();
    expect(screen.getByText("Exported to C:\\Projects\\Bracket\\Blinker, Step.csv")).toBeTruthy();
  });

  it("T-SIMUI-06: gives a click in the schematic to the field that asks for it, whatever tool is chosen", async () => {
    const { fake, renderer } = await startWithCircuit();
    await submit("Simulate");
    await submit("Change the test setup");
    await submit("Wire");
    await submit("Add load");
    await clickIn(schematics()[0], renderer, WIRE);
    const loads = () => fake.project.circuits[0]?.test_setups[0]?.setup.loads.map(({ plus }) => plus);
    expect(loads()).toEqual([{ net: "LED" }]);
    expect(fake.applied.map(({ label }) => label)).toEqual(["Add load"]);
    expect(isPressed("Wire")).toBe("true");

    await submit("Add load");
    const other = lendRenderer();
    await submit("Split the view to the right");
    await settle();
    await clickIn(schematics()[1], other, WIRE);
    expect(loads()).toHaveLength(1);
    await clickIn(schematics()[0], renderer, WIRE);
    expect(loads()).toHaveLength(2);
  });

  it("shares the room by a divider that leaves both enough", async () => {
    await startWithCircuit();
    await submit("Simulate");
    const divider = screen.getByRole("separator", { name: DIVIDER });
    const share = () => divider.getAttribute("aria-valuenow");
    expect(share()).toBe("55");
    fireEvent.keyDown(divider, { key: "ArrowUp" });
    expect(share()).toBe("50");
    vi.spyOn(divider.parentElement!, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 100, 500, 400));
    fireEvent.pointerMove(divider, { buttons: 1, clientX: 50, clientY: 400 });
    expect(share()).toBe("75");
    fireEvent.pointerMove(divider, { buttons: 1, clientX: 50, clientY: 499 });
    expect(share()).toBe("85");
  });

  it("belongs to the view that it was opened in, as the click does", async () => {
    const { fake, renderer } = await startWithCircuit();
    const other = lendRenderer();
    await submit("Simulate");
    await submit("Run");
    act(() => fake.simulator.finish());
    await settle();
    await submit("Split the view to the right");
    await settle();
    expect(panels()).toHaveLength(2);
    const [one, both] = [["Take OUT away"], ["Take OUT away", "Take LED away"]];
    await clickIn(schematics()[1], other, WIRE);
    expect(panels().map(listedIn)).toEqual([one, both]);
    await clickIn(schematics()[0], renderer, WIRE);
    expect(panels().map(listedIn)).toEqual([both, both]);
    await clickIn(schematics()[1], other, WIRE);
    expect(panels().map(listedIn)).toEqual([both, one]);
    await submit("Simulate");
    expect(panels().map(listedIn)).toEqual([both]);
  });
});
