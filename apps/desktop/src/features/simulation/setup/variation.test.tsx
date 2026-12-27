import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { CIRCUIT, ITEMS } from "../../../../test/support/electronics";
import { openElectronics } from "../../../../test/support/flat";
import { fill, holdBackChanges, submit } from "../../../../test/support/form";
import { settle } from "../../../../test/support/open";
import { savedSetup, testSetup, withSetups } from "../../../../test/support/simulation";
import type { FakeBackend } from "../../../dev/fakeBackend";
import type { Series, SimulatedPart, TestSetup, Variation } from "../../../shared/contract";
import { circuitOf } from "../../../shared/model/lookup";
import { useProject } from "../../../shared/state/session";
import { openDocument } from "../../../shared/state/workspace";
import { SimulationPanel } from "../SimulationPanel";
import { listAsText, listFrom, seriesAs, sweepables, sweepOf } from "./variation";

const show = { toComponent: vi.fn(), toNet: vi.fn() };

function Panel() {
  const circuit = circuitOf(useProject(), CIRCUIT);
  return circuit ? <SimulationPanel circuit={circuit} show={show} onExport={vi.fn()} /> : null;
}

const R1: SimulatedPart = { component: ITEMS.r1, reference: "R1", role: "value", value: 10_000, unit: "Ω" };
const R10: SimulatedPart = { component: ITEMS.r10, reference: "R10", role: "value", value: 0, unit: "Ω" };
const C2: SimulatedPart = { component: ITEMS.r2, reference: "C2", role: "value", value: 1e-7, unit: "F" };
const U1: SimulatedPart = { component: ITEMS.u1, reference: "U1", role: "left_out", reason: "no_model" };

/** The form of a test setup with this variation. */
async function open(content: Partial<TestSetup> = {}, parts = [U1, R10, R1, C2]): Promise<FakeBackend> {
  const fake = await openElectronics(withSetups(savedSetup({ setup: testSetup(content) })));
  fake.on("simulation_parts", () => parts);
  openDocument(CIRCUIT);
  render(<Panel />);
  await settle();
  await submit("Change the test setup");
  return fake;
}

const setupIn = (fake: FakeBackend): TestSetup =>
  fake.project.circuits.find(({ id }) => id === ITEMS.circuit)!.test_setups[0]!.setup;
const variationIn = (fake: FakeBackend): Variation | null => setupIn(fake).variation;

const plain = (text: string | null | undefined) => (text ?? "").replaceAll("\u00a0", " ");
const field = (label: string) => screen.getByLabelText<HTMLInputElement>(label);
const optionsOf = (label: string) =>
  [...screen.getByLabelText<HTMLSelectElement>(label).options].map(({ text }) => plain(text));
const reasonAt = (label: string) => {
  const ids = field(label).getAttribute("aria-describedby")?.split(" ") ?? [];
  return ids.map((id) => document.getElementById(id)?.textContent).join(" ");
};

async function enter(label: string, value: string): Promise<void> {
  fill(label, value);
  fireEvent.keyDown(field(label), { key: "Enter" });
  await settle();
  await settle();
}

const refuse = (fake: FakeBackend, path: string, reason: string) =>
  fake.refuse("change_apply", {
    code: "INVALID_ARGS",
    message: `invalid value for ${path}: ${reason}`,
    details: { field: path, reason },
  });

const sweep = (of: Extract<Variation, { type: "sweep" }>["of"], values: Series): Variation => ({
  type: "sweep",
  of,
  values,
});
const EXTREMES: Variation = {
  type: "tolerances",
  way: { type: "extremes" },
  of: { resistors: null, capacitors: null, inductors: null, sources: null },
};

describe("one value that varies", () => {
  it("T-SIMUI-10: begins with a source, and offers everything that has a value", async () => {
    const fake = await open();
    expect(field("Vary").value).toBe("nothing");
    await enter("Vary", "One value");
    expect(variationIn(fake)).toEqual(sweep({ source: "supply" }, { range: { from: 4, to: 6, count: 5 } }));
    expect(optionsOf("Value of")).toEqual(["supply, 5 V", "C2, 100 nF", "R1, 10 kΩ", "R10, 0 Ω"]);
    await enter("Value of", "R1, 10\u00a0kΩ");
    expect(variationIn(fake)).toEqual(sweep({ component: "R1" }, { range: { from: 8000, to: 12_000, count: 5 } }));
    expect(["First", "Last", "How many"].map((label) => plain(field(label).value))).toEqual(["8 kΩ", "12 kΩ", "5"]);
    expect(new Set(fake.applied.map(({ label }) => label))).toEqual(new Set(["Change variation"]));
  });

  it("T-SIMUI-10: goes evenly from one to another, or through a list", async () => {
    const fake = await open({ variation: sweep({ component: "R1" }, { range: { from: 1000, to: 3000, count: 3 } }) });
    await enter("First", "2k");
    await enter("Last", "10k");
    await enter("How many", "5");
    expect(variationIn(fake)).toEqual(sweep({ component: "R1" }, { range: { from: 2000, to: 10_000, count: 5 } }));
    await enter("Values", "A list");
    expect(variationIn(fake)).toEqual(sweep({ component: "R1" }, { list: [2000, 4000, 6000, 8000, 10_000] }));
    expect(field("List").value).toBe("2 kΩ, 4 kΩ, 6 kΩ, 8 kΩ, 10 kΩ");
    fill("List", "1k, 4k7\n22000; 0.1M");
    fireEvent.blur(field("List"));
    await settle();
    expect(variationIn(fake)).toEqual(sweep({ component: "R1" }, { list: [1000, 4700, 22_000, 100_000] }));
    await enter("Values", "Evenly from one to another");
    expect(variationIn(fake)).toEqual(sweep({ component: "R1" }, { range: { from: 1000, to: 100_000, count: 4 } }));
  });

  it("keeps a list that cannot be read, with the reason", async () => {
    const fake = await open({ variation: sweep({ component: "R1" }, { list: [1000] }) });
    fill("List", "1k, many");
    fireEvent.blur(field("List"));
    await settle();
    expect(reasonAt("List")).toContain('"many": ');
    expect([fake.applied, field("List").value]).toEqual([[], "1k, many"]);
  });

  it("changes both ends when they are entered one right after the other", async () => {
    const fake = await open({ variation: sweep({ component: "R1" }, { range: { from: 1000, to: 3000, count: 3 } }) });
    const letThrough = holdBackChanges(fake);
    fill("First", "2k");
    fireEvent.blur(field("First"));
    fill("Last", "9k");
    fireEvent.blur(field("Last"));
    await letThrough();
    await letThrough();
    expect(variationIn(fake)).toEqual(sweep({ component: "R1" }, { range: { from: 2000, to: 9000, count: 3 } }));
  });

  it("says so when a part has no value any more, and lets another be chosen", async () => {
    const fake = await open({ variation: sweep({ component: "R7" }, { list: [1] }) });
    expect(optionsOf("Value of")[0]).toBe("R7: has no value that can vary");
    expect(screen.queryByLabelText("Values")).toBeNull();
    await enter("Value of", "supply, 5\u00a0V");
    expect(variationIn(fake)).toEqual(sweep({ source: "supply" }, { range: { from: 4, to: 6, count: 5 } }));
  });

  it("needs something that has a value", async () => {
    const fake = await open({ sources: [] }, [U1]);
    await enter("Vary", "One value");
    expect(reasonAt("Vary")).toContain("Nothing here has a value that can vary.");
    expect([fake.applied, field("Vary").value]).toEqual([[], "nothing"]);
  });

  it("keeps the source whose value it changes", async () => {
    const fake = await open({ variation: sweep({ source: "supply" }, { list: [4, 5] }) });
    await submit("Delete supply");
    expect(screen.getByRole("alert").textContent).toBe("The variation changes the value of this source.");
    expect([setupIn(fake).sources.length, fake.applied]).toEqual([1, []]);
  });

  it("T-SIMUI-08: shows why the app refuses it, at its field or beside another", async () => {
    const fake = await open({ variation: sweep({ component: "R1" }, { range: { from: 1000, to: 3000, count: 3 } }) });
    refuse(fake, "setup.variation.values.range.count", "must be from 1 to 50 values");
    await enter("How many", "51");
    expect(reasonAt("How many")).toContain("Must be from 1 to 50 values.");
    fake.refuse("simulation_start", {
      code: "SETUP_INVALID",
      message: "invalid value for variation.values: must be above 0",
      details: { field: "variation.values", reason: "must be above 0" },
    });
    await submit("Run");
    const alerts = screen.getAllByRole("alert").map(({ textContent }) => textContent?.trim());
    expect(alerts).toContain("Variation: must be above 0.");
  });
});

describe("temperatures and tolerances", () => {
  it("T-SIMUI-10: begins with cold, room and heat", async () => {
    const fake = await open();
    await enter("Vary", "Temperature");
    expect(variationIn(fake)).toEqual({ type: "temperatures", values: { list: [-40, 25, 85] } });
    expect(field("List").value).toBe("-40 °C, 25 °C, 85 °C");
    fill("List", "0, 50, 100");
    fireEvent.blur(field("List"));
    await settle();
    expect(variationIn(fake)).toEqual({ type: "temperatures", values: { list: [0, 50, 100] } });
    await enter("Vary", "Nothing");
    expect(variationIn(fake)).toBeNull();
  });

  it("T-SIMUI-11: makes up no tolerance of its own, and takes those of the user", async () => {
    const fake = await open();
    await enter("Vary", "All within tolerances");
    expect(variationIn(fake)).toEqual(EXTREMES);
    expect(field("Resistors").placeholder).toBe("As drawn");
    await enter("Resistors", "5%");
    await enter("Capacitors", "20");
    const of = { resistors: 5, capacitors: 20, inductors: null, sources: null };
    expect(variationIn(fake)).toEqual({ ...EXTREMES, of });
    await enter("Resistors", "");
    expect(variationIn(fake)).toEqual({ ...EXTREMES, of: { ...of, resistors: null } });
  });

  it("T-SIMUI-11: tries extremes only with a measurement, and random values by number", async () => {
    const fake = await open({ variation: EXTREMES });
    expect(reasonAt("Way")).toContain("This needs a measurement");
    await enter("Way", "Random");
    expect(variationIn(fake)).toMatchObject({ way: { type: "random", runs: 100, starting_number: 0 } });
    await enter("Runs", "500");
    await enter("Starting number", "7");
    expect(variationIn(fake)).toMatchObject({ way: { type: "random", runs: 500, starting_number: 7 } });
    await enter("Way", "Extremes");
    expect(variationIn(fake)).toEqual(EXTREMES);
  });
});

describe("the values of a sweep", () => {
  const constant = testSetup();

  it("are those of constant sources and of parts, near what is drawn", () => {
    const gives = { current: { type: "points" as const, points: [] } };
    const clock = { ...constant.sources[0]!, name: "clock", gives };
    const all = sweepables({ ...constant, sources: [clock, ...constant.sources] }, [U1, R10, C2]);
    expect(all.map(({ name, unit }) => [name, unit])).toEqual([["supply", "V"], ["C2", "F"], ["R10", "Ω"]]);
    expect(all.map((one) => sweepOf(one).values)).toEqual([
      { range: { from: 4, to: 6, count: 5 } },
      { range: { from: 8e-8, to: 1.2e-7, count: 5 } },
      { range: { from: 0, to: 1, count: 5 } },
    ]);
  });

  it("stay the same in the other form, as far as it can say them", () => {
    expect(seriesAs("list", { range: { from: 0, to: 0.3, count: 4 } })).toEqual({ list: [0, 0.1, 0.2, 0.3] });
    expect(seriesAs("list", { range: { from: 5, to: 1, count: 3 } })).toEqual({ list: [5, 3, 1] });
    expect(seriesAs("range", { list: [3, 1, 7] })).toEqual({ range: { from: 1, to: 7, count: 3 } });
    expect(seriesAs("range", { list: [10] })).toEqual({ range: { from: 8, to: 12, count: 5 } });
    const list = { list: [1] };
    expect(seriesAs("list", list)).toBe(list);
  });

  it("are read one by one, and never guessed", () => {
    expect(listFrom("1k, 2k2,4k7 ;\n10k", "Ω")).toEqual([1000, 2200, 4700, 10_000]);
    expect(listFrom("1.5,2", "Ω")).toEqual([1.5, 2]);
    for (const text of ["4,7k, 10k", "10k, 4,7k", "-4,7"]) {
      expect(listFrom(text, "V")).toBe('Put a space after the comma in "4,7", or a point if it is a single number.');
    }
    expect(listFrom("1 000", "Ω")).toMatch(/^"1 000": /);
    expect(listFrom(" , ", "Ω")).toBe("Enter at least one value.");
    expect(listFrom(listAsText([0.1, -40, 1e-7], "V"), "V")).toEqual([0.1, -40, 1e-7]);
  });
});
