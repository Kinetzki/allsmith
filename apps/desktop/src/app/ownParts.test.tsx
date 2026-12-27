import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, dialog, onlyElectronics, startWithFlatView, text } from "../../test/support/app";
import { lendRenderer } from "../../test/support/flat";
import { press, submit } from "../../test/support/form";
import { key } from "../../test/support/mouse";
import { settle } from "../../test/support/open";
import { GREEN, isModel, RED, withModels } from "../../test/support/simulationModels";
import { libraryItem } from "../dev/library";
import type { Project } from "../shared/contract";

const heading = () => within(dialog()).getByRole("heading", { level: 2 }).textContent;

/** Opens the symbol of the resistors from the tree. */
async function openResistor(prepare: (project: Project) => void = () => undefined) {
  const { fake } = await startWithFlatView((project) => {
    onlyElectronics()(project);
    prepare(project);
  });
  press("Show symbols");
  lendRenderer();
  await submit("Resistor");
  await settle();
  return fake;
}

describe("own symbols and footprints in the window", () => {
  it("open from the tree, with their picture, table and texts", async () => {
    await openResistor();
    expect(screen.getByRole("application", { name: "Picture of Resistor" })).toBeDefined();
    expect(screen.getByRole("table", { name: "Pins" })).toBeDefined();
    expect(screen.getByRole("region", { name: "Symbol Resistor" })).toBeDefined();
    expect(screen.getByRole("button", { name: "Resistor" }).getAttribute("aria-current")).toBe("true");
  });

  it("T-LIBRARYUI-03 say that they are in the library, or why not", async () => {
    const fake = await openResistor();
    await submit("Add to own library");
    expect(text("status")).toContain("Own:Resistor is in your library now.");
    fake.refuse("library_add", { code: "SAVE_FAILED", message: "the folder cannot be written" });
    await submit("Add to own library");
    expect(text("alert")).toContain("The folder cannot be written.");
  });

  const older = { ...isModel(RED), for_value: "1k" };
  it.each([
    [[isModel(RED), isModel(RED)], "status", "Own:Resistor is in your library now, with the simulation model Red LED."],
    [[isModel(RED), isModel(GREEN)], "alert", "but without a simulation model, because its components have different ones."],
    [[older, older], "alert", "but without its simulation model, because that was chosen for another value."],
  ] as const)("T-LIBRARYUI-03 say which simulation model a symbol took along: %j", async (given, role, sentence) => {
    await openResistor((project) => {
      withModels(project);
      const resistors = project.circuits[0]?.components ?? [];
      given.forEach((simulation, index) => Object.assign(resistors[index] ?? {}, { simulation }));
    });
    await submit("Add to own library");
    expect(text(role)).toContain(sentence);
  });

  it("show what an imported file had that the project cannot have", async () => {
    const { fake } = await startWithFlatView(onlyElectronics());
    fake.library.file = {
      parts: [libraryItem("symbol", "Device:R")],
      left_out: [{ file: "parts.kicad_sym", what: "text boxes", count: 2, line: 88 }],
    };
    lendRenderer();
    await key("a");
    await settle();
    await submit("Import from KiCad file…");
    const reports = screen.getAllByRole("dialog");
    expect(reports).toHaveLength(2);
    const [table] = screen.getAllByRole("table", { name: "Left out" });
    expect(table && within(table).getAllByRole("cell").map(({ textContent }) => textContent)).toEqual([
      "text boxes",
      "2",
      "parts.kicad_sym, line 88",
    ]);
    press("Close");
    await settle();
    expect(heading()).toBe("Symbols");
    await answer("Cancel");
  });
});
