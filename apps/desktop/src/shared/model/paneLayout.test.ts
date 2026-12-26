import { describe, expect, it } from "vitest";

import { arrange, neighbourOf, type PaneLayout, panesIn, withoutPane, withPane, withShare } from "./paneLayout";

/** Pane 1 on the left, 2 above 3 on the right. */
const NESTED = withPane(withPane(1, 1, "row", 2), 2, "column", 3);

const roomsOf = (layout: PaneLayout) =>
  Object.fromEntries(
    arrange(layout).panes.map(({ id, room: { left, top, width, height } }) => [id, [left, top, width, height]]),
  );

describe("T-SHELL-12 the layout of panes", () => {
  it("gives a new pane half of the room of the one it was split from", () => {
    expect(roomsOf(1)).toEqual({ 1: [0, 0, 1, 1] });
    expect(roomsOf(NESTED)).toEqual({ 1: [0, 0, 0.5, 1], 2: [0.5, 0, 0.5, 0.5], 3: [0.5, 0.5, 0.5, 0.5] });
  });

  it("keeps the order of the panes when one comes or goes", () => {
    expect(panesIn(withPane(NESTED, 1, "column", 4))).toEqual([1, 4, 2, 3]);
    expect(panesIn(withoutPane(NESTED, 2)!)).toEqual([1, 3]);
  });

  it("gives the room of a closed pane to the other side of its divider", () => {
    expect(roomsOf(withoutPane(NESTED, 3)!)).toEqual({ 1: [0, 0, 0.5, 1], 2: [0.5, 0, 0.5, 1] });
    expect(roomsOf(withoutPane(NESTED, 1)!)).toEqual({ 2: [0, 0, 1, 0.5], 3: [0, 0.5, 1, 0.5] });
    expect(withoutPane(1, 1)).toBeUndefined();
  });

  it("names a pane from the other side of the divider", () => {
    expect([1, 2, 3].map((pane) => neighbourOf(NESTED, pane))).toEqual([2, 3, 2]);
    expect(neighbourOf(1, 1)).toBeUndefined();
  });

  it("moves one divider and leaves both sides enough to be found again", () => {
    expect(roomsOf(withShare(NESTED, 3, 0.25))).toEqual({
      1: [0, 0, 0.5, 1],
      2: [0.5, 0, 0.5, 0.25],
      3: [0.5, 0.25, 0.5, 0.75],
    });
    const shareAt = (wanted: number) => arrange(withShare(NESTED, 2, wanted)).dividers[0]?.share;
    expect([shareAt(-1), shareAt(0.4), shareAt(2)]).toEqual([0.15, 0.4, 0.85]);
  });

  it("tells each divider from the others, also after panes have come and gone", () => {
    const layout = withoutPane(withPane(NESTED, 1, "row", 4), 2)!;
    expect(arrange(layout).dividers.map(({ split }) => split)).toEqual([2, 4]);
  });
});
