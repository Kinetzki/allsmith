import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { noteAt, reasons } from "../../../../test/support/details";
import { ITEMS } from "../../../../test/support/electronics";
import { fill, holdBack, press, submit, tick } from "../../../../test/support/form";
import { settle } from "../../../../test/support/open";
import {
  AS_LED,
  canUse,
  chooseSimulation,
  choicesOf,
  D1,
  D2,
  dialogs,
  given,
  isModel,
  openPart,
  RED,
  shownSimulation,
  simulationOf,
  use,
} from "../../../../test/support/simulationModels";

const TITLE = "Values of a data sheet";

async function askForValues(part = D2) {
  const opened = await openPart(part);
  await chooseSimulation(`${TITLE}…`);
  expect(dialogs()).toEqual([TITLE]);
  return opened;
}

const inputs = () =>
  [...document.querySelectorAll<HTMLInputElement>("dialog input[type=text]")].map((input) => [
    input.labels?.[0]?.textContent,
    input.value.replaceAll("\u00a0", " ") || input.placeholder.replaceAll("\u00a0", " "),
  ]);

const refusedAt = (field: string, reason: string) => ({
  code: "INVALID_ARGS" as const,
  message: `commands.0.simulation_model.behavior.${field}: ${reason}`,
  details: { field: `commands.0.simulation_model.behavior.${field}` },
});

describe("T-CIRCUITUI-10: a simulation model from the values of a data sheet", () => {
  it("asks for what the app needs to know of this kind of part, and gives nothing out as known", async () => {
    await askForValues();
    const kinds = choicesOf(screen.getByLabelText("Kind of part")).map(([, name]) => name);
    expect(kinds).toHaveLength(14);
    expect(kinds.slice(0, 6)).toEqual(["Choose…", "Diode", "Zener diode", "LED", "Bipolar transistor", "MOSFET"]);
    expect([inputs(), canUse("D2")]).toEqual([[], false]);
    fill("Kind of part", "Diode");
    expect(inputs()).toEqual([
      ["Forward voltage", "For example 720 mV"],
      ["Forward current", "For example 10 mA"],
      ["Breakdown voltage", "Optional, for example 100 V"],
      ["Capacitance", "Optional, for example 4 pF"],
    ]);
    expect(noteAt("Forward current")).toBe("With which the forward voltage was measured.");
  });

  it("is given to the component as soon as everything is there that has to be", async () => {
    const { fake } = await askForValues();
    fill("Kind of part", "Diode");
    fill("Forward voltage", "0.7");
    expect(canUse("D2")).toBe(false);
    fill("Forward current", "20m");
    expect(canUse("D2")).toBe(true);
    await use("D2");
    const known = { forward_voltage: 0.7, forward_current: 0.02 };
    const values = { kind: "diode", ...known, breakdown_voltage: null, capacitance: null };
    expect(given(fake)).toEqual([
      {
        circuit: ITEMS.circuit,
        components: [D2],
        andAlike: false,
        source: { type: "data_sheet", name: null, values },
        pins: null,
      },
    ]);
    expect(dialogs()).toEqual([]);
    expect(shownSimulation()).toEqual(["red", "From the values of a data sheet."]);
  });

  it("does not take an optional number that nobody can read for one that is not known", async () => {
    const { fake } = await askForValues();
    fill("Kind of part", "Diode");
    fill("Forward voltage", "0.7");
    fill("Forward current", "20m");
    fill("Breakdown voltage", "100 x");
    expect(canUse("D2")).toBe(false);
    fill("Breakdown voltage", "");
    expect(canUse("D2")).toBe(true);
    fill("Breakdown voltage", "100");
    await use("D2");
    expect(given(fake)[0]?.source).toMatchObject({ values: { breakdown_voltage: 100 } });
  });

  it("goes on with Enter, but not before everything is there", async () => {
    const { fake } = await askForValues();
    fill("Kind of part", "LED");
    fill("Forward voltage", "2.1");
    press("Use for D2");
    expect(given(fake)).toEqual([]);
    fill("Forward current", "10 mA");
    const form = document.querySelector("dialog form");
    if (form) fireEvent.submit(form);
    await settle();
    expect(given(fake)).toHaveLength(1);
  });

  it("begins words and switches with what is usual", async () => {
    const { fake } = await askForValues(D1);
    fill("Kind of part", "Switch");
    expect(screen.getByLabelText<HTMLInputElement>("Closed").checked).toBe(true);
    expect(screen.getByText("It stays like this during a simulation.")).toBeDefined();
    tick("Closed");
    fill("Resistance", "50 mΩ");
    await use("D1");
    expect(given(fake)[0]?.source).toMatchObject({ values: { kind: "switch", is_closed: false, resistance: 0.05 } });
  });

  it("offers words by names that people use", async () => {
    await askForValues();
    fill("Kind of part", "Bipolar transistor");
    expect(choicesOf(screen.getByLabelText("Polarity"))).toEqual([["", "NPN"], ["", "PNP"]]);
    fill("Polarity", "PNP");
    fill("Kind of part", "Comparator");
    expect(choicesOf(screen.getByLabelText("Output"))).toEqual([["", "Open collector"], ["", "Push-pull"]]);
  });

  it("says of a MOSFET what the model leaves out, always and without some of the values", async () => {
    await askForValues();
    fill("Kind of part", "MOSFET");
    expect(noteAt("Kind of part")).toBe(
      "Its diode stores no charge, there is no capacitance between drain and source, and the resistance inside its " +
        "gate (Rg) is missing. So how far a fast edge at its drain lifts its gate is a rough estimate even with the " +
        "gate-drain charge: mostly too much, by up to three times, but too little where Rg is not small beside the " +
        "resistor at the gate.",
    );
    expect(inputs().slice(-3)).toEqual([
      ["Input capacitance", "Optional, for example 630 pF"],
      ["Gate-drain charge", "Optional, for example 1.8 nC"],
      ["Drain voltage", "Optional, for example 15 V"],
    ]);
    expect(noteAt("Gate-drain charge")).toContain("Without it, the transistor switches too fast");
    fill("Kind of part", "LED");
    expect(noteAt("Kind of part")).toBeNull();
  });

  it("keeps what two kinds of parts have in common", async () => {
    await askForValues();
    fill("Kind of part", "Diode");
    fill("Forward voltage", "2.1");
    fill("Kind of part", "LED");
    expect(inputs()).toEqual([["Forward voltage", "2.1 V"], ["Forward current", "For example 20 mA"]]);
  });

  it.each([
    ["at its field", refusedAt("forward_voltage", "must be above 0"), "Must be above 0."],
    [
      "at its field, with the other field called as it is in the form",
      refusedAt("forward_voltage", "must go with forward_current"),
      "Must go with forward current.",
    ],
    [
      "below the fields when it is about none of them",
      { code: "INTERNAL" as const, message: "the app is confused" },
      undefined,
    ],
  ])("says %s why it was refused, and keeps what was typed", async (_, refusal, note) => {
    const { fake } = await askForValues();
    fake.refuse("simulation_give_model", refusal);
    fill("Kind of part", "LED");
    fill("Forward voltage", "-1");
    fill("Forward current", "10 mA");
    await use("D2");
    expect(noteAt("Forward voltage") ?? undefined).toBe(note);
    expect(reasons()).toEqual([note ?? "The app is confused."]);
    expect(inputs()).toEqual([["Forward voltage", "-1"], ["Forward current", "10 mA"]]);
    fake.off("simulation_give_model");
    fill("Forward voltage", "1");
    await use("D2");
    expect(dialogs()).toEqual([]);
  });

  it("is sent only once, however often somebody clicks", async () => {
    const { fake } = await askForValues();
    const answer = holdBack(fake, "simulation_give_model", () => null);
    fill("Kind of part", "Fuse");
    fill("Resistance", "0.1");
    press("Use for D2");
    press("Use for D2");
    await answer();
    expect(given(fake)).toHaveLength(1);
  });

  it("changes nothing when it is cancelled", async () => {
    const { fake } = await askForValues();
    fill("Kind of part", "LED");
    await submit("Cancel");
    expect([dialogs(), given(fake), shownSimulation()[0]]).toEqual([[], [], "No simulation model"]);
  });
});

describe("T-CIRCUITUI-10: the values of a simulation model", () => {
  it("are changed with one click, and keep its name and its pins", async () => {
    const { fake } = await openPart(D1);
    await submit("Change values…");
    await settle();
    expect(screen.getByLabelText<HTMLSelectElement>("Kind of part").selectedOptions[0]?.text).toBe("LED");
    expect(inputs()).toEqual([["Forward voltage", "1.8 V"], ["Forward current", "10 mA"]]);
    fill("Forward voltage", "1.9 V");
    await use("D1");
    const values = { kind: "led", forward_voltage: 1.9, forward_current: 0.01 };
    expect(given(fake)).toMatchObject([
      { components: [D1], source: { type: "data_sheet", name: "Red LED", values }, pins: [AS_LED] },
    ]);
    expect(simulationOf(fake, D1)).not.toEqual(isModel(RED, AS_LED));
  });

  it("leave a pin open that was open before", async () => {
    const { fake } = await openPart(D1, (_, part) => void (part.simulation = isModel(RED, { A: "2" })));
    await submit("Change values…");
    await settle();
    await use("D1");
    expect(given(fake)[0]?.pins).toEqual([{ A: "2", K: null }]);
  });

  it("say nothing of the pins once it is another kind of part", async () => {
    const { fake } = await openPart(D1);
    await submit("Change values…");
    await settle();
    fill("Kind of part", "Zener diode");
    fill("Zener voltage", "5.1 V");
    fill("Zener current", "5 mA");
    await use("D1");
    expect(given(fake)).toMatchObject([{ source: { name: "Red LED" }, pins: null }]);
  });

  it("can only be changed when there are some", async () => {
    await openPart(D2);
    expect(screen.queryByRole("button", { name: "Change values…" })).toBeNull();
    await chooseSimulation("Green LED");
    expect(screen.queryByRole("button", { name: "Change values…" })).toBeNull();
  });
});
