import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { CIRCUIT, ITEMS } from "../../../test/support/electronics";
import { openElectronics } from "../../../test/support/flat";
import { fill, holdBack, holdBackChanges, press, submit } from "../../../test/support/form";
import { changeAs, settle } from "../../../test/support/open";
import { OTHER_SETUP, savedSetup, SETUP, testSetup, withSetups } from "../../../test/support/simulation";
import type { FakeBackend } from "../../dev/fakeBackend";
import type { Command, Measured, Measurement, Place, SavedSetup, TestSetup } from "../../shared/contract";
import { circuitOf } from "../../shared/model/lookup";
import { useProject } from "../../shared/state/session";
import { pointOut } from "../../shared/state/simulationPanel";
import { openDocument } from "../../shared/state/workspace";
import type { ExportCurves } from "./results/ExportMenu";
import { TOLERANCES } from "./setup/variation";
import { SimulationPanel } from "./SimulationPanel";

const show = { toComponent: vi.fn(), toNet: vi.fn() };
const onExport = vi.fn<ExportCurves>();

function Panel() {
  const circuit = circuitOf(useProject(), CIRCUIT);
  return circuit ? <SimulationPanel circuit={circuit} show={show} onExport={onExport} /> : null;
}

/** Shows the panel of a circuit with these test setups. The played simulator goes on when it is told to. */
async function open(...setups: SavedSetup[]): Promise<FakeBackend> {
  const fake = await openElectronics(withSetups(...setups));
  fake.simulator.curves = { nets: { LED: () => 5, OUT: (time) => 500 * time }, currents: { "R1.1": () => 0.002 } };
  openDocument(CIRCUIT);
  render(<Panel />);
  await settle();
  return fake;
}

async function finish(fake: FakeBackend): Promise<void> {
  act(() => fake.simulator.finish());
  await settle();
  await settle();
}

async function runToTheEnd(fake: FakeBackend): Promise<void> {
  await submit("Run");
  await finish(fake);
}

async function startAsAgent(fake: FakeBackend, setup: string): Promise<void> {
  act(() => void fake.simulator.start("agent", ITEMS.circuit, setup));
  await settle();
}

async function point(place: Place): Promise<void> {
  act(() => pointOut(place));
  await settle();
}

const RESISTORS = [1000, 2000, 4000];

/** Three runs, with OUT 1 V higher at the end of each than of the one before. */
async function openSweep(): Promise<FakeBackend> {
  const variation = { type: "sweep" as const, of: { component: "R1" }, values: { list: RESISTORS } };
  const setup = testSetup({ variation, measurements: [{ ...voltageAt("OUT", "Peak"), at_most: 3 }] });
  const fake = await open(savedSetup({ setup, shown: [{ net: "OUT" }] }));
  fake.simulator.curves.nets.OUT = (time, run) => 100 * run * time;
  fake.simulator.prepare = (_, done) => {
    const [lowest, highest] = [{ value: 1, run: 1 }, { value: done, run: done }];
    const spread = { lowest, highest, passed: done, without_value: 0 };
    const peak: Measured = { name: "Peak", unit: "V", at_most: 3, ...(done === 3 && { passed: true }), spread };
    const values = RESISTORS.slice(0, done).map((value, index) => ({ run: index + 1, value, measured: [index + 1] }));
    fake.simulator.measurements = [peak];
    fake.simulator.runs = { name: "R1", unit: "Ω", values };
  };
  return fake;
}

const linesDrawn = () =>
  [...document.querySelectorAll("path.sm-line > title")].map(({ textContent }) => textContent?.replace("\u00a0", " "));

const called = (fake: FakeBackend, command: string) =>
  fake.calls.filter((call) => call.command === command).map(({ args }) => args);
const says = (words: string | RegExp) => screen.queryByText(words) !== null;
const button = (name: string) => screen.queryByRole<HTMLButtonElement>("button", { name });
/** Whose curves are listed beside the picture. */
const listed = (): string[] => {
  const names = screen.queryAllByRole("button", { name: /^Take .* away$/ });
  return names.map((one) => (one.getAttribute("aria-label") ?? "").slice("Take ".length, -" away".length));
};

const EXPORT = "Export as CSV";

/** Opens the menu of the export and says what it offers. */
function choices(): string[] {
  press(EXPORT);
  return screen.getAllByRole("menuitem").map(({ textContent }) => (textContent ?? "").replaceAll("\u00a0", " "));
}

const choose = (place: number) => fireEvent.click(screen.getAllByRole("menuitem")[place] as HTMLElement);

const voltageAt = (net: string, name = net): Measurement => ({
  name,
  of: { voltage: { plus: { net }, minus: null } },
  value: { type: "highest" },
  during: null,
  at_least: null,
  at_most: null,
});

/** Puts this test setup in the place of the first. */
const replacing = (setup: Partial<TestSetup>): Command => ({
  type: "edit_circuit",
  circuit: ITEMS.circuit,
  edits: [{ type: "set_test_setup", test_setup: savedSetup({ setup: testSetup(setup) }) }],
});

/** Another value for R1. */
function valueOf(fake: FakeBackend, value: string): Command {
  const r1 = fake.project.circuits[0]?.components.find(({ id }) => id === ITEMS.r1);
  if (!r1) throw new Error("R1 is gone.");
  const { reference, footprint, fitted, presence, fields } = r1;
  const details = { reference, value, footprint, fitted, presence, fields };
  const edits = [{ type: "set_details" as const, component: ITEMS.r1, details }];
  return { type: "edit_circuit", circuit: ITEMS.circuit, edits };
}

beforeEach(() => {
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(694);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(244);
});

describe("SimulationPanel", () => {
  it("T-SIMUI-01: runs a test setup and shows only what the app tells", async () => {
    const fake = await open(savedSetup());
    expect(says("This test setup has no result yet.")).toBe(true);
    const letThrough = holdBack(fake, "simulation_start", ({ circuit, testSetup }) =>
      fake.simulator.start("user", circuit as string, testSetup as string),
    );
    await submit("Run");
    expect(called(fake, "simulation_start")).toEqual([{ circuit: ITEMS.circuit, testSetup: SETUP }]);
    expect([button("Stop"), says("Running")]).toEqual([null, false]);
    await letThrough();
    expect([says("Running"), says(/0:00/)]).toEqual([true, true]);
    expect(screen.queryByRole("application")).toBeNull();
    await finish(fake);
    expect([button("Stop"), says("Running")]).toEqual([null, false]);
    expect(screen.getByRole("application", { name: "Curves over time" })).toBeTruthy();
  });

  it("T-SIMUI-01: stops it, and says so only when the app does", async () => {
    const fake = await open(savedSetup());
    await submit("Run");
    const letThrough = holdBack(fake, "simulation_stop", ({ job }) => fake.simulator.stop(job as string));
    await submit("Stop");
    expect(called(fake, "simulation_stop")).toEqual([{ job: fake.simulator.latest?.job }]);
    expect([button("Stopping…")?.disabled, says("Running")]).toEqual([true, true]);
    await letThrough();
    expect([button("Stopping…"), says("Running")]).toEqual([null, false]);
    expect(says("This test setup has no result yet.")).toBe(true);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("T-SIMUI-01: runs with everything that was entered before, also when that still waits", async () => {
    const fake = await open(savedSetup());
    await submit("Change the test setup");
    press(/^supply/);
    const goOn = holdBackChanges(fake);
    for (const [label, value] of [["Voltage", "7 V"], ["Inner resistance", "10 Ω"]] as const) {
      fill(label, value);
      fireEvent.blur(screen.getByLabelText(label));
    }
    await submit("Run");
    await goOn();
    expect(called(fake, "simulation_start")).toEqual([]);
    await goOn();
    expect(called(fake, "simulation_start")).toHaveLength(1);
    await finish(fake);
    expect(says("Outdated")).toBe(false);
  });

  it("T-SIMUI-10: tells how many runs are done, and then shows a line for each value", async () => {
    const fake = await openSweep();
    await submit("Run");
    expect(screen.getByRole("status").parentElement?.textContent).toBe("Running, 0 of 3 runs");
    act(() => fake.simulator.comeTo(2));
    expect(screen.getByRole("status").parentElement?.textContent).toBe("Running, 2 of 3 runs");
    // Whoever hears the window instead of seeing it is not told of each run.
    expect(screen.getByRole("status").textContent).toBe("Running");
    await finish(fake);
    expect(linesDrawn()).toEqual(["OUT, 1 kΩ", "OUT, 2 kΩ", "OUT, 4 kΩ"]);
    expect(screen.getByRole("slider", { name: "Peak over R1" })).toBeTruthy();
    expect(says("All passed")).toBe(true);
    await runToTheEnd(fake);
    expect(screen.queryByLabelText("Show the run before")).toBeNull();
  });

  it("T-SIMUI-10: keeps what the finished runs have found when it is stopped", async () => {
    const fake = await openSweep();
    await submit("Run");
    act(() => fake.simulator.comeTo(2));
    await submit("Stop");
    await settle();
    expect(says("Stopped after 2 of 3 runs.")).toBe(true);
    expect(linesDrawn()).toEqual(["OUT, 1 kΩ", "OUT, 2 kΩ"]);
    expect(screen.getAllByText("Not decided")).toHaveLength(2);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("keeps the last result when a simulation is stopped before its first run is done", async () => {
    const fake = await openSweep();
    await runToTheEnd(fake);
    await submit("Run");
    await submit("Stop");
    await settle();
    expect([says(/^Stopped after/), linesDrawn().length]).toEqual([false, 3]);
  });

  it("T-SIMUI-01: waits for its turn, and can be stopped then as well", async () => {
    const fake = await open(savedSetup(), savedSetup({ id: OTHER_SETUP, name: "Ripple" }));
    await startAsAgent(fake, OTHER_SETUP);
    await submit("Run");
    expect(says("Waiting for its turn")).toBe(true);
    await submit("Stop");
    expect(button("Run")).not.toBeNull();
    await submit("Run");
    await finish(fake);
    expect(says("Running")).toBe(true);
  });

  it.each<[string, (fake: FakeBackend) => Promise<void>]>([
    ["the user", () => submit("Run")],
    ["an agent", (fake) => startAsAgent(fake, SETUP)],
  ])("T-SIMUI-15: ends what %s simulates with a test setup that is deleted", async (_, begin) => {
    const fake = await open(savedSetup(), savedSetup({ id: OTHER_SETUP, name: "Ripple" }));
    await begin(fake);
    const { job } = fake.simulator.latest!;
    await submit("Delete the test setup");
    await settle();
    expect(called(fake, "simulation_stop")).toEqual([{ job }]);
    await submit("Run");
    expect([says("Running"), says("Waiting for its turn")]).toEqual([true, false]);
  });

  it("T-SIMUI-15: ends neither the simulation of another test setup nor one that is over", async () => {
    const fake = await open(savedSetup(), savedSetup({ id: OTHER_SETUP, name: "Ripple" }));
    await runToTheEnd(fake);
    await startAsAgent(fake, OTHER_SETUP);
    await submit("Delete the test setup");
    await settle();
    expect([called(fake, "simulation_stop"), says("Started by an agent, running")]).toEqual([[], true]);
  });

  it("T-SIMUI-15: goes on when the test setup cannot be deleted", async () => {
    const fake = await open(savedSetup());
    await submit("Run");
    fake.refuse("change_apply", { code: "INVALID_ARGS", message: "The app does not want it." });
    await submit("Delete the test setup");
    await settle();
    expect(screen.getByRole("alert").textContent).toBe("The app does not want it.");
    expect([called(fake, "simulation_stop"), says("Running")]).toEqual([[], true]);
  });

  it("T-SIMUI-01: shows the same for what an agent runs, with who it was", async () => {
    const fake = await open(savedSetup());
    await startAsAgent(fake, SETUP);
    expect([says("Started by an agent, running"), button("Run")]).toEqual([true, null]);
    await finish(fake);
    expect(says("Result of an agent")).toBe(true);
    expect(screen.getByRole("application", { name: "Curves over time" })).toBeTruthy();
    await runToTheEnd(fake);
    expect(says("Result of an agent")).toBe(false);
  });

  it("T-SIMUI-02: names what the result rests on, above the curves", async () => {
    const fake = await open(savedSetup());
    fake.simulator.basis = {
      left_out: [{ component: ITEMS.r10, reference: "R10", reason: "no_model", nets: ["LED"] }],
      models: [],
      held: ["SDA"],
      nothing_to_simulate: 1,
      old_models: [],
    };
    await runToTheEnd(fake);
    press("1 part left out");
    press("1 held net");
    expect(says("1 part has nothing to simulate, such as a connector.")).toBe(true);
  });

  it("T-SIMUI-11: names the tolerances that it goes without as well", async () => {
    const setup = testSetup({ variation: TOLERANCES });
    const fake = await open(savedSetup({ setup }));
    const unreadable = [{ component: ITEMS.r1, reference: "R1", text: "about 5" }];
    fake.simulator.runs = { tolerances: { with: 1, without: 0, unreadable, influences: [] } };
    await runToTheEnd(fake);
    press("1 unreadable tolerance");
    fireEvent.click(screen.getByRole("menuitem", { name: "R1: about 5" }));
    expect(show.toComponent).toHaveBeenLastCalledWith(ITEMS.r1);
  });

  it("T-SIMUI-05: compares with the run before", async () => {
    const fake = await open(savedSetup({ shown: [{ net: "OUT" }] }));
    await runToTheEnd(fake);
    expect(screen.queryByLabelText("Show the run before")).toBeNull();
    await runToTheEnd(fake);
    expect(screen.getByLabelText<HTMLInputElement>("Show the run before").checked).toBe(true);
  });

  it("T-SIMUI-09: marks a result as outdated after a change, and runs nothing by itself", async () => {
    const fake = await open(savedSetup({ shown: [{ net: "OUT" }] }));
    await runToTheEnd(fake);
    expect(says("Outdated")).toBe(false);
    await changeAs(fake, "agent", [valueOf(fake, "22k")]);
    expect([says("Outdated"), listed()]).toEqual([true, ["OUT"]]);
    expect(called(fake, "simulation_start")).toHaveLength(1);
    await changeAs(fake, "user", [valueOf(fake, "10k")]);
    expect(says("Outdated")).toBe(false);
  });

  it("T-SIMUI-08: says why there is no result, with an advice, and keeps the last one", async () => {
    const fake = await open(savedSetup({ shown: [{ net: "OUT" }] }));
    await runToTheEnd(fake);
    await submit("Run");
    const noSolution = { code: "NO_SOLUTION", message: "the simulator found no solution at OUT" } as const;
    act(() => fake.simulator.fail({ ...noSolution, details: { places: ["OUT"], time: null } }));
    await settle();
    expect(screen.getByRole("alert").textContent).toBe(
      "The simulator found no solution at OUT. Try to begin with everything at 0 V, as when it is switched on.",
    );
    expect(listed()).toEqual(["OUT"]);
    await submit("Run");
    expect(screen.queryByRole("alert")).toBeNull();
    act(() => fake.simulator.fail({ ...noSolution, details: { places: ["OUT"], time: 0.0000125 } }));
    await settle();
    expect(screen.getByRole("alert").textContent).toBe(
      "The simulator found no solution at OUT. A capacitor of 10 pF from there to 0 V can help, " +
        "because models from files often lack the small capacitances of real parts.",
    );
    await submit("Run");
    const message = "the circuit has no state at rest. Simulate it over time instead, beginning from zero";
    act(() => fake.simulator.fail({ code: "NO_SOLUTION", message, details: { places: ["OUT"], time: null } }));
    await settle();
    expect(screen.getByRole("alert").textContent?.trim()).toMatch(/beginning from zero\.$/);
  });

  it("T-SIMUI-08: says why a test setup cannot run", async () => {
    const fake = await open(savedSetup());
    fake.refuse("simulation_start", { code: "NOTHING_TO_SIMULATE", message: "no component has anything to simulate" });
    await submit("Run");
    expect(screen.getByRole("alert").textContent?.trim()).toBe("No component has anything to simulate.");
    fake.off("simulation_start");
    await submit("Run");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("T-SIMUI-08: says why a test setup cannot run only as long as that is about what is there", async () => {
    const [good] = testSetup().sources;
    const faulty = { ...good!, name: "faulty", plus: { net: "NONE" } };
    const fake = await open(savedSetup({ setup: testSetup({ sources: [faulty, good!] }) }));
    const field = "sources[0].plus";
    const message = `invalid value for ${field}: the circuit has no net NONE`;
    const told = () => screen.queryByRole("alert")?.textContent?.trim();
    fake.refuse("simulation_start", { code: "SETUP_INVALID", message, details: { field } });
    await submit("Run");
    expect(told()).toBe("faulty: the circuit has no net NONE.");
    await changeAs(fake, "agent", [replacing({ sources: [good!] })]);
    expect(told()).toBeUndefined();
    await submit("Run");
    expect(told()).toBe("supply: the circuit has no net NONE.");
    fake.off("simulation_start");
    await startAsAgent(fake, SETUP);
    expect(told()).toBeUndefined();
    await finish(fake);
    expect(told()).toBeUndefined();
  });

  it("says that a simulation took too long", async () => {
    const fake = await open(savedSetup());
    await submit("Run");
    act(() => fake.simulator.runOutOfTime());
    await settle();
    const reason = "It was stopped, because it took longer than 10 minutes.";
    expect(screen.getByRole("alert").textContent?.trim()).toBe(reason);
  });

  it("T-CIRCUITUI-11: adds what is pointed out to the curves, and takes it away again", async () => {
    const fake = await open(savedSetup({ shown: [{ net: "OUT" }] }));
    await runToTheEnd(fake);
    await point({ net: "LED" });
    await point({ pin: "R1.1" });
    expect(listed()).toEqual(["OUT", "LED", "Current into R1.1"]);
    await point({ net: "OUT" });
    expect(listed()).toEqual(["LED", "Current into R1.1"]);
    await submit("Take LED away");
    expect(listed()).toEqual(["Current into R1.1"]);
    await runToTheEnd(fake);
    expect(listed()).toEqual(["Current into R1.1"]);
  });

  it("begins with what the test setup shows, a pin being the net that it is at", async () => {
    const fake = await open(savedSetup({ shown: [{ pin: "R1.1" }, { current: "R1.1" }, { pin: "R1.2" }] }));
    await runToTheEnd(fake);
    expect(listed()).toEqual(["LED", "Current into R1.1"]);
  });

  it("T-SIMUI-09: keeps the curves of an outdated result when a net has another name by now", async () => {
    const at = (net: string) => ({ measurements: [voltageAt(net, "Highest")] });
    const fake = await open(savedSetup({ setup: testSetup(at("LED")) }));
    await runToTheEnd(fake);
    expect([listed(), linesDrawn()]).toEqual([["LED"], ["LED"]]);
    await changeAs(fake, "user", [replacing(at("LAMP"))]);
    expect([says("Outdated"), listed(), linesDrawn()]).toEqual([true, ["LED"], ["LED"]]);
    fake.simulator.curves.nets.LAMP = () => 4;
    await runToTheEnd(fake);
    expect([says("Outdated"), listed(), linesDrawn()]).toEqual([false, ["LAMP"], ["LAMP"]]);
  });

  it("T-SIMUI-09: keeps them as well when a pin is at a net that has another name by itself", async () => {
    const atPin: Measurement = { ...voltageAt("R1"), of: { voltage: { plus: { pin: "R1.1" }, minus: null } } };
    const fake = await openElectronics(withSetups(savedSetup({ setup: testSetup({ measurements: [atPin] }) })));
    let name = "Net-(R1-Pad1)";
    fake.on("query_nets", ({ items }) => (items as string[]).map(() => name));
    fake.simulator.curves = { nets: { [name]: () => 5 }, currents: {} };
    openDocument(CIRCUIT);
    render(<Panel />);
    await settle();
    await runToTheEnd(fake);
    expect(linesDrawn()).toEqual(["Net-(R1-Pad1)"]);
    name = "Net-(C1-Pad1)";
    await changeAs(fake, "user", [valueOf(fake, "4k7")]);
    expect([listed(), linesDrawn()]).toEqual([["Net-(R1-Pad1)"], ["Net-(R1-Pad1)"]]);
  });

  it("begins with what is measured when the test setup shows nothing, except for 0 V", async () => {
    const measurements: Measurement[] = [
      { ...voltageAt("OUT"), of: { voltage: { plus: { net: "OUT" }, minus: { net: "GND" } } } },
      { ...voltageAt("OUT", "Lowest"), value: { type: "lowest" } },
      { ...voltageAt("OUT", "Current"), of: { current: "R1.1" } },
      { ...voltageAt("OUT", "Power"), of: { power: "R1" } },
    ];
    const fake = await open(savedSetup({ setup: testSetup({ measurements }) }));
    await runToTheEnd(fake);
    expect(listed()).toEqual(["OUT", "Current into R1.1"]);
  });

  it("shows no more curves than can be told apart", async () => {
    const names = Array.from({ length: 10 }, (_, index) => `N${index}`);
    const fake = await open(savedSetup({ shown: names.map((net) => ({ net })) }));
    fake.simulator.curves = { nets: Object.fromEntries(names.map((net) => [net, () => 1])), currents: {} };
    await runToTheEnd(fake);
    expect(listed()).toEqual(names.slice(0, 8));
    expect(says("More curves than these could not be told apart.")).toBe(true);
    await point({ net: "N9" });
    expect(listed()).toHaveLength(8);
    await point({ net: "N2" });
    await point({ net: "N9" });
    expect(listed().at(-1)).toBe("N9");
  });

  it("has the current into a pin recorded from the next run on", async () => {
    const fake = await open(savedSetup({ shown: [{ net: "OUT" }] }));
    await runToTheEnd(fake);
    await point({ pin: "R1.2" });
    expect(says("It was not recorded.")).toBe(true);
    await submit("Record it");
    await settle();
    const test_setup = savedSetup({ shown: [{ net: "OUT" }], setup: testSetup({ currents: ["R1.2"] }) });
    expect(fake.applied.at(-1)?.commands).toEqual([
      { type: "edit_circuit", circuit: ITEMS.circuit, edits: [{ type: "set_test_setup", test_setup }] },
    ]);
    expect(says("It is recorded from the next run on.")).toBe(true);
    fake.simulator.curves.currents["R1.2"] = () => 0.001;
    await runToTheEnd(fake);
    expect(says(/recorded/)).toBe(false);
  });

  it("offers no recording of a part that is left out", async () => {
    const fake = await open(savedSetup());
    fake.simulator.basis.left_out = [{ component: ITEMS.r1, reference: "R1", reason: "no_model", nets: [] }];
    await runToTheEnd(fake);
    await point({ pin: "R1.2" });
    expect([says("R1 is left out of the simulation."), button("Record it")]).toEqual([true, null]);
  });

  it("lists what is pointed out first at rest, also when it has no value", async () => {
    const fake = await open(savedSetup({ setup: testSetup({ calculation: { type: "at_rest" } }) }));
    fake.simulator.atRest = "switched_on_instead";
    await runToTheEnd(fake);
    expect(says(/^The simulator alone found another state at rest/)).toBe(true);
    await point({ net: "GND" });
    await point({ net: "OUT" });
    const table = within(screen.getByRole("table", { name: "Voltages and currents at rest" }));
    expect(table.getAllByRole<HTMLTableRowElement>("row").map((row) => row.cells[0]?.textContent)).toEqual([
      "Net or pin",
      "GNDGND is the net that counts as 0 V, so it has no curve.",
      "OUT",
      "Current into R1.1",
      "LED",
    ]);
    await submit("Take GND away");
    expect(says(/counts as 0 V/)).toBe(false);
  });

  it("warns when nothing confirms the state at rest", async () => {
    const fake = await open(savedSetup());
    fake.simulator.atRest = "unconfirmed";
    await runToTheEnd(fake);
    expect(says(/^The simulator alone found this state .* Switching the circuit on did not confirm it/)).toBe(true);
    fake.simulator.atRest = "both_ways";
    await runToTheEnd(fake);
    expect(says(/state at rest/)).toBe(false);
  });

  it("T-SIMUI-02: says when the simulator could not be as exact as usual", async () => {
    const fake = await open(savedSetup());
    fake.simulator.lessExact = 1;
    await runToTheEnd(fake);
    expect(says(/^The simulator gave up with its usual accuracy .* small signals can be less exact\.$/)).toBe(true);
    fake.simulator.lessExact = undefined;
    await runToTheEnd(fake);
    expect(says(/usual accuracy/)).toBe(false);
  });

  it("T-SIMUI-02: says in how many of several runs it was less exact", async () => {
    const fake = await openSweep();
    fake.simulator.lessExact = 2;
    await runToTheEnd(fake);
    expect(says(/^In 2 of 3 runs the simulator gave up with its usual accuracy/)).toBe(true);
  });

  it("keeps results, curves and failures of each test setup apart", async () => {
    const other = savedSetup({ id: OTHER_SETUP, name: "Ripple", shown: [{ net: "LED" }] });
    const fake = await open(savedSetup({ shown: [{ net: "OUT" }] }), other);
    await runToTheEnd(fake);
    await point({ pin: "R1.1" });
    press("Test setup Step");
    expect(screen.getAllByRole("menuitemcheckbox").map((item) => [item.textContent, item.ariaChecked])).toEqual([
      ["Step", "true"],
      ["Ripple", "false"],
    ]);
    const letThrough = holdBack(fake, "simulation_results", ({ circuit, testSetup }) =>
      fake.simulator.results(circuit as string, testSetup as string),
    );
    await act(async () => screen.getByRole("menuitemcheckbox", { name: "Ripple" }).click());
    expect([says("This test setup has no result yet."), listed()]).toEqual([false, []]);
    await letThrough();
    fake.off("simulation_results");
    expect([says("This test setup has no result yet."), listed()]).toEqual([true, []]);
    await runToTheEnd(fake);
    expect(listed()).toEqual(["LED"]);
    press("Test setup Ripple");
    await act(async () => screen.getByRole("menuitemcheckbox", { name: "Step" }).click());
    await settle();
    expect(listed()).toEqual(["OUT", "Current into R1.1"]);
  });

  it("takes the first test setup when the chosen one is deleted, and says when there is none", async () => {
    const fake = await open(savedSetup());
    const remove: Command = {
      type: "edit_circuit",
      circuit: ITEMS.circuit,
      edits: [{ type: "delete_test_setup", test_setup: SETUP }],
    };
    await changeAs(fake, "agent", [remove]);
    expect([says(/^This circuit has no test setup yet/), button("Run")]).toEqual([true, null]);
  });

  it("T-SIMUI-12: exports the curves that are there, the part that is seen, or everything", async () => {
    const fake = await open(savedSetup({ shown: [{ net: "OUT" }, { net: "SDA" }] }));
    expect(button(EXPORT)).toBeNull();
    await submit("Run");
    expect(button(EXPORT)).toBeNull();
    await finish(fake);
    const job = fake.simulator.latest?.job;
    expect(listed()).toEqual(["OUT", "SDA"]);
    expect(choices()).toEqual(["These curves…", "Everything that was recorded…"]);
    choose(0);
    expect(onExport).toHaveBeenLastCalledWith(job, [{ net: "OUT" }], null);

    const chart = screen.getByRole("application", { name: "Curves over time" });
    fireEvent.keyDown(chart, { key: "+" });
    await settle();
    expect(choices()[1]).toBe("These curves from 0.83 ms to 9.17 ms…");
    choose(1);
    const seen = [expect.closeTo(0.01 / 12, 6), expect.closeTo(0.11 / 12, 6)];
    expect(onExport).toHaveBeenLastCalledWith(job, [{ net: "OUT" }], seen);
    expect(choices()[2]).toBe("Everything that was recorded…");
    choose(2);
    expect(onExport).toHaveBeenLastCalledWith(job, [], null);

    fireEvent.keyDown(chart, { key: "Home" });
    await submit("Take OUT away");
    expect(choices()).toEqual(["Everything that was recorded…"]);
  });

  it("T-SIMUI-12: exports everything at rest, and has no parts of a sweep there", async () => {
    const calculation = { type: "at_rest" as const };
    const variation = { type: "sweep" as const, of: { component: "R1" }, values: { list: RESISTORS } };
    const [setup, shown] = [testSetup({ calculation }), [{ net: "OUT" }]];
    const sweep = { id: OTHER_SETUP, name: "Sweep", setup: { ...setup, variation }, shown };
    const fake = await open(savedSetup({ setup, shown }), savedSetup(sweep));
    await runToTheEnd(fake);
    expect(choices()).toEqual(["Everything that was recorded…"]);
    press("Test setup Step");
    fireEvent.click(screen.getByRole("menuitemcheckbox", { name: "Sweep" }));
    const values = RESISTORS.map((value, index) => ({ run: index + 1, value, measured: [] }));
    fake.simulator.runs = { name: "R1", unit: "Ω", values };
    await runToTheEnd(fake);
    fireEvent.keyDown(screen.getByRole("application", { name: "Curves over R1" }), { key: "+" });
    await settle();
    expect(button("Show all values")).not.toBeNull();
    expect(choices()).toEqual(["These curves…", "Everything that was recorded…"]);
  });

  it("tells when the last result cannot be read", async () => {
    const fake = await open();
    fake.refuse("simulation_results", { code: "INTERNAL", message: "something broke" });
    const add: Command = {
      type: "edit_circuit",
      circuit: ITEMS.circuit,
      edits: [{ type: "set_test_setup", test_setup: savedSetup() }],
    };
    await changeAs(fake, "agent", [add]);
    expect(screen.getByRole("alert").textContent).toBe("The last result could not be read. Something broke.");
  });
});
