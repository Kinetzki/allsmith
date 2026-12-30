import { act, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { letRouterWork, openPage } from "../../../test/support/circuitPage";
import { sentLabels, sentSteps, shownCircuit } from "../../../test/support/drawing";
import { captionsOf, ITEMS } from "../../../test/support/electronics";
import { click, picture } from "../../../test/support/flat";
import { submit } from "../../../test/support/form";
import { AT_R1 } from "../../../test/support/handling";
import { key } from "../../../test/support/mouse";
import { settle } from "../../../test/support/open";
import type { CircuitStep } from "../../shared/contract";
import type { Vec2 } from "../../shared/geometry/vector";
import { undo } from "../../shared/state/session";

const R1 = `unit:${ITEMS.r1}:1`;
const WIRE = `wire:${ITEMS.wire}`;
const NAME_OF_R1 = `reference:${ITEMS.r1}:1`;

/** What the picture has names for of R1. */
const PIECES = [R1, `pin:${ITEMS.r1}:1`, `pin:${ITEMS.r1}:2`, ...captionsOf(`${ITEMS.r1}:1`)];

const duplicate = (items: string[], by: Vec2, content: object = {}): CircuitStep => ({
  type: "duplicate",
  items,
  by,
  turn: 0,
  mirrored: false,
  ...content,
});

const copyKey = () => key("d", { ctrlKey: true });
const button = () => screen.getByRole<HTMLButtonElement>("button", { name: "Duplicate" });
/** The components in the order in which they came, with their places. */
const standing = () => shownCircuit().components.map(({ reference, units }) => [reference, units[0]?.at]);

describe("T-CIRCUITUI-31 duplicating a block", () => {
  it("T-CIRCUITUI-31 hangs the copies at the pointer until the click, and each is one step that can be undone", async () => {
    const { fake, renderer, mouse } = await openPage();
    await mouse.click(AT_R1, R1);
    await copyKey();
    mouse.move([111.8, 101.6]);
    expect([renderer.copied, renderer.preview]).toEqual([PIECES, undefined]);
    expect(renderer.last("placePreview")).toEqual([10.16, 0, 0, false, ...AT_R1]);
    expect(picture().textContent).toContain("Click where each copy goes.");
    expect(sentSteps(fake)).toEqual([]);

    const before = standing();
    await mouse.click([111.8, 104.2]);
    expect([sentSteps(fake), sentLabels(fake)]).toEqual([[[duplicate([R1], [10.16, 2.54])]], ["Duplicate"]]);
    expect(standing()).toEqual([...before, ["R3", [111.76, 104.14]]]);
    await act(undo);
    expect(standing()).toEqual(before);
  });

  it("T-CIRCUITUI-31 goes on with another copy after each click, until Escape", async () => {
    const { fake, renderer, mouse } = await openPage();
    await mouse.click(AT_R1, R1);
    await copyKey();
    await mouse.click([111.8, 101.6]);
    await mouse.click([121.9, 101.6]);
    expect(sentSteps(fake)).toEqual([[duplicate([R1], [10.16, 0])], [duplicate([R1], [20.32, 0])]]);
    expect(renderer.copied).toEqual(PIECES);
    await key("Escape");
    expect(renderer.copied).toBeUndefined();
    await mouse.click([140, 140]);
    expect(sentSteps(fake)).toHaveLength(2);
    expect(standing().slice(-2)).toEqual([["R3", [111.76, 101.6]], ["R4", [121.92, 101.6]]]);
  });

  it("T-CIRCUITUI-31 takes everything that is selected, turned with R", async () => {
    const { fake, renderer, mouse } = await openPage();
    await click(renderer, R1);
    await click(renderer, WIRE, { shiftKey: true });
    await submit("Duplicate");
    await key("r");
    await mouse.click([101.6, 111.8]);
    const [[step] = []] = sentSteps(fake);
    expect(step).toMatchObject({ type: "duplicate", items: [R1, WIRE], turn: 90, mirrored: false });
    expect(step).toHaveProperty("around");
  });

  it("T-CIRCUITUI-31 is not offered for the text of a component alone, or while the board is routed", async () => {
    const { fake, renderer } = await openPage();
    expect(button().disabled).toBe(true);
    await click(renderer, NAME_OF_R1);
    expect(button().disabled).toBe(true);
    await click(renderer, R1);
    expect(button().disabled).toBe(false);
    await letRouterWork(fake);
    expect(button().disabled).toBe(true);
  });

  it("T-CIRCUITUI-31 says why a copy cannot go there, and keeps it in the hand", async () => {
    const { fake, renderer, mouse } = await openPage();
    await mouse.click(AT_R1, R1);
    await copyKey();
    fake.refuse("change_draft", { code: "INVALID_ARGS", message: "steps[0].by: the copy of R1.1 would touch R2.1" });
    await mouse.click([111.8, 101.6]);
    await settle();
    expect(screen.getByText(/the copy of R1.1 would touch R2.1/i)).toBeDefined();
    expect(renderer.copied).toEqual(PIECES);
  });
});
