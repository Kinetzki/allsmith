import { act, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { openPage } from "../../../test/support/circuitPage";
import { enter } from "../../../test/support/details";
import { sentLabels, sentSteps, shownCircuit } from "../../../test/support/drawing";
import { captionsOf, ITEMS } from "../../../test/support/electronics";
import { click, facts, fields } from "../../../test/support/flat";
import { submit, tick } from "../../../test/support/form";
import { AT_R1 } from "../../../test/support/handling";
import { key } from "../../../test/support/mouse";
import { settle } from "../../../test/support/open";
import type { CircuitStep, Project, TextPlace } from "../../shared/contract";
import type { Vec2 } from "../../shared/geometry/vector";
import { itemSelection } from "../../shared/state/itemSelection";
import { undo } from "../../shared/state/session";

const R1 = `unit:${ITEMS.r1}:1`;
const [REFERENCE = "", VALUE = ""] = captionsOf(`${ITEMS.r1}:1`);
/** Its symbol has the reference 2 mm to the right and 1 mm up. */
const AT_REFERENCE: Vec2 = [103.6, 102.6];

const move = (items: string[], by: Vec2, content: object = {}): CircuitStep => ({
  type: "move",
  items,
  by,
  turn: 0,
  mirrored: false,
  around: null,
  ...content,
});
const written = (content: object) => ({ type: "place_text", component: ITEMS.r1, unit: 1, which: "reference", ...content });

const selected = () => itemSelection.get().selected;
const r1 = () => shownCircuit().components.find(({ id }) => id === ITEMS.r1)?.units[0];
const shownBoxes = () => fields().filter(([label]) => String(label).startsWith("Show"));

const withOwnPlace = (content: Partial<TextPlace>) => ({ circuits, symbols }: Project) => {
  const own = symbols.find(({ id }) => id === ITEMS.resistorSymbol)?.reference_text;
  const unit = circuits[0]?.components.find(({ id }) => id === ITEMS.r1)?.units[0];
  if (own && unit) unit.reference_text = { ...own, ...content };
};

describe("T-CIRCUITUI-04: the name and the value of a component on a page", () => {
  it("T-CIRCUITUI-04 follow the pointer without the component, as one change with one undo step", async () => {
    const { fake, renderer, mouse } = await openPage();
    mouse.press(AT_REFERENCE, REFERENCE);
    mouse.pull([106, 105]);
    expect(renderer.preview).toEqual([REFERENCE]);
    await mouse.release([106, 105]);
    expect(sentSteps(fake)).toEqual([[move([REFERENCE], [1.81, 2.81])]]);
    expect(sentLabels(fake)).toEqual(["Move"]);
    expect(selected()).toEqual([REFERENCE]);
    expect(r1()).toMatchObject({ at: AT_R1, reference_text: { at: [3.81, 3.81], hidden: false }, value_text: null });
    await act(undo);
    expect(r1()).toMatchObject({ at: AT_R1, reference_text: null });
  });

  it("T-CIRCUITUI-04 can be taken hold of between their letters, where nothing is drawn", async () => {
    const { fake, renderer, mouse } = await openPage();
    mouse.move(AT_REFERENCE);
    expect(renderer.last("setHighlight")).toEqual([REFERENCE, []]);
    await mouse.drag(AT_REFERENCE, [106.14, 102.6]);
    expect(sentSteps(fake)).toMatchObject([[{ type: "move", items: [REFERENCE] }]]);
    expect(selected()).toEqual([REFERENCE]);
  });

  it("T-CIRCUITUI-04 are turned where they are", async () => {
    const { fake, renderer } = await openPage();
    await click(renderer, REFERENCE);
    await key("r");
    expect(sentSteps(fake)).toEqual([[move([REFERENCE], [0, 0], { turn: 90, around: AT_REFERENCE })]]);
    expect(sentLabels(fake)).toEqual(["Turn"]);
    expect(r1()).toMatchObject({ at: AT_R1, turn: 0, reference_text: { at: [2, 1], angle: 90 } });
  });

  it("T-CIRCUITUI-04 are hidden by Delete, and the component shows them again", async () => {
    const { fake, renderer } = await openPage();
    await click(renderer, REFERENCE);
    await key("Delete");
    expect(sentSteps(fake)).toEqual([[{ type: "delete", items: [REFERENCE] }]]);
    expect(selected()).toEqual([]);
    expect(r1()).toMatchObject({ at: AT_R1, reference_text: { at: [2, 1], hidden: true } });

    await click(renderer, REFERENCE);
    expect(selected()).toEqual([]);
    await click(renderer, R1);
    expect(shownBoxes()).toEqual([["Show reference", false], ["Show value", true]]);
    tick("Show reference");
    await settle();
    expect(sentSteps(fake)[1]).toEqual([written({ hidden: false })]);
    expect(sentLabels(fake)).toEqual(["Delete", "Show reference"]);
    expect(shownBoxes()).toEqual([["Show reference", true], ["Show value", true]]);
  });

  it("T-CIRCUITUI-04 are hidden in the details of the component as well", async () => {
    const { fake, renderer } = await openPage();
    await click(renderer, R1);
    tick("Show value");
    await settle();
    expect(sentSteps(fake)).toEqual([[written({ which: "value", hidden: true })]]);
    expect(sentLabels(fake)).toEqual(["Hide value"]);
    await act(undo);
    expect(shownBoxes()).toEqual([["Show reference", true], ["Show value", true]]);
  });

  it("T-CIRCUITUI-04 are put back to where the symbol has them", async () => {
    const { fake, renderer } = await openPage(withOwnPlace({ at: [5, 5] }));
    const button = () => screen.getByRole<HTMLButtonElement>("button", { name: "Put back" });
    await click(renderer, REFERENCE);
    expect(facts()).toEqual([["Component", "R1"], ["Page", "Main"]]);
    await submit("Put back");
    expect(sentSteps(fake)).toEqual([[written({ reset: true })]]);
    expect(sentLabels(fake)).toEqual(["Put back"]);
    expect(r1()?.reference_text).toBeNull();
    expect(button().disabled).toBe(true);
    await act(undo);
    expect(button().disabled).toBe(false);
  });

  it("T-CIRCUITUI-04 can say something else, as in the details of the component", async () => {
    const { fake, renderer } = await openPage();
    await click(renderer, VALUE);
    expect(fields()).toEqual([["Value", "10k"]]);
    await enter("Value", "22k");
    expect(sentSteps(fake)).toEqual([[{ type: "change_component", component: ITEMS.r1, value: "22k" }]]);
    expect(sentLabels(fake)).toEqual(["Change value"]);
    expect([selected(), fields()]).toEqual([[VALUE], [["Value", "22k"]]]);
  });

  it("T-CIRCUITUI-04 go with the component when that is selected as well", async () => {
    const { fake, renderer, mouse } = await openPage();
    await click(renderer, REFERENCE);
    await click(renderer, VALUE, { shiftKey: true });
    await click(renderer, R1, { shiftKey: true });
    await mouse.drag(AT_REFERENCE, [106.14, 102.6], REFERENCE);
    await key("Delete");
    expect(sentSteps(fake)).toEqual([[move([R1], [2.54, 0])], [{ type: "delete", items: [R1] }]]);
  });
});
