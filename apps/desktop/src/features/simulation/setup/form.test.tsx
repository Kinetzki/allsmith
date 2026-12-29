import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { CIRCUIT, ITEMS } from "../../../../test/support/electronics";
import { openElectronics } from "../../../../test/support/flat";
import { fill, holdBackChanges, press, submit } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import { OTHER_SETUP, savedSetup, testSetup, withSetups } from "../../../../test/support/simulation";
import type { FakeBackend } from "../../../dev/fakeBackend";
import type { Measurement, Place, SavedSetup, Source, TestSetup } from "../../../shared/contract";
import { circuitOf } from "../../../shared/model/lookup";
import { isPicture } from "../../../shared/renderer/overPicture";
import { undo, useProject } from "../../../shared/state/session";
import { pointOut } from "../../../shared/state/simulationPanel";
import { openDocument } from "../../../shared/state/workspace";
import { SimulationPanel } from "../SimulationPanel";

const show = { toComponent: vi.fn(), toNet: vi.fn() };

function Panel() {
  const circuit = circuitOf(useProject(), CIRCUIT);
  return circuit ? <SimulationPanel circuit={circuit} show={show} onExport={vi.fn()} /> : null;
}

/** Shows the panel of a circuit with these test setups. The form of the first one is open. */
async function open(...setups: SavedSetup[]): Promise<FakeBackend> {
  const fake = await openElectronics(withSetups(...setups));
  openDocument(CIRCUIT);
  render(<Panel />);
  await settle();
  if (setups.length > 0) await submit("Change the test setup");
  return fake;
}

const setupsIn = (fake: FakeBackend) =>
  fake.project.circuits.find(({ id }) => id === ITEMS.circuit)?.test_setups ?? [];
const saved = (fake: FakeBackend): SavedSetup => setupsIn(fake)[0]!;
const setupIn = (fake: FakeBackend): TestSetup => saved(fake).setup;

/** Gives the labels of the changes that were asked for since the last look. */
function lookAt(fake: FakeBackend): () => (string | null)[] {
  let seen = 0;
  return () => {
    const fresh = fake.applied.slice(seen);
    seen = fake.applied.length;
    return fresh.map(({ label }) => label);
  };
}

async function point(place: Place): Promise<void> {
  act(() => pointOut(place));
  await settle();
  await settle();
}

/** Clicks the trash of the test setup. The first click of a double click counts 1, the second one 2. */
async function clickTrash(count = 1): Promise<void> {
  fireEvent.click(screen.getByRole("button", { name: "Delete the test setup" }), { detail: count });
  await settle();
  await settle();
}

/** Types into a field and presses Enter, or chooses an option. */
async function enter(label: string, value: string): Promise<void> {
  fill(label, value);
  fireEvent.keyDown(field(label), { key: "Enter" });
  await settle();
  await settle();
}

/** Types into a field and goes on to something else, without a look at what comes of it. */
function leave(label: string, value: string, next: Element | null = null): void {
  fill(label, value);
  fireEvent.blur(field(label), { relatedTarget: next });
}

/** The setup and what is open in it have a name each. */
async function rename(input: HTMLElement, name: string): Promise<void> {
  fireEvent.change(input, { target: { value: name } });
  fireEvent.blur(input);
  await settle();
}

const field = (label: string) => screen.getByLabelText<HTMLInputElement>(label);
const itemOpen = (name: string) => within(screen.getByRole("group", { name }));
const fieldsOf = (item: string) =>
  [...screen.getByRole("group", { name: item }).querySelectorAll("label")].map(({ textContent }) => textContent);
const says = (words: string | RegExp) => screen.queryByText(words) !== null;
/** The reason that stands beside a field. */
const reasonAt = (label: string) => {
  const ids = field(label).getAttribute("aria-describedby")?.split(" ") ?? [];
  return ids.map((id) => document.getElementById(id)?.textContent).join(" ");
};
const rows = (list: string) =>
  within(screen.getByRole("list", { name: list }))
    .queryAllByRole("listitem")
    .map((row) => row.querySelector(".sm-item")?.textContent?.replaceAll("\u00a0", " "));

const measurement = (content: Partial<Measurement> = {}): Measurement => ({
  name: "Highest voltage at LED",
  of: { voltage: { plus: { net: "LED" }, minus: null } },
  value: { type: "highest" },
  during: null,
  at_least: null,
  at_most: null,
  ...content,
});

const SUPPLY = testSetup().sources[0]!;
const SINE = { type: "sine" as const, offset: 0, amplitude: 1, frequency: 1000 };
const signal = (part: Partial<typeof SINE> = {}): Source => ({ ...SUPPLY, gives: { voltage: { ...SINE, ...part } } });
const sources = (...names: string[]): Source[] => names.map((name) => ({ ...SUPPLY, name }));

/** Somebody else puts another test setup in the place of the first. */
const replaceAs = (fake: FakeBackend, actor: "agent" | "user", content: Partial<TestSetup>) =>
  changeAs(fake, actor, [
    {
      type: "edit_circuit",
      circuit: ITEMS.circuit,
      edits: [{ type: "set_test_setup", test_setup: savedSetup({ setup: testSetup(content) }) }],
    },
  ]);

describe("a test setup made by mouse", () => {
  it("T-SIMUI-06: begins empty and gets a call for each finished entry", async () => {
    const fake = await open();
    const asked = lookAt(fake);
    expect(says(/has no test setup yet/)).toBe(true);
    await submit("New test setup");
    await settle();
    expect(saved(fake)).toMatchObject({ name: "Test setup 1", shown: [] });
    expect(setupIn(fake)).toEqual(testSetup({ sources: [], calculation: { type: "at_rest" } }));
    expect(asked()).toEqual(["Add test setup"]);

    await submit("Pick 0 V in the schematic");
    await point({ net: "GND" });
    expect([setupIn(fake).zero, field("0 V").value, asked()]).toEqual(["GND", "GND", ["Change 0 V"]]);

    press("Add source");
    expect(says("Click a net or a pin in the schematic.")).toBe(true);
    await point({ net: "LED" });
    const source: Source = {
      name: "Source 1",
      plus: { net: "LED" },
      minus: null,
      gives: { voltage: { type: "constant", value: 5 } },
      inner_resistance: null,
    };
    expect([setupIn(fake).sources, asked()]).toEqual([[source], ["Add source"]]);
    expect(rows("Sources")).toEqual(["Source 15 V at LED"]);
    await enter("Voltage", "3V3");
    await enter("Inner resistance", "100m");
    expect(setupIn(fake).sources).toEqual([
      { ...source, gives: { voltage: { type: "constant", value: 3.3 } }, inner_resistance: 0.1 },
    ]);
    expect(asked()).toEqual(["Change source", "Change source"]);

    await enter("Calculate", "Over time");
    await enter("Duration", "5 ms");
    await enter("Begin", "Everything at 0 V");
    const calculation = { type: "over_time", duration: 0.005, start: "from_zero", largest_step: null };
    expect([setupIn(fake).calculation, asked()]).toEqual([calculation, Array(3).fill("Change calculation")]);

    press("Add measurement");
    await point({ net: "LED" });
    await enter("At most", "3.4 V");
    expect(setupIn(fake).measurements).toEqual([measurement({ at_most: 3.4 })]);
    expect(rows("Measurements")).toEqual(["Highest voltage at LEDAt most 3.4 V"]);
    expect(asked()).toEqual(["Add measurement", "Change measurement"]);
    expect(fake.applied).toHaveLength(10);
  });

  it("T-SIMUI-06: is copied from another one, renamed and deleted", async () => {
    const fake = await open(savedSetup(), savedSetup({ id: OTHER_SETUP, name: "Other" }));
    const choose = async (item: string) => {
      press(/^Test setup /);
      fireEvent.click(screen.getByRole("menuitem", { name: item }));
      await settle();
      await settle();
    };
    press(/^supply/);
    await choose("Copy this one");
    const copy = setupsIn(fake)[2]!;
    expect(copy).toEqual({ ...savedSetup(), id: copy.id, name: "Step 2" });
    expect(field("Name").value).toBe("Step 2");
    await enter("Name", "Slow step");
    expect(setupsIn(fake).map(({ name }) => name)).toEqual(["Step", "Other", "Slow step"]);
    await clickTrash();
    expect(setupsIn(fake).map(({ name }) => name)).toEqual(["Step", "Other"]);
    expect(field("Name").value).toBe("Step");
    await choose("New test setup");
    expect([setupsIn(fake).length, field("Name").value]).toEqual([3, "Test setup 1"]);
  });

  it("T-SIMUI-06: sends nothing when an entry stays as it was", async () => {
    const fake = await open(savedSetup());
    press(/^supply/);
    await enter("Voltage", "5.0 V");
    await enter("Plus", "led");
    await enter("Plus", "LED");
    fireEvent.blur(field("Duration"));
    await submit("Pick Plus in the schematic");
    await point({ net: "LED" });
    expect(fake.applied.map(({ label }) => label)).toEqual(["Change source", "Change source"]);
    expect(setupIn(fake)).toEqual(testSetup());
  });

  it("T-SIMUI-15: is deleted without a question, and undo brings it back", async () => {
    const fake = await open(savedSetup());
    const asked = lookAt(fake);
    await clickTrash();
    expect([setupsIn(fake), asked()]).toEqual([[], ["Delete test setup"]]);
    expect(says(/has no test setup yet/)).toBe(true);
    await act(undo);
    expect(setupsIn(fake)).toEqual([savedSetup()]);
    expect(field("Name").value).toBe("Step");
  });

  it("T-SIMUI-15: goes alone at a double click, although the next one is shown by then", async () => {
    const fake = await open(savedSetup(), savedSetup({ id: OTHER_SETUP, name: "Other" }));
    await clickTrash(1);
    expect(field("Name").value).toBe("Other");
    await clickTrash(2);
    expect(setupsIn(fake).map(({ name }) => name)).toEqual(["Other"]);
  });

  it("T-SIMUI-15: stays when the app refuses, which says why", async () => {
    const fake = await open(savedSetup());
    fake.refuse("change_apply", { code: "INVALID_ARGS", message: "The app does not want it." });
    await clickTrash();
    expect(screen.getByRole("alert").textContent).toBe("The app does not want it.");
    expect(setupsIn(fake)).toHaveLength(1);
  });
});

describe("a net or a pin for the test setup", () => {
  it("T-SIMUI-06: is typed, or stands for a net that nobody has named", async () => {
    const fake = await open(savedSetup());
    press(/^supply/);
    await enter("Minus", "r1.2");
    expect(setupIn(fake).sources[0]?.minus).toEqual({ pin: "R1.2" });
    await enter("Minus", "");
    expect([setupIn(fake).sources[0]?.minus, field("Minus").placeholder]).toEqual([null, "0 V"]);
    fake.on("query_nets", ({ items }) =>
      (items as string[]).map((item) => (item === `pin:${ITEMS.r10}:2` ? "Net-(R10-Pad2)" : null)),
    );
    await submit("Pick Minus in the schematic");
    await point({ net: "Net-(R10-Pad2)" });
    expect(setupIn(fake).sources[0]?.minus).toEqual({ pin: "R10.2" });
  });

  it("T-SIMUI-06: must be a pin for a current, and becomes the net of the pin for 0 V", async () => {
    const fake = await open(savedSetup());
    press("Add recorded current");
    expect(says("Click a pin in the schematic.")).toBe(true);
    await point({ net: "LED" });
    expect(says("This is a net. A current flows into a pin.")).toBe(true);
    await point({ pin: "R1.1" });
    expect(setupIn(fake).currents).toEqual(["R1.1"]);
    expect(rows("Recorded currents")).toEqual(["Current into R1.1"]);
    press("Add recorded current");
    await enter("Into pin", "r1.1");
    expect(reasonAt("Into pin")).toContain("This current is recorded already.");
    fake.on("query_nets", ({ items }) => (items as string[]).map((item) => (item.endsWith(":1") ? "LED" : null)));
    await submit("Pick 0 V in the schematic");
    await point({ pin: "R1.2" });
    expect(says("Nothing is connected to this pin.")).toBe(true);
    await point({ pin: "R1.1" });
    expect(setupIn(fake).zero).toBe("LED");
  });

  it("T-SIMUI-06: is asked for until it is there, and only by one field", async () => {
    const fake = await open(savedSetup());
    const isAsking = (label: string) =>
      screen.getByRole("button", { name: `Pick ${label} in the schematic` }).getAttribute("aria-pressed");
    press(/^supply/);
    press("Pick Plus in the schematic");
    press("Pick Minus in the schematic");
    expect([isAsking("Plus"), isAsking("Minus"), isAsking("0 V")]).toEqual(["false", "true", "false"]);
    fireEvent.keyDown(screen.getByRole("button", { name: "Pick Minus in the schematic" }), { key: "Escape" });
    expect(isAsking("Minus")).toBe("false");
    await point({ net: "GND" });
    expect(fake.applied).toEqual([]);

    press("Add load");
    expect([document.activeElement === field("Plus"), isAsking("Plus")]).toEqual([true, "true"]);
    fireEvent.keyDown(field("Plus"), { key: "Escape" });
    expect(screen.queryByLabelText("Plus")).toBeNull();
    press("Add load");
    press("Change the test setup");
    await point({ net: "GND" });
    expect(fake.applied).toEqual([]);
  });

  it("T-SIMUI-06: is what was clicked, and not what was typed before", async () => {
    const fake = await open(savedSetup({ setup: testSetup({ sources: [] }) }));
    const picture = document.createElement("div");
    picture.className = "cv-pane";
    expect(isPicture(picture)).toBe(true);
    press("Add source");
    leave("Plus", "LE", picture);
    await settle();
    expect([fake.applied, field("Plus").value]).toEqual([[], "LE"]);
    await point({ net: "LED" });
    expect(setupIn(fake).sources.map(({ plus }) => plus)).toEqual([{ net: "LED" }]);
    press("Add source");
    leave("Plus", "GND", screen.getByRole("button", { name: "Run" }));
    await settle();
    await settle();
    expect(setupIn(fake).sources.map(({ plus }) => plus)).toEqual([{ net: "LED" }, { net: "GND" }]);
  });

  it("T-SIMUI-06: leaves the curves alone while a field asks for it", async () => {
    const fake = await open(savedSetup());
    fake.simulator.curves = { nets: { LED: () => 5, OUT: () => 2 }, currents: {} };
    await submit("Run");
    act(() => fake.simulator.finish());
    await settle();
    await settle();
    const listed = () => screen.queryAllByRole("button", { name: /^Take .* away$/ }).length;
    press("Add load");
    await point({ net: "OUT" });
    expect([setupIn(fake).loads.length, listed()]).toEqual([1, 0]);
    await point({ net: "OUT" });
    expect([setupIn(fake).loads.length, listed()]).toEqual([1, 1]);
  });
});

describe("the fields of a source and a load", () => {
  it("T-SIMUI-06: change with the shape of the signal", async () => {
    const fake = await open(savedSetup());
    const gives = () => setupIn(fake).sources[0]?.gives;
    press(/^supply/);
    const [ends, end] = [["Plus", "Minus", "Gives", "Shape"], ["Inner resistance", "Name"]];
    const shown = () => fieldsOf("supply");
    expect(shown()).toEqual([...ends, "Voltage", ...end]);
    await enter("Shape", "Sine");
    expect(shown()).toEqual([...ends, "Amplitude", "Middle", "Frequency", ...end]);
    await enter("Frequency", "50");
    expect(gives()).toEqual({ voltage: { type: "sine", offset: 0, amplitude: 5, frequency: 50 } });
    await enter("Shape", "Pulses");
    expect(shown()).toEqual([...ends, "Low", "High", "Delay", "Width", "Period", "Rise", "Fall", ...end]);
    await enter("Period", "");
    await enter("Width", "");
    await enter("Rise", "10 µs");
    const step = { low: 0, high: 5, delay: 0, rise: 0.00001, fall: null, width: null, period: null };
    expect(gives()).toEqual({ voltage: { type: "pulses", ...step } });
    await enter("Shape", "List of points");
    await enter("Points", "0 0\n2m 1");
    expect(gives()).toEqual({ voltage: { type: "points", points: [[0, 0], [0.002, 1]] } });
    await enter("Gives", "A current");
    expect(gives()).toEqual({ current: { type: "constant", value: 0.01 } });
    expect(shown()).toEqual([...ends, "Current", "Name"]);
  });

  it("T-SIMUI-06: are empty of what stood in others before the shape was changed", async () => {
    const fake = await open(savedSetup({ setup: testSetup({ sources: [signal()] }) }));
    press(/^supply/);
    leave("Amplitude", "much");
    leave("Frequency", "often");
    expect(reasonAt("Amplitude")).not.toBe("");
    await enter("Shape", "Pulses");
    expect(["Low", "High", "Delay"].map((label) => [field(label).value, reasonAt(label)])).toEqual([
      ["0 V", ""],
      ["1 V", ""],
      ["0 s", ""],
    ]);
    expect(setupIn(fake).sources[0]?.gives).toMatchObject({ voltage: { type: "pulses" } });
  });

  it("T-SIMUI-06: a load draws a current or is a resistance", async () => {
    const fake = await open(savedSetup());
    press("Add load");
    await enter("Plus", "LED");
    await enter("Minus", "GND");
    await enter("Current", "20m");
    const load = { name: "Load 1", plus: { net: "LED" }, minus: { net: "GND" }, draws: { current: 0.02 } };
    expect(setupIn(fake).loads).toEqual([load]);
    await enter("Acts as", "A resistance");
    await enter("Resistance", "470");
    await rename(itemOpen("Load 1").getByLabelText("Name"), "Lamp");
    expect(setupIn(fake).loads).toEqual([{ ...load, name: "Lamp", draws: { resistance: 470 } }]);
  });

  it("T-SIMUI-06: deletes the one that is open without opening the next", async () => {
    const loads = ["Lamp", "Motor"].map((name) => ({
      name,
      plus: { net: "LED" },
      minus: null,
      draws: { current: 0.01 },
    }));
    const fake = await open(savedSetup({ setup: testSetup({ loads }) }));
    press(/^Lamp/);
    await submit("Delete Lamp");
    await settle();
    expect([setupIn(fake).loads, rows("Loads")]).toEqual([[loads[1]], ["Motor10 mA at LED"]]);
    expect(screen.queryByRole("group")).toBeNull();
    press(/^supply/);
    await submit("Delete Motor");
    await settle();
    expect([setupIn(fake).loads, fieldsOf("supply").length]).toEqual([[], 7]);
  });

  it("T-SIMUI-06: whatever uses a source by its name follows when it is renamed", async () => {
    const setup = testSetup({
      calculation: { type: "over_frequency", from: 10, to: 1e5, points_per_decade: 20, input: "supply" },
      variation: { type: "sweep", of: { source: "supply" }, values: { list: [3, 5] } },
    });
    const fake = await open(savedSetup({ setup }));
    press(/^supply/);
    await rename(itemOpen("supply").getByLabelText("Name"), "battery");
    expect(setupIn(fake)).toMatchObject({
      sources: [{ name: "battery" }],
      calculation: { input: "battery" },
      variation: { of: { source: "battery" } },
    });
    await submit("Delete battery");
    expect(says("The calculation takes its signal from this source.")).toBe(true);
    expect(setupIn(fake).sources).toHaveLength(1);
  });
});

describe("the calculation and what is measured", () => {
  it("T-SIMUI-06: over frequency one of the sources gives the signal", async () => {
    const fake = await open(savedSetup({ setup: testSetup({ sources: [SUPPLY, { ...SUPPLY, name: "noise" }] }) }));
    await enter("Calculate", "Over frequency");
    await enter("From", "1 Hz");
    await enter("To", "100k");
    await enter("Points per decade", "50");
    await enter("Signal from", "noise");
    expect(setupIn(fake).calculation).toEqual({
      type: "over_frequency",
      from: 1,
      to: 1e5,
      points_per_decade: 50,
      input: "noise",
    });
    press("Add measurement");
    expect([...screen.getByLabelText<HTMLSelectElement>("Measure").options].map(({ text }) => text)).toEqual([
      "A voltage",
      "A current",
    ]);
    await point({ net: "LED" });
    await enter("Value", "Cutoff frequency");
    await enter("Towards", "Lower frequencies");
    await enter("At least", "20 Hz");
    expect(setupIn(fake).measurements).toEqual([
      measurement({
        name: "Cutoff frequency at LED",
        value: { type: "cutoff", towards: "lower_frequencies" },
        at_least: 20,
      }),
    ]);
  });

  it("T-SIMUI-08: does not send what cannot be over frequency, and says why", async () => {
    const power = measurement({ name: "Heat", of: { power: "R1" } });
    const fake = await open(savedSetup({ setup: testSetup({ sources: [], measurements: [power] }) }));
    await enter("Calculate", "Over frequency");
    expect(reasonAt("Calculate")).toBe("Add a source first. One has to give the signal.");
    press("Add source");
    await point({ net: "LED" });
    await enter("Calculate", "Over frequency");
    expect(reasonAt("Calculate")).toBe('Delete "Heat" first. Over frequency there is no power.');
    expect(setupIn(fake).calculation.type).toBe("over_time");
  });

  it("T-SIMUI-06: measures voltages, currents and the power of a component, also in a part of the time", async () => {
    const fake = await open(savedSetup());
    press("Add measurement");
    fill("Measure", "A power");
    await enter("Of", "R10");
    expect(setupIn(fake).measurements).toEqual([measurement({ name: "Highest power of R10", of: { power: "R10" } })]);
    await enter("Value", "Average");
    await enter("From", "2 ms");
    await enter("To", "8 ms");
    await enter("At most", "250 mW");
    const average = { name: "Average power of R10", of: { power: "R10" }, value: { type: "average" as const } };
    expect(setupIn(fake).measurements).toEqual([
      measurement({ ...average, during: { from: 0.002, to: 0.008 }, at_most: 0.25 }),
    ]);
    await enter("From", "");
    expect(setupIn(fake).measurements[0]?.during).toEqual({ from: 0, to: 0.008 });
    await enter("To", "");
    expect(setupIn(fake).measurements[0]?.during).toBeNull();
    await enter("From", "1 ms");
    await enter("Value", "Value at a time");
    expect(setupIn(fake).measurements[0]).toMatchObject({ value: { type: "at_time", time: 0.01 }, during: null });
    press("Add measurement");
    fill("Measure", "A current");
    await point({ pin: "R1.1" });
    await enter("Value", "Value at a time");
    await enter("Time", "5m");
    expect(screen.queryByLabelText("From")).toBeNull();
    expect(setupIn(fake).measurements[1]).toEqual(
      measurement({
        name: "Current into R1.1 after 5\u00a0ms",
        of: { current: "R1.1" },
        value: { type: "at_time", time: 0.005 },
      }),
    );
    await enter("Value", "Time to reach a value");
    await enter("Reaches", "2 mA");
    await enter("Into pin", "R1.2");
    expect(setupIn(fake).measurements[1]).toMatchObject({
      name: "Time until 2\u00a0mA into R1.2",
      value: { type: "reached", level: 0.002 },
    });
  });
});

describe("a test setup that is refused", () => {
  const refuse = (fake: FakeBackend, field: string, reason: string) =>
    fake.refuse("change_apply", {
      code: "SETUP_INVALID",
      message: `invalid value for edits[0].test_setup.${field}: ${reason}`,
      details: { field: `edits[0].test_setup.${field}` },
    });

  it("T-SIMUI-08: has the reason beside the field, which keeps what was typed", async () => {
    const fake = await open(savedSetup());
    press(/^supply/);
    refuse(fake, "setup.sources[0].gives.voltage.value", "is too large");
    await enter("Voltage", "5 GV");
    expect([field("Voltage").value, reasonAt("Voltage")]).toEqual(["5 GV", "Is too large."]);
    refuse(fake, "setup.sources[0].minus", "must be another place than plus");
    await enter("Plus", "GND");
    expect(reasonAt("Plus")).toContain("Minus: must be another place than plus.");
    refuse(fake, "name", "is used twice");
    const [name] = screen.getAllByLabelText("Name");
    if (name) await rename(name, "Other");
    expect(says("Is used twice.")).toBe(true);
    expect(setupIn(fake)).toEqual(testSetup());
  });

  it("T-SIMUI-08: names the measurement that does not fit a shorter time", async () => {
    const late = measurement({ name: "Late", value: { type: "at_time", time: 0.009 } });
    const fake = await open(savedSetup({ setup: testSetup({ measurements: [late] }) }));
    refuse(fake, "setup.measurements[0].value.time", "must lie within the simulated time");
    await enter("Duration", "5 ms");
    expect(reasonAt("Duration")).toBe("Late: must lie within the simulated time.");
  });

  it("T-SIMUI-08: is not sent without a place where one is needed", async () => {
    const current = measurement({ name: "Inrush", of: { current: "R1.1" } });
    const fake = await open(savedSetup({ setup: testSetup({ measurements: [current] }) }));
    press(/^supply/);
    await enter("Plus", "");
    expect(reasonAt("Plus")).toContain("Enter a net or a pin.");
    press(/^Inrush/);
    await enter("Into pin", "");
    expect(reasonAt("Into pin")).toContain("Enter a pin such as U1.3.");
    expect(fake.applied).toEqual([]);
  });

  it("T-SIMUI-08: keeps the question for a new one, with what was typed", async () => {
    const fake = await open(savedSetup());
    press("Add source");
    refuse(fake, "setup.sources[1].plus", "is no name");
    await enter("Plus", "%");
    expect([reasonAt("Plus"), rows("Sources")]).toEqual([expect.stringContaining("Is no name."), ["supply5 V at LED"]]);
  });

  it("T-SIMUI-08: says so beside the list or the setup when something cannot be deleted or added", async () => {
    const fake = await open(savedSetup());
    refuse(fake, "setup.variation.of.source", "must be the name of a source");
    await submit("Delete supply");
    expect(screen.getByRole("alert").textContent).toBe("Variation: must be the name of a source.");
    press(/^supply/);
    expect(screen.queryByRole("alert")).toBeNull();
    fake.refuse("change_apply", { code: "LIMIT_REACHED", message: "a circuit has at most 100 test setups" });
    press(/^Test setup /);
    fireEvent.click(screen.getByRole("menuitem", { name: "New test setup" }));
    await settle();
    expect(screen.getByRole("alert").textContent).toBe("A circuit has at most 100 test setups.");
    expect(field("Duration").value).toBe("10 ms");
  });

  it("T-SIMUI-08: is told above when the field is gone by then, until something else is entered", async () => {
    const others = [signal(), { ...SUPPLY, name: "other" }];
    const fake = await open(
      savedSetup({ setup: testSetup({ sources: others }) }),
      savedSetup({ id: OTHER_SETUP, name: "Next" }),
    );
    press(/^supply/);
    refuse(fake, "setup.sources[0].gives.voltage.frequency", "has to be more than 0");
    leave("Frequency", "-5 Hz");
    press(/^other/);
    await settle();
    await settle();
    const told = () => screen.queryAllByRole("alert").map(({ textContent }) => textContent);
    expect(told()).toEqual(["supply, Frequency: Has to be more than 0."]);
    press(/^Test setup /);
    fireEvent.click(screen.getByRole("menuitemcheckbox", { name: "Next" }));
    await settle();
    expect(told()).toEqual(["Step, supply, Frequency: Has to be more than 0."]);
    fake.off("change_apply");
    await enter("Duration", "20 ms");
    expect(told()).toEqual([]);
  });

  it("T-SIMUI-08: is told above when the reason has only just come to the field that is closed", async () => {
    const fake = await open(savedSetup());
    press(/^supply/);
    refuse(fake, "setup.sources[0].inner_resistance", "has to be more than 0");
    await enter("Inner resistance", "5 G");
    press(/^supply/);
    expect(screen.getByRole("alert").textContent).toBe("supply, Inner resistance: Has to be more than 0.");
  });

  it("T-SIMUI-08: names what the circuit lacks when it cannot be started, and keeps the last result", async () => {
    const fake = await open(savedSetup());
    fake.simulator.measurements = [{ name: "Peak", unit: "V", value: 5 }];
    await submit("Run");
    act(() => fake.simulator.finish());
    await settle();
    await settle();
    const field = "sources[0].plus";
    const message = `invalid value for ${field}: the circuit has no net LED`;
    fake.refuse("simulation_start", { code: "SETUP_INVALID", message, details: { field } });
    await submit("Run");
    expect(screen.getByRole("alert").textContent?.trim()).toBe("supply: the circuit has no net LED.");
    expect(screen.getByRole("table", { name: "Measurements" }).textContent).toContain("Peak");
  });
});

describe("a test setup that others change as well", () => {
  it("T-SIMUI-06: gets each correction as the one before has left it", async () => {
    const fake = await open(savedSetup());
    const goOn = holdBackChanges(fake);
    press(/^supply/);
    await enter("Voltage", "3 V");
    await enter("Inner resistance", "1");
    await goOn();
    await goOn();
    expect(setupIn(fake).sources).toEqual([
      { ...SUPPLY, gives: { voltage: { type: "constant", value: 3 } }, inner_resistance: 1 },
    ]);
  });

  it("T-SIMUI-06: loses nothing of what is entered while others wait", async () => {
    const setup = testSetup({ sources: [signal()], measurements: [measurement({ name: "Peak" })] });
    const fake = await open(savedSetup({ setup }));
    const goOn = holdBackChanges(fake);
    press(/^supply/);
    await enter("Amplitude", "2 V");
    await enter("Middle", "3 V");
    press(/^Peak/);
    await enter("From", "1 ms");
    await enter("To", "2 ms");
    await enter("Plus", "GND");
    await enter("Minus", "LED");
    for (let waiting = 6; waiting > 0; waiting -= 1) await goOn();
    expect(setupIn(fake)).toMatchObject({
      sources: [signal({ amplitude: 2, offset: 3 })],
      measurements: [
        { of: { voltage: { plus: { net: "GND" }, minus: { net: "LED" } } }, during: { from: 0.001, to: 0.002 } },
      ],
    });
  });

  it("T-SIMUI-06: keeps what an agent has changed while an entry waited for it", async () => {
    const fake = await open(savedSetup());
    const goOn = holdBackChanges(fake);
    press(/^supply/);
    await enter("Voltage", "3 V");
    await replaceAs(fake, "agent", { measurements: [measurement()] });
    await goOn();
    expect(setupIn(fake).sources).toEqual([SUPPLY]);
    await goOn();
    expect(setupIn(fake)).toMatchObject({
      sources: [{ gives: { voltage: { value: 3 } } }],
      measurements: [measurement()],
    });
  });

  it("T-SIMUI-06: loses only one item at a double click, also when the next one has moved up by then", async () => {
    const fake = await open(savedSetup({ setup: testSetup({ sources: sources("a", "b", "c") }) }));
    const button = screen.getByRole("button", { name: "Delete a" });
    fireEvent.click(button);
    fireEvent.click(button);
    for (let step = 0; step < 4; step += 1) await settle();
    fireEvent.click(screen.getByRole("button", { name: "Delete b" }), { detail: 2 });
    for (let step = 0; step < 4; step += 1) await settle();
    expect(setupIn(fake).sources.map(({ name }) => name)).toEqual(["b", "c"]);
    expect(fake.applied).toHaveLength(1);
  });

  it("T-SIMUI-06: gets only one item at a time", async () => {
    const fake = await open(savedSetup({ setup: testSetup({ sources: [] }) }));
    const goOn = holdBackChanges(fake);
    press("Add source");
    await enter("Plus", "LED");
    await enter("Plus", "GND");
    expect(reasonAt("Plus")).toContain("The source before is still being added.");
    await goOn();
    expect(setupIn(fake).sources.map(({ plus }) => plus)).toEqual([{ net: "LED" }]);
    expect(fieldsOf("Source 1")).toContain("Shape");
  });

  it("T-SIMUI-06: keeps an item open with what is typed, whatever happens to others or to its name", async () => {
    const [a, b, c] = sources("a", "b", "c") as [Source, Source, Source];
    const fake = await open(savedSetup({ setup: testSetup({ sources: [a, b, c] }) }));
    press(/^b/);
    fill("Voltage", "12 V");
    await replaceAs(fake, "agent", { sources: [b, c] });
    expect([fieldsOf("b").length, field("Voltage").value]).toEqual([7, "12 V"]);
    await replaceAs(fake, "agent", { sources: [{ ...b, name: "battery" }, c] });
    expect([fieldsOf("battery").length, field("Voltage").value]).toEqual([7, "12 V"]);
    fireEvent.blur(field("Voltage"));
    await settle();
    await settle();
    const twelve = { voltage: { type: "constant", value: 12 } };
    expect(setupIn(fake).sources).toEqual([{ ...b, name: "battery", gives: twelve }, c]);
    await replaceAs(fake, "agent", { sources: [c] });
    expect(screen.queryByRole("group")).toBeNull();
  });

  it("T-SIMUI-06: is copied with the entries that were still waiting", async () => {
    const fake = await open(savedSetup());
    const goOn = holdBackChanges(fake);
    await enter("Duration", "20 ms");
    press(/^Test setup /);
    fireEvent.click(screen.getByRole("menuitem", { name: "Copy this one" }));
    await goOn();
    await goOn();
    const durations = setupsIn(fake).map(({ setup }) => "duration" in setup.calculation && setup.calculation.duration);
    expect(durations).toEqual([0.02, 0.02]);
  });

  it("T-SIMUI-06: keeps what an agent has added in the meantime", async () => {
    const fake = await open(savedSetup());
    fill("Duration", "20 ms");
    const load = { name: "Motor", plus: { net: "LED" }, minus: null, draws: { current: 1 } };
    await replaceAs(fake, "agent", { loads: [load] });
    expect([rows("Loads"), field("Duration").value]).toEqual([["Motor1 A at LED"], "20 ms"]);
    await enter("Duration", "20 ms");
    expect(setupIn(fake)).toMatchObject({ loads: [load], calculation: { duration: 0.02 } });
  });

  it("T-SIMUI-06: closes what an undo takes away", async () => {
    const fake = await open(savedSetup());
    press("Add load");
    await point({ net: "LED" });
    expect(fieldsOf("Load 1")).toContain("Acts as");
    await act(async () => void (await undo()));
    await settle();
    expect([setupIn(fake).loads, screen.queryByLabelText("Acts as")]).toEqual([[], null]);
    await enter("Duration", "1 ms");
    expect(setupIn(fake).calculation).toMatchObject({ duration: 0.001 });
  });
});
