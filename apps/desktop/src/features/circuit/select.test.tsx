import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { openPage } from "../../../test/support/circuitPage";
import { draftAs, sentLabels, sentSteps, shownCircuit } from "../../../test/support/drawing";
import { captionsOf, ITEMS } from "../../../test/support/electronics";
import { click, facts, picture } from "../../../test/support/flat";
import { holdBackScenes } from "../../../test/support/flatPane";
import { holdBack, press, submit } from "../../../test/support/form";
import { AT_R1, AT_R2 } from "../../../test/support/handling";
import { key } from "../../../test/support/mouse";
import { settle } from "../../../test/support/open";
import type { CircuitStep } from "../../shared/contract";
import type { Vec2 } from "../../shared/geometry/vector";
import { itemSelection } from "../../shared/state/itemSelection";
import { undo } from "../../shared/state/session";

const R1 = `unit:${ITEMS.r1}:1`;
const R2 = `unit:${ITEMS.r2}:1`;
const WIRE = `wire:${ITEMS.wire}`;
const LABEL = `label:${ITEMS.label}`;

/** What the picture has names for of a resistor. */
const piecesOf = (id: string) => [`unit:${id}:1`, `pin:${id}:1`, `pin:${id}:2`, ...captionsOf(`${id}:1`)];

const move = (items: string[], by: Vec2, content: object = {}): CircuitStep => ({
  type: "move",
  items,
  by,
  turn: 0,
  mirrored: false,
  around: null,
  ...content,
});

const selected = () => itemSelection.get().selected;
const placeOfR1 = () => shownCircuit().components.find(({ id }) => id === ITEMS.r1)?.units[0]?.at;

describe("T-CIRCUITUI-01: moving with the pointer", () => {
  it("lifts a component with its pins and texts, takes it along on the grid, and is one change with one undo step", async () => {
    const { fake, renderer, mouse } = await openPage();
    mouse.press(AT_R1, R1);
    mouse.pull([106.9, 101.8]);
    expect(renderer.preview).toEqual(piecesOf(ITEMS.r1));
    expect(renderer.last("placePreview")).toEqual([5.08, 0, 0, false, ...AT_R1]);
    mouse.pull([106.9, 104.1]);
    expect(renderer.last("placePreview")).toEqual([5.08, 2.54, 0, false, ...AT_R1]);
    expect(renderer.count("lift")).toBe(1);
    expect(sentSteps(fake)).toEqual([]);

    await mouse.release([106.9, 104.1]);
    expect(sentSteps(fake)).toEqual([[move([R1], [5.08, 2.54])]]);
    expect(sentLabels(fake)).toEqual(["Move"]);
    expect(selected()).toEqual([R1]);
    expect(placeOfR1()).toEqual([106.68, 104.14]);
    await act(undo);
    expect(placeOfR1()).toEqual(AT_R1);
  });

  it("takes everything along that is selected", async () => {
    const { fake, renderer, mouse } = await openPage();
    await click(renderer, R1);
    await click(renderer, WIRE, { shiftKey: true });
    await mouse.drag(AT_R1, [101.6, 97.8], `pin:${ITEMS.r1}:1`);
    expect(sentSteps(fake)).toEqual([[move([R1, WIRE], [0, -3.81])]]);
  });

  it("turns with R and mirrors with X on the way", async () => {
    const { fake, renderer, mouse } = await openPage();
    mouse.press(AT_R1, R1);
    mouse.pull([106.9, 101.8]);
    await key("r");
    expect(renderer.last("placePreview")).toEqual([5.08, 0, 90, false, ...AT_R1]);
    await key("x");
    // The renderer mirrors first and turns then, the project the other way around.
    expect(renderer.last("placePreview")).toEqual([5.08, 0, 270, true, ...AT_R1]);
    await mouse.release([106.9, 101.8]);
    expect(sentSteps(fake)).toEqual([[move([R1], [5.08, 0], { turn: 90, mirrored: true, around: AT_R1 })]]);
  });

  it("works without holding the button after M, until a click drops it", async () => {
    const { fake, renderer, mouse } = await openPage();
    await mouse.click(AT_R1, R1);
    await key("m");
    mouse.move([111.8, 101.6]);
    expect(renderer.last("placePreview")).toEqual([10.16, 0, 0, false, ...AT_R1]);
    expect(picture().textContent).toContain("Click where it goes.");
    await mouse.click([111.8, 104.2]);
    expect(sentSteps(fake)).toEqual([[move([R1], [10.16, 2.54])]]);
    expect(renderer.preview).toBeUndefined();
    expect(selected()).toEqual([R1]);
  });

  it("lets the page be moved and zoomed in the middle", async () => {
    const { fake, renderer, mouse } = await openPage();
    await mouse.click(AT_R1, R1);
    await key("m");
    fireEvent.pointerDown(picture(), { button: 2, clientX: 100, clientY: 100 });
    fireEvent.pointerMove(picture(), { buttons: 2, clientX: 130, clientY: 110 });
    fireEvent.pointerUp(picture(), { button: 2, clientX: 130, clientY: 110 });
    fireEvent.wheel(picture(), { deltaY: -200, clientX: 300, clientY: 150 });
    expect(renderer.last("pan")).toEqual([30, 10]);
    expect(renderer.count("zoom")).toBe(1);
    expect(renderer.preview).toEqual(piecesOf(ITEMS.r1));
    expect(sentSteps(fake)).toEqual([]);
  });

  it("changes nothing when it ends where it began", async () => {
    const { fake, renderer, mouse } = await openPage();
    mouse.press(AT_R1, R1);
    mouse.pull([110, 110]);
    mouse.pull([101.7, 101.5]);
    await mouse.release([101.7, 101.5]);
    expect(sentSteps(fake)).toEqual([]);
    expect(renderer.preview).toBeUndefined();
  });
});

describe("T-CIRCUITUI-01: Escape in the middle", () => {
  it("puts back what is being dragged, and then ends the selection", async () => {
    const { fake, renderer, mouse } = await openPage();
    mouse.press(AT_R1, R1);
    mouse.pull([110, 110]);
    await key("Escape");
    expect(renderer.preview).toBeUndefined();
    mouse.pull([120, 110]);
    await mouse.release([120, 110]);
    expect(sentSteps(fake)).toEqual([]);
    expect(selected()).toEqual([R1]);
    await key("Escape");
    expect(selected()).toEqual([]);
  });

  it("takes away the rectangle and leaves what was selected", async () => {
    const { renderer, mouse } = await openPage();
    await mouse.click(AT_R2, R2);
    mouse.press([95, 95]);
    mouse.pull([110, 110]);
    expect(renderer.last("setGuides")?.[1]).toEqual(new Uint32Array([4]));
    await key("Escape");
    expect(renderer.last("setGuides")?.[1]).toEqual(new Uint32Array());
    await mouse.release([110, 110]);
    expect(selected()).toEqual([R2]);
  });

  it("is what happens as well when the system takes the pointer away", async () => {
    const { fake, renderer, mouse } = await openPage();
    mouse.press(AT_R1, R1);
    mouse.pull([110, 110]);
    fireEvent.pointerCancel(picture());
    expect(renderer.preview).toBeUndefined();
    await mouse.release([110, 110]);
    expect(sentSteps(fake)).toEqual([]);
  });
});

describe("T-CIRCUITUI-01: selecting with a rectangle", () => {
  it.each<[string, Vec2, Vec2, string[]]>([
    ["what lies in it", [95, 95], [110, 110], [R1]],
    ["several things", [95, 110], [135, 95], [R2, R1]],
    ["nothing that is only half in it", [95, 100], [110, 110], []],
    ["also what it touches, from right to left", [110, 110], [95, 100], [R1]],
    ["a wire that it touches", [61, 85], [55, 75], [WIRE]],
    ["a wire with its name", [45, 75], [65, 85], [WIRE, LABEL]],
  ])("takes %s", async (_, from, to, expected) => {
    const { fake, mouse } = await openPage();
    await mouse.click(AT_R2, R2);
    await mouse.drag(from, to);
    expect(selected()).toEqual(expected);
    expect(sentSteps(fake)).toEqual([]);
  });
});

describe("T-CIRCUITUI-01: the keys and buttons for what is selected", () => {
  it.each([
    ["r", "Turn", { turn: 90, mirrored: false }],
    ["x", "Mirror", { turn: 0, mirrored: true }],
  ])("%s changes several things around their middle", async (name, label, content) => {
    const { fake, renderer } = await openPage();
    await click(renderer, R1);
    await click(renderer, R2, { shiftKey: true });
    await key(name);
    const expected = [move([R1, R2], [0, 0], { ...content, around: [114.3, 101.6] })];
    expect(sentSteps(fake)).toEqual([expected]);
    await submit(label);
    expect(sentSteps(fake)).toEqual([expected, expected]);
    expect(sentLabels(fake)).toEqual([label, label]);
  });

  it("the arrows move by one step of the grid, and without a selection the page", async () => {
    const { fake, renderer } = await openPage();
    await key("ArrowRight");
    expect(renderer.last("pan")).toEqual([24, 0]);
    await click(renderer, R1);
    await key("ArrowRight");
    await key("ArrowUp");
    expect(sentSteps(fake)).toEqual([[move([R1], [1.27, 0])], [move([R1], [0, 1.27])]]);
    expect(renderer.count("pan")).toBe(1);
  });

  it.each(["key", "button"])("Delete takes away everything at once, by %s", async (way) => {
    const { fake, renderer } = await openPage();
    await click(renderer, R1);
    await click(renderer, WIRE, { shiftKey: true });
    await click(renderer, LABEL, { shiftKey: true });
    if (way === "key") await key("Delete");
    else await submit("Delete");
    expect(sentSteps(fake)).toEqual([[{ type: "delete", items: [R1, WIRE, LABEL] }]]);
    expect(sentLabels(fake)).toEqual(["Delete"]);
    expect(selected()).toEqual([]);
    await act(undo);
    expect(shownCircuit().components).toHaveLength(3);
  });

  it("there is nothing to do for them without a selection", async () => {
    const { fake } = await openPage();
    for (const name of ["m", "r", "x", "Delete"]) await key(name);
    const isUsable = (label: string) => !screen.getByRole<HTMLButtonElement>("button", { name: label }).disabled;
    expect(["Move", "Turn", "Mirror", "Delete"].filter(isUsable)).toEqual([]);
    expect(sentSteps(fake)).toEqual([]);
  });
});

describe("T-CIRCUITUI-01: until the session has answered", () => {
  it("what was dropped stays where it is, and goes in the frame that shows the change", async () => {
    const { fake, renderer, mouse } = await openPage();
    const answer = holdBackScenes(fake);
    await mouse.drag(AT_R1, [106.7, 101.6], R1);
    await settle();
    expect(sentSteps(fake)).toHaveLength(1);
    expect(renderer.preview).toEqual(piecesOf(ITEMS.r1));
    expect(renderer.last("placePreview")).toEqual([5.08, 0, 0, false, ...AT_R1]);

    await answer();
    expect(renderer.preview).toBeUndefined();
    const names = renderer.names();
    const update = names.lastIndexOf("update");
    expect(names.slice(update, names.indexOf("render", update))).toContain("clearPreview");
  });

  it("nothing is drawn as done: a refusal puts everything back, says why, and leaves the tool ready", async () => {
    const { fake, renderer, mouse } = await openPage();
    fake.refuse("change_draft", { code: "INVALID_ARGS", message: "there is no room for the wire of R1.2" });
    await mouse.drag(AT_R1, [106.7, 101.6], R1);
    expect(renderer.preview).toBeUndefined();
    expect(screen.getByRole("alert").textContent).toBe("There is no room for the wire of R1.2.");
    expect(placeOfR1()).toEqual(AT_R1);
    expect(selected()).toEqual([R1]);

    fake.off("change_draft");
    await mouse.drag(AT_R1, [106.7, 101.6], R1);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(placeOfR1()).toEqual([106.68, 101.6]);
  });

  it("a second change can follow, and each one waits for its own picture", async () => {
    const { fake, renderer, mouse } = await openPage();
    const answer = holdBack(fake, "change_draft", ({ steps }) =>
      fake.draft("user", ITEMS.circuit, steps as CircuitStep[], "Move"),
    );
    await mouse.drag(AT_R1, [106.7, 101.6], R1);
    mouse.press(AT_R2, R2);
    mouse.pull([132.1, 101.6]);
    expect(renderer.preview).toEqual(piecesOf(ITEMS.r1));
    await answer();
    await settle();
    expect(renderer.preview).toEqual(piecesOf(ITEMS.r2));
    await mouse.release([132.1, 101.6]);
    await answer();
    await settle();
    expect(renderer.preview).toBeUndefined();
    expect(sentSteps(fake)).toEqual([[move([R1], [5.08, 0])], [move([R2], [5.08, 0])]]);
  });
});

describe("T-CIRCUITUI-01: a change by an agent in the middle of a drag", () => {
  it("does not take away what is being moved", async () => {
    const { fake, renderer, mouse } = await openPage();
    mouse.press(AT_R1, R1);
    mouse.pull([106.7, 101.6]);
    await draftAs(fake, "agent", [{ type: "delete", items: [LABEL] }]);
    expect(renderer.preview).toEqual(piecesOf(ITEMS.r1));
    mouse.pull([106.7, 104.2]);
    await mouse.release([106.7, 104.2]);
    expect(sentSteps(fake)).toEqual([[move([R1], [5.08, 2.54])]]);
  });

  it("lets go of what was deleted, and says so", async () => {
    const { fake, renderer, mouse } = await openPage();
    mouse.press(AT_R1, R1);
    mouse.pull([106.7, 101.6]);
    await draftAs(fake, "agent", [{ type: "delete", items: [R1] }]);
    expect(renderer.preview).toBeUndefined();
    expect(screen.getByRole("alert").textContent).toBe("What you were moving was deleted meanwhile.");
    await mouse.release([106.7, 104.2]);
    expect(sentSteps(fake)).toEqual([]);
  });

  it("keeps the rest when only a part of it was deleted", async () => {
    const { fake, renderer, mouse } = await openPage();
    await click(renderer, R1);
    await click(renderer, R2, { shiftKey: true });
    mouse.press(AT_R2, R2);
    mouse.pull([132.1, 101.6]);
    await draftAs(fake, "agent", [{ type: "delete", items: [R1] }]);
    expect(renderer.preview).toEqual(piecesOf(ITEMS.r2));
    expect(screen.getByRole("alert").textContent).toBe("A part of what you are moving was deleted meanwhile.");
    await mouse.release([132.1, 101.6]);
    expect(sentSteps(fake)).toEqual([[move([R2], [5.08, 0])]]);
  });
});

it("moving is over when another page is opened", async () => {
  const { fake, renderer, mouse } = await openPage();
  await mouse.click(AT_R1, R1);
  await key("m");
  press("Power");
  await settle();
  expect(renderer.preview).toBeUndefined();
  await mouse.click([50, 50]);
  expect(sentSteps(fake)).toEqual([]);
  expect(facts()).toEqual([]);
});
