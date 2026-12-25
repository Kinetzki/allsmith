import { turnOf } from "../../shared/flat/hold";
import type { Subjects } from "../../shared/flat/selecting";
import { openDetails } from "../../shared/state/detailsRequest";
import { change } from "./changes";
import { anchorsOf, middleOf, movable, withPins } from "./model/anchors";
import { itemsIn } from "./model/extent";
import { GRID, type OpenPage } from "./model/open";

/** What there is to select on a page, and what becomes of it. */
export const subjectsOf = (open: OpenPage): Subjects => ({
  grid: GRID,
  movable: (items) => movable(open, items),
  withParts: (items) => withPins(open, items),
  anchorOf: (item) => anchorsOf(open, item)[0],
  middleOf: (items) => middleOf(open, items),
  inside: (box, isTouching) => itemsIn(open, box, isTouching),
  move: ({ items, by, hold, around }, label) => {
    const isTurned = hold.degrees !== 0 || hold.mirrored;
    const step = { type: "move", items, by, turn: turnOf(hold), mirrored: hold.mirrored } as const;
    return change(open.circuit.id, [{ ...step, around: isTurned ? around : null }], label);
  },
  removable: (items) => items.filter((item) => !item.startsWith("pin:")),
  remove: (items) => change(open.circuit.id, [{ type: "delete", items }], "Delete"),
  open: openDetails,
});

/** The same for a time when nothing can be changed. */
export const onlyToSelect = (subjects: Subjects): Subjects => ({
  ...subjects,
  movable: () => [],
  removable: () => [],
  canGrab: () => false,
});
