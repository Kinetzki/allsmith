import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { drawAtOnce, openElectronics } from "../../../test/support/flat";
import { holdBack, submit } from "../../../test/support/form";
import {
  current,
  field,
  key,
  names,
  openLibrary,
  pause,
  results,
  rows,
  searches,
  type,
} from "../../../test/support/libraryWindow";
import { settle } from "../../../test/support/open";
import { libraryItem, searchLibrary } from "../../dev/library";
import type { LibraryItem, PartKind, Query } from "../../shared/contract";
import { askForPart } from "../../shared/state/partRequest";
import { LibraryWindow } from ".";

describe("T-LIBRARYUI-01: searching", () => {
  it("begins in the search field, with everything there is", async () => {
    await openLibrary();
    expect(document.activeElement).toBe(field());
    expect(results()).toHaveLength(50);
    expect(results()[0]?.textContent).toBe("Device:R2 pinsResistor");
    expect(screen.getByRole("status").textContent).toBe("68 found");
  });

  it("begins with the text that was asked for", async () => {
    const { fake } = await openLibrary("symbol", "power:");
    expect(field().value).toBe("power:");
    expect(names()).toEqual(["power:GND", "power:+5V", "power:+3V3", "power:VCC", "power:+12V"]);
    expect(searches(fake)).toEqual([{ kind: "symbol", text: "power:", page: 0 }]);
  });

  it("asks once after the last key, not after each", async () => {
    const { fake } = await openLibrary();
    for (const text of ["c", "ca", "cap"]) type(text);
    await settle();
    expect(searches(fake)).toHaveLength(1);
    await pause();
    expect(searches(fake).slice(1)).toEqual([{ kind: "symbol", text: "cap", page: 0 }]);
    expect(names()).toEqual(["Device:C"]);
  });

  it("shows the answer to what is typed last, also when an older one comes later", async () => {
    const { fake } = await openLibrary();
    const answers = new Map<string, () => void>();
    fake.on("library_search", ({ query }) => {
      const wanted = query as Query;
      return new Promise((resolve) => answers.set(wanted.text, () => resolve(searchLibrary(wanted))));
    });
    type("cap");
    await pause();
    type("resistor");
    await pause();
    answers.get("resistor")?.();
    await settle();
    expect(names()).toEqual(["Device:R"]);
    answers.get("cap")?.();
    await settle();
    expect(names()).toEqual(["Device:R"]);
  });

  it("says when nothing fits, and then there is nothing to place", async () => {
    const { chosen } = await openLibrary();
    type("nothing like this");
    await pause();
    expect(results()).toEqual([]);
    expect(screen.getByRole("status").textContent).toBe("Nothing fits these words.");
    expect(screen.queryByRole("table")).toBeNull();
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Place" }).disabled).toBe(true);
    await key("Enter");
    expect(chosen()).toBeUndefined();
  });

  it.each(["scrolling", "arrow keys"])("fetches the next fifty at the end of the list, by %s", async (way) => {
    const { fake } = await openLibrary();
    if (way === "scrolling") fireEvent.scroll(screen.getByRole("listbox"));
    else for (let step = 0; step < 49; step += 1) await key("ArrowDown");
    await settle();
    expect(searches(fake).map(({ page }) => page)).toEqual([0, 1]);
    expect(results()).toHaveLength(68);
    expect(current()).toBe(way === "scrolling" ? "Device:R" : names()[49]);
    fireEvent.scroll(screen.getByRole("listbox"));
    await settle();
    expect(searches(fake)).toHaveLength(2);
  });

  it("says in one sentence that the library is not there", async () => {
    await openLibrary("symbol", undefined, (fake) =>
      fake.refuse("library_search", { code: "LIBRARY_UNAVAILABLE", message: "the library cannot be used: a file is missing" }),
    );
    expect(screen.getByRole("alert").textContent).toBe("The library cannot be used: a file is missing.");
    expect(results()).toEqual([]);
  });
});

describe("T-CIRCUITUI-05: a web view whose scrolling answers with a promise", () => {
  it("marks one result after the other", async () => {
    await openLibrary();
    await key("ArrowDown");
    expect(current()).toBe(names()[1]);
    await key("ArrowUp");
    expect(current()).toBe(names()[0]);
  });
});

describe("T-LIBRARYUI-01: looking", () => {
  it("shows picture, pins by number and the proposed footprint of the first result, and of the one that is chosen", async () => {
    const { renderer } = await openLibrary("symbol", "lm");
    expect(screen.getByRole("region", { name: "Amplifier_Operational:LM358" })).toBeTruthy();
    expect(renderer.marks()).toEqual({ "Amplifier_Operational:LM358 1": "0" });
    expect(screen.getByText("Proposed footprint: Package_SO:SOIC-8_3.9x4.9mm_P1.27mm")).toBeTruthy();
    expect(rows("Pins")).toEqual([
      ["Number", "Name", "Kind", "Unit"],
      ["1", "", "output", "A"],
      ["2", "-", "input", "A"],
      ["3", "+", "input", "A"],
      ["4", "V-", "power input", "C"],
      ["5", "+", "input", "B"],
      ["6", "-", "input", "B"],
      ["7", "", "output", "B"],
      ["8", "V+", "power input", "C"],
    ]);
    type("");
    await pause();
    await key("ArrowDown");
    expect(current()).toBe("Device:C");
    expect(renderer.marks()).toEqual({ "Device:C 1": "0" });
    // A symbol with a single unit needs no column for it.
    expect(rows("Pins")).toEqual([["Number", "Name", "Kind"], ["1", "", "passive"], ["2", "", "passive"]]);
    await key("ArrowUp");
    await key("ArrowUp");
    expect(current()).toBe("Device:R");
  });

  it("shows the pads of a footprint", async () => {
    await openLibrary("footprint", "0603 resistor");
    expect(names()).toEqual(["Resistor_SMD:R_0603_1608Metric"]);
    expect(rows("Pads")).toEqual([["Number", "Kind"], ["1", "surface"], ["2", "surface"]]);
    expect(screen.getByRole("button", { name: "Choose" })).toBeTruthy();
  });

  it("still has the table when there is no picture, and says why", async () => {
    const { chosen } = await openLibrary("symbol", "resistor", (fake) =>
      fake.refuse("library_scene", { code: "INTERNAL", message: "this could not be prepared for display" }),
    );
    expect(screen.getByText("There is no picture. This could not be prepared for display.")).toBeTruthy();
    expect(rows("Pins")).toHaveLength(3);
    await key("Enter");
    expect(chosen()).toMatchObject({ name: "Device:R" });
  });

  it("shows nothing in place of a picture that cannot be drawn, and says why", async () => {
    const { renderer } = await openLibrary("symbol", "lm");
    renderer.misfits = 1;
    type("");
    await pause();
    expect(screen.getByRole("alert").textContent).toBe("The picture cannot be shown. A piece is missing.");
    expect(renderer.marks()).toEqual({});
    expect(renderer.names().at(-1)).toBe("render");
    await key("ArrowDown");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(renderer.marks()).toEqual({ "Device:C 1": "0" });
  });

  it("works without a graphics device as well", async () => {
    drawAtOnce();
    await openElectronics();
    render(<LibraryWindow onLeftOut={() => undefined} />);
    act(() => void askForPart("symbol", "resistor"));
    await settle();
    await settle();
    expect(screen.getByRole("dialog").textContent).toContain("The picture is not available");
    expect(rows("Pins")).toHaveLength(3);
  });

  it("does not offer a damaged part, and says why", async () => {
    const { chosen } = await openLibrary("symbol", "resistor", (fake) =>
      fake.refuse("library_item", { code: "CORRUPT_FILE", message: "Device:R cannot be read: a pin has no place" }),
    );
    expect(screen.getByRole("alert").textContent).toBe("Device:R cannot be read: a pin has no place.");
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Place" }).disabled).toBe(true);
    await key("Enter");
    expect(chosen()).toBeUndefined();
  });

  it("shows markup in names as text", async () => {
    const markup = '<img src="x" onerror="alert(1)"><b>R</b>';
    await openLibrary("symbol", undefined, (fake) => {
      fake.on("library_search", () => ({ entries: [{ name: `Bad:${markup}`, description: markup, pins: 2 }], total: 1 }));
      fake.on("library_item", () => {
        const item = libraryItem("symbol", "Device:R") as Extract<LibraryItem, { type: "symbol" }>;
        const { units } = item.symbol;
        const named = units.map((unit) => ({ ...unit, pins: unit.pins.map((pin) => ({ ...pin, name: markup })) }));
        return { type: "symbol", symbol: { ...item.symbol, description: markup, footprint: `Bad:${markup}`, units: named } };
      });
    });
    const dialog = screen.getByRole("dialog");
    expect(dialog.querySelectorAll("img, b")).toHaveLength(0);
    expect(names()).toEqual([`Bad:${markup}`]);
    expect(rows("Pins")[1]).toEqual(["1", markup, "passive"]);
    expect(screen.getByText(`Proposed footprint: Bad:${markup}`)).toBeTruthy();
    expect(screen.getAllByText(markup).length).toBeGreaterThan(1);
  });
});

describe("T-LIBRARYUI-01: taking a part", () => {
  const isOpen = () => screen.queryByRole("dialog") !== null;

  it("with Enter, with the button, or with a double click", async () => {
    const { chosen } = await openLibrary("symbol", "Conn_01x0");
    await key("ArrowDown");
    await key("Enter");
    expect(chosen()).toMatchObject({ name: "Connector_Generic:Conn_01x02", item: { type: "symbol", symbol: { prefix: "J" } } });
    expect(isOpen()).toBe(false);
  });

  it("with the button", async () => {
    const { chosen } = await openLibrary("footprint", "0805");
    await submit("Choose");
    expect(chosen()).toMatchObject({ name: "Resistor_SMD:R_0805_2012Metric", item: { type: "footprint" } });
  });

  it("with a double click", async () => {
    const { chosen } = await openLibrary("symbol", "power:");
    const third = results()[2] as HTMLElement;
    fireEvent.click(third);
    fireEvent.doubleClick(third);
    await settle();
    expect(chosen()).toMatchObject({ name: "power:+3V3" });
  });

  it("with Enter right after typing, which waits for the result", async () => {
    const { fake, chosen } = await openLibrary();
    const answer = holdBack(fake, "library_item", ({ kind, name }) => libraryItem(kind as PartKind, name as string));
    type("lm358");
    await key("Enter");
    expect(chosen()).toBeUndefined();
    await pause();
    expect(chosen()).toBeUndefined();
    await answer();
    expect(chosen()).toMatchObject({ name: "Amplifier_Operational:LM358" });
  });

  it("not when one goes on typing", async () => {
    const { chosen } = await openLibrary();
    type("lm358");
    await key("Enter");
    type("lm35");
    await pause();
    expect(chosen()).toBeUndefined();
    expect(isOpen()).toBe(true);
  });

  it.each(["Escape", "Cancel"])("and none after %s", async (way) => {
    const { chosen } = await openLibrary();
    if (way === "Cancel") await submit("Cancel");
    else act(() => void screen.getByRole("dialog").dispatchEvent(new Event("cancel", { cancelable: true })));
    await settle();
    expect(chosen()).toBe("nothing");
    expect(isOpen()).toBe(false);
  });
});
