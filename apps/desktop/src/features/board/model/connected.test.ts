import { describe, expect, it } from "vitest";

import { board, electronics, ITEMS, placement } from "../../../../test/support/electronics";
import { sampleProject } from "../../../dev/sample";
import type { Board, Project, Track, Via } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { connectedCopper } from "./connected";

const track = (id: string, from: Vec2, to: Vec2, content: Partial<Track> = {}): Track => ({
  id,
  net: "LED",
  layer: "F.Cu",
  width: 0.25,
  from,
  to,
  ...content,
});
const via = (id: string, at: Vec2, content: Partial<Via> = {}): Via => ({
  id,
  net: "LED",
  at,
  diameter: 0.6,
  hole: 0.3,
  rings: "all",
  from: "F.Cu",
  to: "B.Cu",
  ...content,
});

const grownFrom = (seeds: string[], content: Partial<Board>): string[] => {
  const project: Project = { ...sampleProject(), ...electronics() };
  const names = connectedCopper(project, board(ITEMS.board, "Board", { circuit: ITEMS.circuit, ...content }), seeds);
  return names.toSorted();
};

describe("copper that hangs together", () => {
  it("is followed from piece to piece and through vias, but only on its own net", () => {
    const tracks = [
      track("a", [0, 0], [5, 0]),
      track("b", [5, 0], [5, 5]),
      track("c", [5, 5], [9, 5], { layer: "B.Cu" }),
      track("over", [5, 5], [5, 9], { net: "GND" }),
      track("far", [20, 0], [25, 0]),
    ];
    expect(grownFrom(["track:a"], { tracks, vias: [via("v", [5, 5])] })).toEqual(["track:a", "track:b", "track:c", "via:v"]);
  });

  it("needs a via to get to another layer", () => {
    const tracks = [track("a", [0, 0], [5, 0]), track("b", [5, 0], [5, 5], { layer: "B.Cu" })];
    expect(grownFrom(["track:a"], { tracks })).toEqual(["track:a"]);
    expect(grownFrom(["track:a"], { tracks, copper_layers: 4, vias: [via("v", [5, 0], { from: "In1.Cu" })] })).toEqual([
      "track:a",
    ]);
  });

  it("also goes on where a piece ends in the middle of another one", () => {
    const tracks = [track("a", [0, 0], [10, 0]), track("b", [4, 0.1], [4, 5]), track("c", [6, 0.2], [6, 5])];
    expect(grownFrom(["track:b"], { tracks })).toEqual(["track:a", "track:b"]);
  });

  it("ends at the next pads", () => {
    // The pads of the resistor lie at (9.2, 10) and (10.8, 10), or at (10, 9.2) and (10, 10.8) when it is turned.
    const tracks = [track("a", [0, 10], [9.2, 10]), track("b", [9.2, 10], [9.2, 20]), track("c", [10, 9.2], [10, 0])];
    const all = { tracks: [...tracks, track("d", [10, 0], [10, 9.3])] };
    expect(grownFrom(["track:a"], { ...all, placements: [placement(ITEMS.r1, 10, 10)] })).toEqual(["track:a"]);
    const turned = placement(ITEMS.r1, 10, 10, { angle: 90 });
    expect(grownFrom(["track:a"], { ...all, placements: [turned] })).toEqual(["track:a", "track:b"]);
    expect(grownFrom(["track:c"], { ...all, placements: [turned] })).toEqual(["track:c", "track:d"]);
  });

  it("goes past a pad on the other side of the board", () => {
    const tracks = [track("a", [0, 10], [9.2, 10]), track("b", [9.2, 10], [9.2, 20])];
    const placements = [placement(ITEMS.r1, 10, 10, { side: "back" })];
    expect(grownFrom(["track:a"], { tracks, placements })).toEqual(["track:a", "track:b"]);
  });
});
