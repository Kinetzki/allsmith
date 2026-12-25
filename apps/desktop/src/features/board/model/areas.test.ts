import { describe, expect, it } from "vitest";

import { electronics, ITEMS, loose } from "../../../../test/support/electronics";
import { sampleProject } from "../../../dev/sample";
import type { Board } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { aroundBoard, KEEP_OUT, newArea, ringsOf, withRing } from "./areas";

const around = (content: Partial<Board>) => {
  const project = { ...sampleProject(), ...electronics() };
  const empty = { outline: { type: "none" }, placements: [], loose: [], tracks: [], vias: [], drawings: [] } as const;
  return aroundBoard(project, { ...project.boards[0]!, ...structuredClone(empty), ...content } as Board);
};

describe("the rectangle around a whole board", () => {
  it.each<[string, Partial<Board>, Vec2[] | undefined]>([
    [
      "its edge, whatever lies beyond",
      {
        outline: { type: "own", shapes: [{ type: "polygon", points: [[1, 2], [31, 2], [16, 22]] }] },
        loose: [loose(ITEMS.hole, "H1", { at: [90, 90] })],
      },
      [[1, 2], [31, 2], [31, 22], [1, 22]],
    ],
    [
      "tracks and vias in their width",
      {
        tracks: [{ id: ITEMS.track, net: null, layer: "F.Cu", width: 0.5, from: [10, 10], to: [30, 10] }],
        vias: [{ id: ITEMS.via, net: null, at: [20, 20], diameter: 0.8, hole: 0.4, from: "F.Cu", to: "B.Cu", rings: "all" }],
      },
      [[9.75, 9.75], [30.25, 9.75], [30.25, 20.4], [9.75, 20.4]],
    ],
    [
      "footprints as they are turned",
      // Its pad is 0.8 mm wide and 0.95 mm high, and a line of 1 mm begins at its middle.
      { loose: [loose(ITEMS.hole, "H1", { at: [10, 10], angle: 90 })] },
      [[9.525, 9.6], [10.475, 9.6], [10.475, 11], [9.525, 11]],
    ],
    ["nothing", {}, undefined],
  ])("goes around %s", (_, content, corners) => {
    const found = around(content);
    expect(found?.map((corner) => corner.map((mm) => Number(mm.toFixed(6))))).toEqual(corners);
  });
});

it("changes one ring of an area and leaves the others", () => {
  const outline: Vec2[] = [[0, 0], [9, 0], [9, 9]];
  const cutouts: Vec2[][] = [[[1, 1], [2, 1], [2, 2]], [[4, 4], [5, 4], [5, 5]]];
  const area = { ...newArea(KEEP_OUT, "B.Cu", outline), cutouts };
  const corners: Vec2[] = [[0, 0], [7, 0], [7, 7]];
  expect([0, 1, 2].map((ring) => ringsOf(withRing(area, ring, corners)))).toEqual([
    [corners, ...cutouts],
    [outline, corners, cutouts[1]],
    [outline, cutouts[0], corners],
  ]);
});
