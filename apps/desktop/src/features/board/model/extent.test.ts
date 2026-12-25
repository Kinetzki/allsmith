import { describe, expect, it } from "vitest";

import { captionsOf, electronics, ITEMS, placement } from "../../../../test/support/electronics";
import { sampleProject } from "../../../dev/sample";
import type { Area, LayerText, Placement, Project, TextPlace } from "../../../shared/contract";
import type { Box } from "../../../shared/flat/box";
import type { Spot } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";
import { itemsIn, meantAt } from "./extent";
import type { OpenBoard } from "./open";

const LAYERS = ["F.Cu", "B.Cu", "F.SilkS", "B.SilkS", "Edge.Cuts"];
const AREA: Area = {
  id: ITEMS.area,
  name: "",
  layers: ["B.Cu"],
  outline: [[30, 5], [45, 5], [45, 20]],
  cutouts: [],
  kind: { type: "keepout", forbids: { tracks: true, vias: true, pads: true, areas: true, components: true } },
};

/** The board of the sample with R1 lying at (40, 25) and an area, by how much of it is seen. */
function openWith(layers = LAYERS, r1: Partial<Placement> = {}): OpenBoard {
  const project: Project = { ...sampleProject(), ...electronics() };
  const board = { ...project.boards[0]!, areas: [AREA], placements: [placement(ITEMS.r1, 40, 25, r1)] };
  return { project, board, view: { layers, top: "F.Cu", open_connections: true }, grid: 0.1, trackWidth: null };
}

const TITLE = `text:${ITEMS.title}`;

/** The text of the sample stands at (25, 28) and is about 12.6 mm long. */
function withTitle(content: Partial<LayerText>, style: Partial<TextPlace["style"]>): OpenBoard {
  const open = openWith();
  const texts = open.board.texts.map(({ id, text }) => {
    const place = { ...text.place, style: { ...text.place.style, ...style } };
    return { id, text: { ...text, place, ...content } };
  });
  return { ...open, board: { ...open.board, texts } };
}

const within = (box: Box, isTouching: boolean, layers = LAYERS): string[] =>
  itemsIn(openWith(layers), box, isTouching).map((item) => item.split(":")[0] ?? "");

describe("what a rectangle on a board selects", () => {
  it.each<[string, Box, boolean, string[]]>([
    ["everything in it", { min: [-1, -1], max: [51, 31] }, false, ["component", "loose", "track", "via", "area", "text"]],
    // The pads end 1.2 mm to each side of the middle, and 0.475 mm above and below it.
    ["a footprint with all of its pads", { min: [38.8, 24.5], max: [41.2, 25.5] }, false, ["component"]],
    ["no footprint that sticks out", { min: [38.9, 24.5], max: [41.2, 25.5] }, false, []],
    ["a footprint that it touches", { min: [41, 25.2], max: [42, 26] }, true, ["component"]],
    ["a track that passes through", { min: [11, 11.2], max: [11.4, 11.6] }, true, ["track"]],
    ["no track that passes by", { min: [10, 13], max: [11, 14] }, true, []],
    ["a via at its edge", { min: [20.3, 9], max: [21, 11] }, true, ["via"]],
    ["an area at its edge", { min: [35, 4], max: [36, 6] }, true, ["area"]],
    ["no area from the middle of it", { min: [40, 8], max: [42, 10] }, true, []],
    ["a text that it touches", { min: [24, 27.9], max: [24.2, 28.1] }, true, ["text"]],
  ])("is %s", (_, box, isTouching, expected) => {
    expect(within(box, isTouching)).toEqual(expected);
  });

  it("is a text on the back where it is seen from the front", () => {
    const open = withTitle({ layer: "B.SilkS" }, { horizontal: "left" });
    const [left, right]: Box[] = [
      { min: [10, 27], max: [25.1, 29] },
      { min: [24.9, 27], max: [40, 29] },
    ];
    expect([left, right].map((box) => box && itemsIn(open, box, false))).toEqual([[TITLE], []]);
  });

  it("is nothing on a hidden layer", () => {
    const all: Box = { min: [-1, -1], max: [51, 31] };
    expect(within(all, false, ["B.Cu"])).toEqual(["loose", "via", "area"]);
    expect(within(all, false, ["F.SilkS", "Dwgs.User"])).toEqual(["component", "text", "drawing"]);
  });
});

describe("T-BOARDUI-08: a click on a board", () => {
  const R1 = `component:${ITEMS.r1}`;
  const [REFERENCE = "", VALUE = ""] = captionsOf(R1);
  const COPPER = `area:${ITEMS.area}`;
  const BOTH = [undefined, COPPER];
  const spot = (at: Vec2, item?: string): Spot => ({ at, item, perPixel: 0.1 });
  /** The footprint has both 1.5 mm from its middle, and they are 1.27 mm high. */
  const text = (at: Vec2, content: Partial<TextPlace> = {}, size = 1.27): TextPlace => ({
    at,
    angle: 0,
    style: { size: [size, size], pen: 0.15, italic: false, horizontal: "center", vertical: "center" },
    hidden: false,
    ...content,
  });

  it.each<[string, Vec2, Partial<Placement>, string | undefined]>([
    ["between the pads of a footprint", [40, 25], {}, R1],
    ["beside the pads", [40, 25.6], {}, undefined],
    // Turned by 45 degrees, it reaches from the lower left to the upper right.
    ["along a footprint that is turned", [40.8, 25.8], { angle: 45 }, R1],
    ["across a footprint that is turned", [40.8, 24.2], { angle: 45 }, undefined],
    ["between the pads of a footprint on the back", [40, 25], { side: "back" }, R1],
    ["between the letters of a reference", [40, 26.5], {}, REFERENCE],
    ["past its last letter", [41.3, 26.5], {}, undefined],
    // Half a turn puts it below the footprint, and on the back it is there without one.
    ["between its letters when the footprint is turned", [40, 23.5], { angle: 180 }, REFERENCE],
    ["between its letters on the back", [40.9, 23.5], { side: "back" }, REFERENCE],
    ["between its letters where it was moved to", [44, 26], { reference_text: text([4, 1]) }, REFERENCE],
    ["where it was before that", [40, 26.5], { reference_text: text([4, 1]) }, undefined],
    ["along it when it is turned", [44, 27], { reference_text: text([4, 1], { angle: 90 }) }, REFERENCE],
    ["across it when it is turned", [45, 26], { reference_text: text([4, 1], { angle: 90 }) }, undefined],
    ["between the letters of a hidden one", [40, 26.5], { reference_text: text([0, 1.5], { hidden: true }) }, undefined],
    ["between the letters of a value on a hidden layer", [40, 23.5], {}, undefined],
    ["between the letters of a small text over a footprint", [40, 25], { reference_text: text([0, 0], {}, 0.3) }, REFERENCE],
    ["beside a small text over a footprint", [40.5, 25], { reference_text: text([0, 0], {}, 0.3) }, R1],
    ["between the pads of a footprint below a larger text", [40, 25], { reference_text: text([0, 0], {}, 3) }, R1],
  ])("T-BOARDUI-08 %s is meant for what lies around it, or for the area below", (_, at, r1, expected) => {
    const open = openWith(LAYERS, r1);
    expect(BOTH.map((item) => meantAt(open, spot(at, item)))).toEqual([expected, expected ?? COPPER]);
  });

  it.each<[string, Vec2, Partial<LayerText>, Partial<TextPlace["style"]>, string | undefined]>([
    ["on the front", [28, 28], {}, { horizontal: "left" }, TITLE],
    ["before the first letter", [22, 28], {}, { horizontal: "left" }, undefined],
    ["on the back, where it is read from behind", [22, 28], { layer: "B.SilkS" }, { horizontal: "left" }, TITLE],
    ["before the first letter on the back", [28, 28], { layer: "B.SilkS" }, { horizontal: "left" }, undefined],
    ["on a hidden layer", [28, 28], { layer: "F.Fab" }, { horizontal: "left" }, undefined],
    ["in its second line", [25, 26.5], { text: "Blinker\n1.0" }, { vertical: "top" }, TITLE],
  ])("T-BOARDUI-08 finds a text %s", (_, at, content, style, expected) => {
    expect(meantAt(withTitle(content, style), spot(at, COPPER))).toBe(expected ?? COPPER);
  });

  it("T-BOARDUI-08 is meant for what is drawn there, unless that is an area", () => {
    const drawn = [`track:${ITEMS.track}`, `pad:${R1}:0`, VALUE];
    expect(drawn.map((item) => meantAt(openWith(), spot([40, 25], item)))).toEqual(drawn);
  });

  it("T-BOARDUI-08 is meant for an area that is smaller than the footprint around it", () => {
    const open = openWith();
    const small: Area = { ...AREA, outline: [[39.8, 24.8], [40.2, 24.8], [40.2, 25.2]] };
    const covered = { ...open, board: { ...open.board, areas: [small] } };
    expect(BOTH.map((item) => meantAt(covered, spot([40, 25], item)))).toEqual([R1, COPPER]);
  });

  it("T-BOARDUI-08 finds no footprint of which no layer is shown", () => {
    expect(meantAt(openWith(["B.Cu"]), spot([40, 25]))).toBeUndefined();
    expect(meantAt(openWith(["B.Cu"], { side: "back" }), spot([40, 25]))).toBe(R1);
  });
});
