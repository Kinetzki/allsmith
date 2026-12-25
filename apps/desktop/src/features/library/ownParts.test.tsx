import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { holdBack, press, submit } from "../../../test/support/form";
import { field, names, openLibrary, pause, results, rows, searches } from "../../../test/support/libraryWindow";
import { settle } from "../../../test/support/open";
import type { FakeBackend } from "../../dev/fakeBackend";
import { footprint, pad, pin, symbol, unit } from "../../dev/library";
import type { LeftOut, LibraryItem } from "../../shared/contract";

const IMPORT = "Import from KiCad file…";

const own = (name: string, description = "Regulator"): LibraryItem => ({
  type: "symbol",
  symbol: symbol(name, description, [unit([pin("1", "GND", "power_input", [0, 0], 90)])]),
});
const housing: LibraryItem = { type: "footprint", footprint: footprint("Own:SOT-23", "Housing", [pad("1", 0, 0, [1, 1])]) };

const LOST: LeftOut[] = [{ file: "parts.kicad_sym", what: "text boxes", count: 2, line: 88 }];

/** Lies ready where the user looks for a file. */
const withFile =
  (parts: LibraryItem[], left_out: LeftOut[] = []) =>
  (fake: FakeBackend) => {
    fake.library.file = { parts, left_out };
  };

async function importFile(): Promise<void> {
  await submit(IMPORT);
  await pause();
  await settle();
}

describe("own parts in the window of the library", () => {
  it("are marked, and come before those of the shipped library", async () => {
    await openLibrary("symbol", "resistor", (fake) => void fake.library.own.push(own("Own:Shunt", "Resistor for currents")));
    expect(names()).toEqual(["Own:Shunt", "Device:R"]);
    expect(results().map((result) => within(result).queryByText("Own part") !== null)).toEqual([true, false]);
  });

  it("say which files cannot be read, and why", async () => {
    await openLibrary("symbol", undefined, (fake) => {
      fake.library.skipped = [
        { file: "Own.kicad_symdir\\A.kicad_sym", reason: "line 41: a pin has no place" },
        { file: "Device.pretty", reason: "a shipped library has this name" },
      ];
    });
    press("2 files of your library cannot be read");
    expect(rows("Files that cannot be read")).toEqual([
      ["File", "Reason"],
      ["Own.kicad_symdir\\A.kicad_sym", "line 41: a pin has no place"],
      ["Device.pretty", "a shipped library has this name"],
    ]);
    press("Close");
    expect(screen.queryByRole("table", { name: "Files that cannot be read" })).toBeNull();
    expect(field()).toBeDefined();
  });

  it("say nothing of files as long as all can be read", async () => {
    await openLibrary();
    expect(screen.queryByRole("button", { name: /cannot be read/ })).toBeNull();
  });

  it("leave the shipped library usable when they cannot be looked at", async () => {
    await openLibrary("symbol", "resistor", (fake) =>
      fake.refuse("library_own", { code: "LIBRARY_UNAVAILABLE", message: "the folder does not answer" }),
    );
    expect(screen.getByRole("alert").textContent).toBe("Your own library cannot be used. The folder does not answer.");
    expect(names()).toEqual(["Device:R"]);
  });
});

describe("importing from a file of KiCad", () => {
  it("finds the only symbol of the file at once", async () => {
    const { fake, onLeftOut, chosen } = await openLibrary("symbol", "resistor", withFile([own("Own:MCP1700")]));
    await importFile();
    expect(field().value).toBe("Own:MCP1700");
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Search");
    expect(names()).toEqual(["Own:MCP1700"]);
    expect(screen.getByText("The symbol Own:MCP1700 is in the project now.")).toBeDefined();
    expect(fake.project.symbols.at(-1)?.source).toBe("Own:MCP1700");
    expect(onLeftOut).not.toHaveBeenCalled();
    await submit("Place");
    expect(chosen()).toMatchObject({ name: "Own:MCP1700" });
  });

  it("shows all own ones when there are several", async () => {
    await openLibrary("symbol", "resistor", withFile([own("Own:A"), own("Own:B"), own("Own:C")]));
    await importFile();
    expect(field().value).toBe("Own:");
    expect(names()).toEqual(["Own:A", "Own:B", "Own:C"]);
    expect(screen.getByText("3 symbols are in the project now: Own:A, Own:B and Own:C.")).toBeDefined();
  });

  it("asks again when the words are the same already", async () => {
    const { fake } = await openLibrary("symbol", "Own:MCP1700", withFile([own("Own:MCP1700")]));
    expect(names()).toEqual([]);
    await importFile();
    expect(names()).toEqual(["Own:MCP1700"]);
    expect(searches(fake).map(({ text }) => text)).toEqual(["Own:MCP1700", "Own:MCP1700"]);
  });

  it("leaves the search alone when the file has the other kind", async () => {
    await openLibrary("symbol", "resistor", withFile([housing]));
    await importFile();
    expect(field().value).toBe("resistor");
    expect(names()).toEqual(["Device:R"]);
    expect(screen.getByText("The footprint Own:SOT-23 is in the project now.")).toBeDefined();
  });

  it("hands on what the project cannot have", async () => {
    const { onLeftOut } = await openLibrary("symbol", "", withFile([own("Own:MCP1700")], LOST));
    await importFile();
    expect(onLeftOut.mock.calls).toEqual([[LOST]]);
  });

  it("changes nothing when no file is chosen", async () => {
    const { fake } = await openLibrary("symbol", "resistor");
    await importFile();
    expect(fake.count("exchange_import_parts")).toBe(1);
    expect(field().value).toBe("resistor");
    expect(screen.queryByText(/in the project now/)).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("says why it is refused, until it is tried anew", async () => {
    const { fake } = await openLibrary("symbol", "resistor", withFile([own("Own:MCP1700")]));
    fake.refuse("exchange_import_parts", { code: "KICAD_VERSION", message: "old.kicad_sym is from KiCad 5" });
    await importFile();
    expect(screen.getByRole("alert").textContent).toBe("old.kicad_sym is from KiCad 5.");
    fake.off("exchange_import_parts");
    await importFile();
    expect(screen.queryByRole("alert")).toBeNull();
    await importFile();
    expect(screen.getByRole("alert").textContent).toContain("The project has a part Own:MCP1700 already.");
  });

  it("asks for one file at a time", async () => {
    const { fake } = await openLibrary("symbol", "resistor");
    const release = holdBack(fake, "exchange_import_parts", () => null);
    press(IMPORT);
    press(IMPORT);
    await release();
    expect(fake.count("exchange_import_parts")).toBe(1);
    expect(screen.getByRole<HTMLButtonElement>("button", { name: IMPORT }).disabled).toBe(false);
  });
});
