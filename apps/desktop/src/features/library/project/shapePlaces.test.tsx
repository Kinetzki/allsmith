import { act, fireEvent } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { reasons } from "../../../../test/support/details";
import { ITEMS } from "../../../../test/support/electronics";
import { doubleClick, holdBack, holdBackChanges } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import { fromFile, KICAD, lineOf, R_0603, shape, shapes, shapesIn, withShapes } from "../../../../test/support/ownShapes";
import { openPart } from "../../../../test/support/projectPart";
import type { FakeBackend } from "../../../dev/fakeBackend";
import type { FootprintEdit, ShapePlace } from "../../../shared/contract";
import { undo } from "../../../shared/state/session";
import { openDocument } from "../../../shared/state/workspace";

const NEXT = "Next place";
const SWITCH = fromFile("switch.step", "https://example.com/switch", "CC0");
const AS_DRAWN: ShapePlace = { offset: [0, 0, 0], rotation: [0, 0, 0], scale: [1, 1, 1] };

const click = (index: number, name: string) => fireEvent.click(lineOf(index).getByRole("button", { name }));

async function type(index: number, label: string, value: string): Promise<void> {
  const field = lineOf(index).getByLabelText(label);
  fireEvent.change(field, { target: { value } });
  fireEvent.keyDown(field, { key: "Enter" });
  await settle();
  await settle();
}

/** What was asked of the app, except for the numbers and texts. */
const turns = (fake: FakeBackend) =>
  fake.calls.filter(({ command }) => command === "exchange_turn_shape").map(({ args }) => args);
/** The one correction in each of the commands for numbers and texts. */
const corrections = (fake: FakeBackend): FootprintEdit[] =>
  fake.applied.flatMap(({ commands }) =>
    commands.flatMap((command) => (command.type === "edit_footprint" && command.footprint === R_0603.id ? command.edits : [])),
  );

describe("T-LIBRARYUI-08 the place of a 3D shape", () => {
  it("T-LIBRARYUI-08 is the next one after each click, and after the last the first again", async () => {
    const { fake } = await openPart(R_0603, withShapes(KICAD, SWITCH));
    const rotations: number[][] = [];
    for (const _ of [1, 2, 3]) {
      click(1, NEXT);
      await settle();
      await settle();
      rotations.push(shapesIn(fake)[1]!.rotation);
    }
    expect(rotations).toEqual([
      [0, 0, 180],
      [0, 0, 90],
      [0, 0, 0],
    ]);
    expect(turns(fake)).toEqual(Array(3).fill({ footprint: R_0603.id, index: 1, about: null }));
    expect(shapesIn(fake)[0]).toEqual(KICAD);
  });

  it.each(["x", "y", "z"])("T-LIBRARYUI-08 turns about %s with its button, which is one undo step", async (about) => {
    const { fake } = await openPart(R_0603, withShapes(KICAD, SWITCH));
    click(1, `Turn about ${about.toUpperCase()} by 90°`);
    await settle();
    expect(turns(fake)).toEqual([{ footprint: R_0603.id, index: 1, about }]);
    expect(shapesIn(fake)[1]).not.toEqual(SWITCH);
    await act(() => undo());
    expect(shapesIn(fake)).toEqual([KICAD, SWITCH]);
  });

  it("T-LIBRARYUI-08 has its buttons at hand for a file, and in the fold for KiCad's, which stands right already", async () => {
    await openPart(R_0603, withShapes(KICAD, SWITCH));
    const folds = [0, 1].map((index) => lineOf(index).getByRole("button", { name: NEXT }).closest("details"));
    expect(folds.map((fold) => fold?.open)).toEqual([false, undefined]);
  });

  it("T-LIBRARYUI-08 takes quick clicks one after the other", async () => {
    const { fake } = await openPart(R_0603, withShapes(SWITCH));
    const release = holdBack(fake, "exchange_turn_shape", ({ about }) => fake.shapes.turn(R_0603.id, 0, about as null));
    for (const _ of [1, 2]) click(0, NEXT);
    await settle();
    expect(turns(fake)).toHaveLength(1);
    await release();
    await release();
    expect([turns(fake).length, shapesIn(fake)[0]!.rotation]).toEqual([2, [0, 0, 90]]);
  });

  it("T-LIBRARYUI-08 stays as it is when it cannot be read, and the reason stands below its buttons", async () => {
    const { fake } = await openPart(R_0603, withShapes(KICAD));
    fake.refuse("exchange_turn_shape", { code: "NOT_FOUND", message: "KiCad's folder of 3D shapes was not found" });
    click(0, NEXT);
    await settle();
    expect(reasons()).toEqual(["KiCad's folder of 3D shapes was not found."]);
    fake.off("exchange_turn_shape");
    click(0, NEXT);
    await settle();
    expect(reasons()).toEqual([]);
  });

  it.each<[string, string, Partial<ShapePlace>, string]>([
    ["Offset X", "1.5", { offset: [1.5, 0, 0] }, "Move 3D shape"],
    ["Offset Z", "-0.1in", { offset: [0, 0, -2.54] }, "Move 3D shape"],
    ["Turn Y", "45", { rotation: [0, 45, 0] }, "Turn 3D shape"],
    ["Scale Z", "200", { scale: [1, 1, 2] }, "Scale 3D shape"],
  ])("T-LIBRARYUI-08 takes %s as it is typed", async (label, typed, numbers, step) => {
    const { fake } = await openPart(R_0603, withShapes(KICAD, SWITCH));
    await type(1, label, typed);
    expect(corrections(fake)).toEqual([{ type: "place_shape", index: 1, place: { ...AS_DRAWN, ...numbers } }]);
    expect(fake.applied.map(({ label: said }) => said)).toEqual([step]);
    expect(shapesIn(fake)).toEqual([KICAD, { ...SWITCH, ...numbers }]);
  });

  it("T-LIBRARYUI-08 keeps the numbers that were typed just before", async () => {
    const { fake } = await openPart(R_0603, withShapes(SWITCH));
    const release = holdBackChanges(fake);
    await type(0, "Offset X", "1");
    await type(0, "Turn Z", "90");
    await release();
    await release();
    expect(shapesIn(fake)).toEqual([{ ...SWITCH, offset: [1, 0, 0], rotation: [0, 0, 90] }]);
  });

  it("T-LIBRARYUI-08 says at its field why a number is refused, and keeps it there", async () => {
    const { fake } = await openPart(R_0603, withShapes(SWITCH));
    await type(0, "Scale X", "0");
    const field = lineOf(0).getByLabelText<HTMLInputElement>("Scale X");
    const note = document.getElementById(field.getAttribute("aria-describedby") ?? "");
    expect([note?.textContent, field.value]).toEqual(["Must not be 0.", "0"]);
    expect(shapesIn(fake)).toEqual([SWITCH]);
  });
});

describe("T-LIBRARYUI-08 the rest about a 3D shape", () => {
  it("T-LIBRARYUI-08 takes where a file is from and what its license allows, and asks neither about KiCad's", async () => {
    const { fake } = await openPart(R_0603, withShapes(KICAD, SWITCH));
    expect(["Source", "License"].map((label) => lineOf(0).queryByLabelText(label))).toEqual([null, null]);
    await type(1, "Source", " https://example.org ");
    await type(1, "License", "");
    expect(corrections(fake)).toEqual([
      { type: "describe_shape", index: 1, source: "https://example.org", license: "CC0" },
      { type: "describe_shape", index: 1, source: "https://example.org", license: "" },
    ]);
    expect(shapes()[1]).toEqual(["switch.step", "From a file", "Source: https://example.org"]);
  });

  it("T-LIBRARYUI-08 is taken away with one click, and the next one stays after a double click", async () => {
    const { fake } = await openPart(R_0603, withShapes(SWITCH, KICAD));
    await doubleClick(() => lineOf(0).getByRole("button", { name: /^Remove / }));
    expect(corrections(fake)).toEqual([{ type: "remove_shape", index: 0 }]);
    expect(shapes()).toEqual([["R_0603_1608Metric.step", "KiCad's"]]);
  });

  it("T-LIBRARYUI-08 is left alone when another one has got its number by then", async () => {
    const other = shape("Resistor_SMD.3dshapes/R_0805_2012Metric.step");
    const { fake } = await openPart(R_0603, withShapes(SWITCH, other));
    const release = holdBack(fake, "exchange_turn_shape", () => null);
    click(0, NEXT);
    click(0, "Remove switch.step");
    const edits: FootprintEdit[] = [{ type: "remove_shape", index: 0 }];
    await changeAs(fake, "agent", [{ type: "edit_footprint", footprint: R_0603.id, edits }]);
    await release();
    await settle();
    expect([shapesIn(fake), reasons()]).toEqual([[other], []]);
    expect(corrections(fake)).toEqual([]);
  });

  it("T-LIBRARYUI-08 hands a refusal on when the user has gone on to something else", async () => {
    const { fake, onFailure } = await openPart(R_0603, withShapes(SWITCH));
    const refuse = (message: string) => () => {
      throw { code: "INVALID_ARGS", message, details: null };
    };
    for (const [command, act_] of [
      ["exchange_turn_shape", () => click(0, NEXT)],
      ["change_apply", () => void type(0, "Offset X", "1")],
    ] as const) {
      act(() => openDocument(R_0603));
      const release = holdBack(fake, command, refuse(command));
      act_();
      await settle();
      act(() => openDocument({ type: "symbol", id: ITEMS.resistorSymbol }));
      await release();
      fake.off(command);
    }
    expect(onFailure.mock.calls.map(([failure]) => failure.message)).toEqual(["exchange_turn_shape.", "change_apply."]);
  });
});
