import { screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { noteAt, reasons, rows } from "../../../../test/support/details";
import { facts } from "../../../../test/support/flat";
import { fill, submit } from "../../../../test/support/form";
import {
  canUse,
  chooseSimulation,
  choicesOf,
  D2,
  dialogs,
  given,
  modelInFile,
  openPart,
  pickFile,
  shownSimulation,
  use,
} from "../../../../test/support/simulationModels";
import type { ModelInFile, PickedModels } from "../../../shared/contract";

const TITLE = "Simulation models in Diodes.lib";
const PATH = "C:\\Models\\Diodes.lib";

async function pick(models: ModelInFile[], rest?: Partial<PickedModels["models"]>) {
  const opened = await openPart(D2);
  pickFile(opened.fake, models, rest);
  await chooseSimulation("From a file…");
  expect(dialogs()).toEqual([TITLE]);
  return opened;
}

const choice = () => screen.getByLabelText<HTMLSelectElement>("Simulation model");
const chosen = () => choice().selectedOptions[0]?.text;

describe("T-CIRCUITUI-10: a simulation model from a file", () => {
  it("needs a file: without one nothing happens", async () => {
    const { fake } = await openPart(D2);
    await chooseSimulation("From a file…");
    expect([dialogs(), given(fake), reasons()]).toEqual([[], [], []]);
    expect(shownSimulation()[0]).toBe("No simulation model");
  });

  it("says at the field why a file cannot be read", async () => {
    const { fake } = await openPart(D2);
    const message = "this text cannot be used for simulations: it is empty";
    fake.refuse("simulation_open_models", { code: "MODEL_REFUSED", message });
    await chooseSimulation("From a file…");
    expect(reasons()).toEqual(["This text cannot be used for simulations: it is empty."]);
    expect(dialogs()).toEqual([]);
  });

  it("is chosen from those in the file, with its pins and what the file says about it", async () => {
    const { fake } = await pick([
      modelInFile("JUNCTION", { is_used_by_others: true }),
      modelInFile("RED_0603", { notes: ["red, 20 mA", "  anode"] }),
      modelInFile("RED_0805", { pins: ["A", "K", "TEMP"] }),
    ]);
    expect(choicesOf(choice())).toEqual([
      ["", "Choose…"],
      ["", "RED_0603"],
      ["", "RED_0805"],
      ["Pieces of the others", "JUNCTION"],
    ]);
    expect([canUse("D2"), document.querySelector("dialog pre")]).toEqual([false, null]);
    fill("Simulation model", "RED_0805");
    expect(facts()).toContainEqual(["Pins", "A, K, TEMP"]);
    fill("Simulation model", "RED_0603");
    expect(facts()).toContainEqual(["Pins", "A, K"]);
    expect(document.querySelector("dialog pre")?.textContent).toBe("red, 20 mA\n  anode");
    await use("D2");
    expect(given(fake)).toMatchObject([
      { components: [D2], source: { type: "file", path: PATH, entry: "RED_0603", values: {} }, pins: null },
    ]);
    expect(dialogs()).toEqual([]);
    expect(shownSimulation()).toEqual(["RED_0603", "From the file Diodes.lib."]);
  });

  it.each([
    ["the only one that is no piece of another", ["GREEN"], "GREEN"],
    ["the one that is called like the part", ["GREEN", "RED"], "RED"],
    ["none when nobody can tell", ["GREEN", "BLUE"], "Choose…"],
  ])("suggests %s", async (_, names, suggested) => {
    await pick([modelInFile("PIECE", { is_used_by_others: true }), ...names.map((name) => modelInFile(name))]);
    expect(chosen()).toBe(suggested);
  });

  it("cannot be given without the numbers that its file does not say", async () => {
    const { fake } = await pick([modelInFile("RED", { needs: ["IS", "N"] })]);
    expect(noteAt("IS")).toBe("The file does not say this number.");
    fill("IS", "93.2p");
    expect(canUse("D2")).toBe(false);
    fill("N", "3.7");
    await use("D2");
    expect(given(fake)).toMatchObject([{ source: { values: { IS: 9.32e-11, N: 3.7 } } }]);
  });

  it("takes other numbers than those in its file, and only what somebody has typed", async () => {
    const { fake } = await pick([modelInFile("RED", { presets: { N: "1.8", RS: "{2/N}", TT: "4n" } })]);
    const examples = ["N", "RS", "TT"].map((name) => screen.getByLabelText<HTMLInputElement>(name).placeholder);
    expect(examples).toEqual(["1.8", "{2/N}", "4n"]);
    fill("N", "2");
    fill("TT", "5x");
    expect(canUse("D2")).toBe(false);
    fill("TT", "");
    await use("D2");
    expect(given(fake)).toMatchObject([{ source: { values: { N: 2 } } }]);
    expect(given(fake)[0]?.source).not.toHaveProperty("values.TT");
  });

  it("does not hand over a number that was meant for another one", async () => {
    const { fake } = await pick([
      modelInFile("GREEN", { needs: ["IS"], presets: { N: "2" } }),
      modelInFile("BLUE", { presets: { N: "3" } }),
    ]);
    fill("Simulation model", "GREEN");
    fill("IS", "1p");
    fill("N", "4");
    fill("Simulation model", "BLUE");
    await use("D2");
    expect(given(fake)).toMatchObject([{ source: { entry: "BLUE" } }]);
    expect(given(fake)[0]?.source).toHaveProperty("values", { N: 4 });
  });

  it("can have a name from the file that means something to the browser", async () => {
    const hostile = '<img src=x onerror="alert(1)">';
    const { fake } = await pick([modelInFile("__proto__", { needs: ["constructor"], notes: [hostile] })]);
    expect(document.querySelector("dialog img")).toBeNull();
    expect(canUse("D2")).toBe(false);
    fill("constructor", "1");
    await use("D2");
    expect(given(fake)).toMatchObject([{ source: { entry: "__proto__", values: { constructor: 1 } } }]);
  });

  it("says what of the file cannot be used, and why", async () => {
    await pick([modelInFile("RED")], {
      refused: [
        { model: "BLUE", line: 88, statement: "$CDNENCSTART", reason: "it is encrypted" },
        { model: null, line: null, statement: ".INCLUDE more.lib", reason: "no other file is read" },
      ],
      left_out: [{ line: 3, statement: ".OPTIONS RELTOL=1e-4" }],
    });
    expect(rows("Not taken from the file")).toEqual([
      ["BLUE", "It is encrypted.", "88"],
      [".INCLUDE more.lib", "No other file is read.", ""],
      [".OPTIONS RELTOL=1e-4", "Only matters when the file is simulated by itself.", "3"],
    ]);
    expect(canUse("D2")).toBe(true);
  });

  it("does not exist when nothing in the file can be used", async () => {
    await pick([], { refused: [{ model: "BLUE", line: 88, statement: "$CDNENCSTART", reason: "it is encrypted" }] });
    expect(screen.getByText("No simulation model in this file can be used.")).toBeDefined();
    expect([rows("Not taken from the file").length, canUse("D2")]).toEqual([1, false]);
    await submit("Cancel");
    expect(dialogs()).toEqual([]);
  });

  it("shows the first hundred of very many that cannot be used", async () => {
    const refused = Array.from({ length: 130 }, (_, index) => ({
      model: `PART_${index}`,
      line: index,
      statement: "",
      reason: "it is encrypted",
    }));
    await pick([modelInFile("RED")], { refused });
    expect(rows("Not taken from the file")).toHaveLength(100);
    await submit("Show all 130 lines");
    expect([rows("Not taken from the file").length, dialogs()]).toEqual([130, [TITLE]]);
  });

  it("says in the dialog why the app refuses it, and can be corrected there", async () => {
    const { fake } = await pick([modelInFile("RED"), modelInFile("GREEN")]);
    fake.refuse("simulation_give_model", { code: "MODEL_REFUSED", message: "the file is gone" });
    await use("D2");
    expect([reasons(), dialogs()]).toEqual([["The file is gone."], [TITLE]]);
    fake.off("simulation_give_model");
    fill("Simulation model", "GREEN");
    await use("D2");
    expect(shownSimulation()[0]).toBe("GREEN");
  });
});
