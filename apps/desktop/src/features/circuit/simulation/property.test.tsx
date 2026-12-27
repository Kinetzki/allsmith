import { act, screen } from "@testing-library/react";
import { describe, expect, it, onTestFinished, vi } from "vitest";

import { enter, reasons } from "../../../../test/support/details";
import { sentEdits } from "../../../../test/support/drawing";
import { CIRCUIT, ITEMS } from "../../../../test/support/electronics";
import { click } from "../../../../test/support/flat";
import { holdBack, submit } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import {
  AMP,
  AS_LED,
  chooseSimulation,
  choicesOf,
  D1,
  D2,
  D3,
  dialogs,
  given,
  GREEN,
  isModel,
  J1,
  LM358,
  openPart,
  RED,
  shownSimulation,
  simulationOf,
} from "../../../../test/support/simulationModels";
import type { AddedParts, CircuitEdit, Component, Project } from "../../../shared/contract";
import { onAddedToLibrary } from "../../../shared/state/ownLibrary";
import { undo } from "../../../shared/state/session";

const LEFT_OUT = { type: "left_out" } as const;
const GIVES_NOTHING = "Simulations go without it.";
const UNREADABLE = "Its value cannot be read, so simulations go without it. Write it such as 4k7, 100n or 10uF/25V.";

const setSimulation = (components: string[], simulation: Component["simulation"]): CircuitEdit[] => [
  { type: "set_simulation", components, simulation },
];
const partWith = (content: Partial<Component>) => (_: Project, part: Component) => void Object.assign(part, content);
const othersWith = (content: Partial<Component>) => ({ circuits }: Project) => {
  for (const one of circuits[0]?.components ?? []) if (one.id === D2) Object.assign(one, content);
};

describe("T-CIRCUITUI-10: what a component is in simulations", () => {
  it.each([
    ["a resistor", ITEMS.r1, {}, "From its value", "10 kΩ"],
    ["one with a value that nobody can read", ITEMS.r1, { value: "a few k" }, "From its value", UNREADABLE],
    ["a part without a model", AMP, {}, "No simulation model", GIVES_NOTHING],
    [
      "a connector",
      J1,
      {},
      "Nothing to simulate",
      "Connectors, test points and mounting holes take no part in simulations.",
    ],
    ["one with values of a data sheet", D1, {}, "Red LED", "From the values of a data sheet."],
    [
      "one with a generic model",
      D1,
      { simulation: isModel(GREEN, AS_LED) },
      "Green LED",
      "Generic: it behaves like any part of its kind.",
    ],
    ["one with a model from a file", AMP, { simulation: isModel(LM358, {}) }, "LM358", "From the file LM358.lib."],
    ["one that is left out", D1, { simulation: LEFT_OUT }, "Left out on purpose", GIVES_NOTHING],
    ["one that is not fitted", D1, { fitted: false }, "Red LED", "Not fitted, so simulations go without it."],
    [
      "one whose model is gone",
      D1,
      { simulation: isModel(ITEMS.missing, AS_LED) },
      "Choose…",
      "Missing in this project, so simulations go without it.",
    ],
  ])("is shown for %s", async (_, part, content, choice, note) => {
    await openPart(part, partWith(content));
    expect(shownSimulation()).toEqual([choice, note]);
    expect(reasons()).toEqual([]);
  });

  it("follows each change, also one by an agent", async () => {
    const { fake } = await openPart(ITEMS.r1);
    await enter("Value", "4k7");
    expect(shownSimulation()).toEqual(["From its value", "4.7 kΩ"]);
    const edits = setSimulation([ITEMS.r1], LEFT_OUT);
    await changeAs(fake, "agent", [{ type: "edit_circuit", circuit: ITEMS.circuit, edits }]);
    expect(shownSimulation()).toEqual(["Left out on purpose", GIVES_NOTHING]);
  });

  it("is not made up when the app does not say it", async () => {
    const { fake, renderer } = await openPart(ITEMS.r1);
    fake.refuse("simulation_parts", { code: "INTERNAL", message: "The app is confused." });
    await click(renderer, `unit:${D2}:1`);
    expect(shownSimulation()).toEqual(["", undefined]);
    expect(reasons()).toEqual(["How it is simulated could not be read. The app is confused."]);
  });
});

describe("T-CIRCUITUI-10: a choice for a component", () => {
  it("leaves it out on purpose and takes it in again, each with one change", async () => {
    const { fake } = await openPart(ITEMS.r1);
    await chooseSimulation("Left out on purpose");
    expect(shownSimulation()).toEqual(["Left out on purpose", GIVES_NOTHING]);
    await chooseSimulation("From its value");
    expect(shownSimulation()).toEqual(["From its value", "10 kΩ"]);
    expect(sentEdits(fake)).toEqual([setSimulation([ITEMS.r1], LEFT_OUT), setSimulation([ITEMS.r1], null)]);
    expect(fake.applied.map(({ label }) => label)).toEqual(["Leave out of simulations", "Change simulation"]);
    await act(undo);
    expect(simulationOf(fake, ITEMS.r1)).toEqual(LEFT_OUT);
  });

  it("offers the simulation models of the project, and other ones", async () => {
    await openPart(D2);
    expect(choicesOf()).toEqual([
      ["", "No simulation model"],
      ["", "Left out on purpose"],
      ["In this project", "Green LED"],
      ["In this project", "Red LED"],
      ["In this project", "LM358"],
      ["Another simulation model", "Values of a data sheet…"],
      ["Another simulation model", "From a file…"],
    ]);
  });

  it("tells two simulation models of the same name apart by what uses them", async () => {
    await openPart(D2, ({ simulation_models }) => {
      for (const model of simulation_models) model.name = "LED";
    });
    const names = choicesOf().flatMap(([group, text]) => (group === "In this project" ? [text] : []));
    expect(names).toEqual(["LED (unused)", "LED (D1)", "LED (unused)"]);
  });

  it("gives it a simulation model of the project whose pins have the same names", async () => {
    const { fake } = await openPart(D2);
    await chooseSimulation("Green LED");
    const source = { type: "project", model: GREEN };
    expect(given(fake)).toEqual([
      { circuit: ITEMS.circuit, components: [D2], andAlike: false, source, pins: null },
    ]);
    expect(simulationOf(fake, D2)).toEqual(isModel(GREEN, AS_LED));
    expect([shownSimulation()[0], dialogs()]).toEqual(["Green LED", []]);
  });

  it("does not ask again which pin is which when another one with this symbol has the same model", async () => {
    const crossed = isModel(LM358, { "1": "1", "2": "2", "99": "8", "50": "4", "28": "3" });
    const { fake } = await openPart(AMP, ({ circuits }, part) => {
      circuits[0]?.components.push({ ...part, id: ITEMS.missing, reference: "U2", simulation: crossed });
    });
    await chooseSimulation("LM358");
    expect([dialogs(), given(fake)]).toEqual([[], []]);
    expect(sentEdits(fake)).toEqual([setSimulation([AMP], crossed)]);
  });

  it("says at the field why it was refused, until something else is chosen", async () => {
    const { fake } = await openPart(D2);
    fake.refuse("simulation_give_model", { code: "INVALID_ARGS", message: "the app does not want it" });
    await chooseSimulation("Green LED");
    expect([shownSimulation(), reasons()]).toEqual([
      ["No simulation model", "The app does not want it."],
      ["The app does not want it."],
    ]);
    await chooseSimulation("Left out on purpose");
    expect([shownSimulation()[0], reasons()]).toEqual(["Left out on purpose", []]);
  });

  it.each([
    ["the reason", { code: "INVALID_ARGS", message: "The app does not want it." } as const],
    ["that the pins do not match", { code: "PINS_UNMATCHED", message: "The app does not want it." } as const],
  ])("says %s over the page when something else was selected by then", async (_, refusal) => {
    const { fake, renderer } = await openPart(D2);
    const answer = holdBack(fake, "simulation_give_model", () => {
      throw { details: null, ...refusal };
    });
    await chooseSimulation("Green LED");
    await click(renderer, `unit:${ITEMS.r1}:1`);
    await answer();
    expect(reasons()).toEqual(["The app does not want it."]);
    expect(document.querySelector(".fl-pane [role=alert]")).not.toBeNull();
    expect(dialogs()).toEqual([]);
  });
});

describe("T-CIRCUITUI-10: other components of the same kind", () => {
  it("get the same with one more click and one change", async () => {
    const { fake } = await openPart(D1);
    await submit("Also for D2 and D3");
    await settle();
    expect(sentEdits(fake)).toEqual([setSimulation([D2, D3], isModel(RED, AS_LED))]);
    expect(document.body.textContent).not.toContain("Also for");
    await act(undo);
    expect([D1, D2, D3].map((part) => simulationOf(fake, part))).toEqual([isModel(RED, AS_LED), null, null]);
  });

  it.each([
    ["one with another value", D1, othersWith({ value: "green" }), "Also for D3"],
    ["one that has the same already", D1, othersWith({ simulation: isModel(RED, AS_LED) }), "Also for D3"],
    ["one without a reference", D1, othersWith({ reference: "" }), "Also for one without a reference and D3"],
    ["those that are simulated as usual, like this one", D2, undefined, undefined],
  ])("are named exactly: %s", async (_, part, prepare, name) => {
    await openPart(part, prepare);
    const buttons = [...document.querySelectorAll("button")].map(({ textContent }) => textContent);
    expect(buttons.find((text) => text.startsWith("Also for"))).toBe(name);
  });
});

describe("T-CIRCUITUI-14: a simulation model that was chosen for an older value", () => {
  const doubt = () => document.querySelector(".ci-doubt")?.textContent;
  const buttons = () => [...document.querySelectorAll(".ci-model-actions button")].map(({ textContent }) => textContent);
  const CHOSEN_FOR_RED = "This model was chosen for the value red";

  it("is named with both values, until a click keeps it for the new one", async () => {
    const { fake } = await openPart(D1);
    expect(doubt()).toBeUndefined();
    await enter("Value", "SS34");
    expect([shownSimulation()[0], doubt()]).toEqual(["Red LED", `${CHOSEN_FOR_RED}, not for SS34.`]);
    await submit("Keep this model");
    await settle();
    expect([doubt(), simulationOf(fake, D1)]).toEqual([undefined, isModel(RED, AS_LED)]);
    expect(fake.applied.map(({ label }) => label)).toEqual(["Keep simulation model"]);
    await act(undo);
    expect(doubt()).toBe(`${CHOSEN_FOR_RED}, not for SS34.`);
  });

  it("is not in doubt any more when the old value comes back or another model is chosen", async () => {
    await openPart(D1);
    await enter("Value", "");
    expect(doubt()).toBe(`${CHOSEN_FOR_RED}.`);
    await enter("Value", "red");
    expect(doubt()).toBeUndefined();
    await enter("Value", "green");
    await chooseSimulation("Green LED");
    expect([shownSimulation()[0], doubt()]).toEqual(["Green LED", undefined]);
  });

  it("is offered to others of the same value only after it is kept", async () => {
    await openPart(D1, othersWith({ value: "SS34" }));
    await enter("Value", "SS34");
    expect(buttons()).toEqual(["Keep this model", "Change values…", "Add to own library"]);
    await submit("Keep this model");
    await settle();
    expect(buttons()).toEqual(["Change values…", "Also for D2", "Add to own library"]);
  });
});

describe("T-LIBRARYUI-03: a component in the user's own library", () => {
  function heard() {
    const onAdded = vi.fn<(added: AddedParts) => void>();
    onTestFinished(onAddedToLibrary(onAdded));
    return onAdded.mock.calls;
  }

  it.each([
    ["with its simulation model", D1, { names: ["Own:red"], simulation_model: "Red LED" }],
    ["without one that it does not have", AMP, { names: ["Own:LM358"], simulation_model: null }],
  ])("is there after one click, %s", async (_, part, added) => {
    const told = heard();
    const { fake } = await openPart(part);
    await submit("Add to own library");
    const sent = fake.calls.filter(({ command }) => command === "library_add").map(({ args }) => args);
    expect(sent).toEqual([{ part: { type: "component", circuit: CIRCUIT.id, component: part }, replace: false }]);
    expect(told).toEqual([[{ ...added, models_differ: false, model_of_old_value: false }]]);
    expect(fake.applied).toEqual([]);
  });

  it("replaces another one only after a question", async () => {
    const told = heard();
    const { fake } = await openPart(D1);
    await submit("Add to own library");
    await submit("Add to own library");
    expect(dialogs()).toEqual(["Replace the part in your library?"]);
    expect(told).toHaveLength(1);
    await submit("Replace");
    expect([told.length, fake.library.own.length, dialogs()]).toEqual([2, 1, []]);
  });

  it.each([
    ["the library cannot be written", "SAVE_FAILED", "the folder cannot be written", null],
    ["it has just been deleted", "NOT_FOUND", "there is no such component", { kind: "component", id: D1 }],
  ] as const)("is not there when %s, which the schematic says", async (_, code, message, details) => {
    const told = heard();
    const { fake } = await openPart(D1);
    fake.refuse("library_add", { code, message, details });
    await submit("Add to own library");
    expect(reasons()).toEqual([`${message[0]?.toUpperCase()}${message.slice(1)}.`]);
    expect([told, dialogs()]).toEqual([[], []]);
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Add to own library" }).disabled).toBe(false);
  });
});
