import { act, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { reasons } from "../../../../test/support/details";
import { fill, submit } from "../../../../test/support/form";
import { settle } from "../../../../test/support/open";
import {
  AMP,
  canUse,
  chooseSimulation,
  choicesOf,
  D2,
  dialogs,
  given,
  isModel,
  LM358,
  modelInFile,
  openPart,
  pickFile,
  shownSimulation,
  simulationOf,
  use,
} from "../../../../test/support/simulationModels";
import { undo } from "../../../shared/state/session";

const TITLE = "Which pin is which?";
const PINS = ["1", "2", "99", "50", "28"];

/** What was said of each pin of a simulation model, one entry for each of its copies. */
const table = (): (string | undefined)[][] =>
  [...document.querySelectorAll("dialog table[aria-label=Pins] tbody tr")].map((row) => [
    row.querySelector("td")?.textContent,
    ...[...row.querySelectorAll("select")].map((select) => select.selectedOptions[0]?.text),
  ]);
const note = () => document.querySelector("dialog p.ui-field-hint")?.textContent;
const say = (pin: string, said: string, model = "LM358", copy = "") => fill(`Pin ${pin} of ${model}${copy}`, said);

async function askForPins() {
  const opened = await openPart(AMP);
  await chooseSimulation("LM358");
  expect(dialogs()).toEqual([TITLE]);
  return opened;
}

const sayAll = (copy = "") => {
  for (const [pin, said] of [["1", "3 +"], ["2", "2 -"], ["99", "8 V+"], ["50", "4 V-"], ["28", "1"]] as const) {
    say(pin, said, "LM358", copy);
  }
};
const STATED = { "1": "3", "2": "2", "99": "8", "50": "4", "28": "1" };

describe("T-CIRCUITUI-12: a simulation model whose pins do not match", () => {
  it("asks for each of its pins, and can only be given when all are said", async () => {
    const { fake } = await askForPins();
    expect(table()).toEqual(PINS.map((pin) => [pin, "Choose…"]));
    expect(choicesOf(screen.getByLabelText("Pin 1 of LM358")).map(([, text]) => text)).toEqual([
      "Choose…", "1", "2 -", "3 +", "4 V-", "8 V+", "Stays open",
    ]);
    for (const [pin, said] of [["1", "3 +"], ["2", "2 -"], ["99", "8 V+"], ["50", "4 V-"]] as const) say(pin, said);
    expect([canUse("U1"), note()]).toEqual([false, "Not chosen: 1."]);
    say("28", "1");
    expect([canUse("U1"), note()]).toEqual([true, undefined]);
    await use("U1");
    expect(given(fake).map(({ source, pins }) => [source, pins])).toEqual([
      [{ type: "project", model: LM358 }, null],
      [{ type: "project", model: LM358 }, [STATED]],
    ]);
    expect(simulationOf(fake, AMP)).toEqual(isModel(LM358, STATED));
    expect([dialogs(), shownSimulation()[0]]).toEqual([[], "LM358"]);
    await act(undo);
    expect(simulationOf(fake, AMP)).toBeNull();
  });

  it("is not given when somebody takes back what they have said", async () => {
    await askForPins();
    sayAll();
    say("2", "Choose…");
    expect(canUse("U1")).toBe(false);
  });

  it("has the clear pairs filled in already", async () => {
    const { fake } = await openPart(AMP);
    pickFile(fake, [modelInFile("AMP", { pins: ["+", "-", "V+", "V-", "OUTPUT"] })]);
    await chooseSimulation("From a file…");
    await use("U1");
    expect(table()).toEqual([["+", "3 +"], ["-", "2 -"], ["V+", "8 V+"], ["V-", "4 V-"], ["OUTPUT", "Choose…"]]);
    say("OUTPUT", "1", "AMP");
    await use("U1");
    expect(given(fake).at(-1)?.pins).toEqual([{ "+": "3", "-": "2", "V+": "8", "V-": "4", OUTPUT: "1" }]);
  });

  it("can have pins that stay open, and says so to the app", async () => {
    const { fake } = await askForPins();
    sayAll();
    say("28", "Stays open");
    expect([canUse("U1"), note()]).toEqual([true, "Not chosen: 1."]);
    await use("U1");
    expect(given(fake).at(-1)?.pins).toEqual([{ ...STATED, "28": null }]);
    const { "28": _, ...connected } = STATED;
    expect(simulationOf(fake, AMP)).toEqual(isModel(LM358, connected));
  });

  it("allows two of its pins at one pin of the part, and points it out", async () => {
    await askForPins();
    sayAll();
    say("28", "3 +");
    expect([canUse("U1"), note()]).toEqual([true, "Chosen twice: 3 +. Not chosen: 1."]);
  });

  it("shows what its file says about the pins, as it stands there", async () => {
    const { fake } = await openPart(AMP);
    pickFile(fake, [modelInFile("LM358", { pins: PINS, notes: ["  non-inverting input", "  | inverting input"] })]);
    await chooseSimulation("From a file…");
    await use("U1");
    const [, above] = [...document.querySelectorAll("dialog pre")];
    expect(above?.textContent).toBe("  non-inverting input\n  | inverting input");
    expect(screen.getByText(/do not match by their names\. Its file says:$/)).toBeDefined();
  });

  it("says where to look when the file says nothing", async () => {
    await askForPins();
    expect(document.querySelector("dialog pre")).toBeNull();
    expect(screen.getByText(/Its file or data sheet tells which one is which\.$/)).toBeDefined();
  });

  it("goes back to the choice before with all that was typed", async () => {
    const { fake } = await openPart(D2);
    pickFile(fake, [modelInFile("RED", { pins: ["1", "2"], needs: ["IS"] })]);
    await chooseSimulation("From a file…");
    fill("IS", "1p");
    await use("D2");
    expect(dialogs()).toEqual(["Simulation models in Diodes.lib", TITLE]);
    say("1", "2 A", "RED");
    say("2", "2 A", "RED");
    fake.refuse("simulation_give_model", { code: "INVALID_ARGS", message: "both pins are the same" });
    await use("D2");
    expect(reasons()).toEqual(["Both pins are the same."]);
    fake.off("simulation_give_model");
    const [, cancel] = screen.getAllByRole("button", { name: "Cancel" });
    act(() => cancel?.click());
    expect([dialogs(), reasons()]).toEqual([["Simulation models in Diodes.lib"], []]);
    expect(screen.getByLabelText<HTMLInputElement>("IS").value).toBe("1p");
    await use("D2");
    say("1", "2 A", "RED");
    say("2", "1 K", "RED");
    await use("D2");
    expect(given(fake).at(-1)).toMatchObject({
      source: { entry: "RED", values: { IS: 1e-12 } },
      pins: [{ "1": "2", "2": "1" }],
    });
    expect(dialogs()).toEqual([]);
  });

  it("is not given at all when the question is cancelled", async () => {
    const { fake } = await askForPins();
    sayAll();
    await submit("Cancel");
    expect([dialogs(), simulationOf(fake, AMP), shownSimulation()[0]]).toEqual([[], null, "No simulation model"]);
  });

  it("says in the same dialog why the app refuses the pins", async () => {
    const { fake } = await askForPins();
    sayAll();
    fake.refuse("simulation_give_model", { code: "INVALID_ARGS", message: "the component has no pin 1" });
    await use("U1");
    expect([reasons(), dialogs(), table()[0]]).toEqual([["The component has no pin 1."], [TITLE], ["1", "3 +"]]);
    fake.off("simulation_give_model");
    await use("U1");
    expect(simulationOf(fake, AMP)).toEqual(isModel(LM358, STATED));
  });
});

describe("T-CIRCUITUI-12: a part with equal halves", () => {
  async function askForHalves() {
    const opened = await openPart(AMP);
    pickFile(opened.fake, [modelInFile("HALF", { pins: ["1", "2"] })]);
    await chooseSimulation("From a file…");
    await use("U1");
    return opened;
  }

  it("has a copy of the simulation model for each, which can share pins", async () => {
    const { fake } = await askForHalves();
    say("1", "3 +", "HALF");
    say("2", "4 V-", "HALF");
    await submit("Add a copy");
    expect([table(), canUse("U1")]).toEqual([[["1", "3 +", "Choose…"], ["2", "4 V-", "Choose…"]], false]);
    say("1", "2 -", "HALF", ", copy 2");
    say("2", "4 V-", "HALF", ", copy 2");
    expect(note()).toBe("Not chosen: 1 and 8 V+.");
    await use("U1");
    expect(given(fake).at(-1)?.pins).toEqual([{ "1": "3", "2": "4" }, { "1": "2", "2": "4" }]);
  });

  it("can lose a copy again, but never the last one", async () => {
    await askForHalves();
    expect(screen.queryByRole("button", { name: /^Take copy/ })).toBeNull();
    await submit("Add a copy");
    say("1", "2 -", "HALF", ", copy 2");
    await submit("Take copy 1 away");
    expect(table()).toEqual([["1", "2 -"], ["2", "Choose…"]]);
    expect(screen.queryByRole("button", { name: /^Take copy/ })).toBeNull();
  });

  it("is no question for a part that has no more pins than the simulation model", async () => {
    await askForPins();
    expect(screen.queryByRole("button", { name: "Add a copy" })).toBeNull();
    await settle();
  });
});
