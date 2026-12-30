import { act, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { reasons } from "../../../../test/support/details";
import { ITEMS } from "../../../../test/support/electronics";
import { holdBack, press, submit } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import { openPart } from "../../../../test/support/projectPart";
import type { ComponentModel, Project } from "../../../shared/contract";
import { undo } from "../../../shared/state/session";
import { openDocument } from "../../../shared/state/workspace";

const R_0603 = { type: "footprint", id: ITEMS.resistorFootprint } as const;
const CHOOSE = "Choose a file…";
const SURFACES = "The file switch.step has no solid in it, only surfaces.";

const shape = (file: string, origin?: ComponentModel["origin"]): ComponentModel => ({
  file,
  copy: null,
  ...(origin && { origin }),
  offset: [0, 0, 0],
  rotation: [0, 0, 0],
  scale: [1, 1, 1],
});
const fromFile = (file: string, source = "", license = "") => shape(file, { type: "file", source, license });
const KICAD = shape("Resistor_SMD.3dshapes/R_0603_1608Metric.step");

const withShapes =
  (...models: ComponentModel[]) =>
  ({ footprints }: Project) => {
    const known = footprints.find(({ id }) => id === R_0603.id);
    if (known) known.models = models;
  };

const group = () => screen.getByRole("group", { name: "3D shape" });
const button = () => within(group()).getByRole<HTMLButtonElement>("button", { name: CHOOSE });
/** What is said below the button. */
const note = () => document.getElementById(button().getAttribute("aria-describedby") ?? "")?.textContent;
/** Each shape with what is said about it. */
const shapes = () =>
  within(group())
    .queryAllByRole("listitem")
    .map((line) => [...line.children].map(({ textContent }) => textContent));
const choose = async () => {
  await submit(CHOOSE);
  await settle();
};

describe("T-LIBRARYUI-07 the 3D shapes of a footprint", () => {
  it.each<[string, ComponentModel[], string[][]]>([
    ["KiCad's", [KICAD], [["R_0603_1608Metric.step", "KiCad's"]]],
    ["one from a file", [fromFile("switch.step")], [["switch.step", "From a file"]]],
    [
      "one whose source and license are known, as text",
      [fromFile("switch.step", "https://example.com/<b>1</b>", "CC BY 4.0 <img src=x>")],
      [["switch.step", "From a file", "Source: https://example.com/<b>1</b>", "License: CC BY 4.0 <img src=x>"]],
    ],
    [
      "that of a similar part",
      [shape("LED_SMD.3dshapes/LED_0603.step", { type: "similar", instead_of: "LED_SMD.3dshapes/LED_0603_HandSolder.step" })],
      [["LED_0603.step", "KiCad's for a similar part, instead of LED_0603_HandSolder.step"]],
    ],
    [
      "several, also with one name",
      [KICAD, fromFile("switch.step"), fromFile("switch.step", "Kailh")],
      [
        ["R_0603_1608Metric.step", "KiCad's"],
        ["switch.step", "From a file"],
        ["switch.step", "From a file", "Source: Kailh"],
      ],
    ],
  ])("T-LIBRARYUI-07 say where they come from: %s", async (_, models, expected) => {
    await openPart(R_0603, withShapes(...models));
    expect(shapes()).toEqual(expected);
    expect(group().querySelector("img, b")).toBeNull();
  });

  it("T-LIBRARYUI-07 says so when there is none", async () => {
    await openPart(R_0603, withShapes());
    expect(shapes()).toEqual([]);
    expect(group().textContent).toContain("None. Components with it are shown as simple parts.");
    expect(note()).toBeUndefined();
  });

  it("T-LIBRARYUI-07 gets that of the file that the user chooses, in one step", async () => {
    const { fake } = await openPart(R_0603, withShapes(KICAD));
    expect(note()).toBe("Adds another 3D shape.");
    fake.shapes.file = "switch.step";
    await choose();
    expect(fake.calls.filter(({ command }) => command.startsWith("exchange_"))).toEqual([
      { command: "exchange_add_shape", args: { footprint: R_0603.id } },
    ]);
    expect(shapes()).toEqual([
      ["R_0603_1608Metric.step", "KiCad's"],
      ["switch.step", "From a file"],
    ]);
    await act(() => undo());
    expect(shapes()).toEqual([["R_0603_1608Metric.step", "KiCad's"]]);
  });

  it("T-LIBRARYUI-07 says at the button why a file is refused, until another one is tried", async () => {
    const { fake, onFailure } = await openPart(R_0603, withShapes());
    fake.refuse("exchange_add_shape", { code: "IMPORT_FAILED", message: SURFACES });
    await choose();
    expect([note(), reasons(), shapes()]).toEqual([SURFACES, [SURFACES], []]);
    fake.off("exchange_add_shape");
    fake.shapes.file = "switch.step";
    await choose();
    expect([reasons(), shapes()]).toEqual([[], [["switch.step", "From a file"]]]);
    expect(onFailure).not.toHaveBeenCalled();
  });

  it("T-LIBRARYUI-07 has at most ten", async () => {
    const { fake } = await openPart(R_0603, withShapes(...Array.from({ length: 10 }, () => KICAD)));
    fake.shapes.file = "switch.step";
    await choose();
    expect(reasons()).toEqual(["There can be at most 10 3D shapes on a footprint."]);
    expect(shapes()).toHaveLength(10);
  });

  it("T-LIBRARYUI-07 stays as it is when no file is chosen", async () => {
    const { fake } = await openPart(R_0603, withShapes(KICAD));
    await choose();
    expect(fake.count("exchange_add_shape")).toBe(1);
    expect([shapes().length, reasons(), fake.revision]).toEqual([1, [], 1]);
  });

  it("T-LIBRARYUI-07 asks for one file at a time, and other changes do not wait for it", async () => {
    const { fake } = await openPart(R_0603, withShapes());
    const release = holdBack(fake, "exchange_add_shape", () => null);
    press(CHOOSE);
    await settle();
    expect([button().disabled, note()]).toEqual([true, "A large file takes a while to read."]);
    await changeAs(fake, "user", [
      { type: "edit_footprint", footprint: R_0603.id, edits: [{ type: "set_height", height: 2 }] },
    ]);
    expect(screen.getByLabelText<HTMLInputElement>("Height").value).toBe("2");
    await release();
    expect([button().disabled, note()]).toEqual([false, undefined]);
  });

  it("T-LIBRARYUI-07 hands a refusal on when the user has gone on to something else, unless the project is closed", async () => {
    const { fake, onFailure } = await openPart(R_0603, withShapes());
    for (const code of ["CANCELLED", "IMPORT_FAILED"] as const) {
      act(() => openDocument(R_0603));
      const release = holdBack(fake, "exchange_add_shape", () => {
        throw { code, message: code, details: null };
      });
      press(CHOOSE);
      await settle();
      act(() => openDocument({ type: "symbol", id: ITEMS.resistorSymbol }));
      await release();
      expect(reasons().filter((reason) => reason.includes(code))).toEqual([]);
    }
    expect(onFailure.mock.calls.map(([failure]) => failure.code)).toEqual(["IMPORT_FAILED"]);
  });
});
