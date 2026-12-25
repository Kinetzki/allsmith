import { describe, expect, it } from "vitest";

import { electronics, ITEMS, placement } from "../../../../test/support/electronics";
import { sampleProject } from "../../../dev/sample";
import type { Area, Placement, Project } from "../../../shared/contract";
import type { Box } from "../../../shared/flat/box";
import { footprintAround, itemsIn } from "./extent";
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

  it("is nothing on a hidden layer", () => {
    const all: Box = { min: [-1, -1], max: [51, 31] };
    expect(within(all, false, ["B.Cu"])).toEqual(["loose", "via", "area"]);
    expect(within(all, false, ["F.SilkS", "Dwgs.User"])).toEqual(["component", "text", "drawing"]);
  });
});

describe("the footprint around a place", () => {
  const R1 = `component:${ITEMS.r1}`;

  it.each<[string, [number, number], Partial<Placement>, string | undefined]>([
    ["between its pads", [40, 25], {}, R1],
    ["beside it", [40, 25.6], {}, undefined],
    // Turned by 45 degrees, it reaches from the lower left to the upper right.
    ["along it when it is turned", [40.8, 25.8], { angle: 45 }, R1],
    ["across it when it is turned", [40.8, 24.2], { angle: 45 }, undefined],
    ["on the other side of the board", [40, 25], { side: "back" }, R1],
  ])("is found %s", (_, at, r1, expected) => {
    expect(footprintAround(openWith(LAYERS, r1), at)).toBe(expected);
  });

  it("does not count when none of its layers is shown", () => {
    expect(footprintAround(openWith(["B.Cu"]), [40, 25])).toBeUndefined();
    expect(footprintAround(openWith(["B.Cu"], { side: "back" }), [40, 25])).toBe(R1);
  });
});
