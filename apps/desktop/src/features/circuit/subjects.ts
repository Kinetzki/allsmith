import { turnOf } from "../../shared/flat/hold";
import type { Subjects } from "../../shared/flat/selecting";
import { openDetails } from "../../shared/state/detailsRequest";
import { change } from "./changes";
import { anchorsOf, middleOf, movable, withoutFollowing, withParts } from "./model/anchors";
import { itemsIn, meantAt } from "./model/extent";
import { itemOf } from "./model/items";
import { GRID, type OpenPage } from "./model/open";

/** What there is to select on a page, and what becomes of it. */
export const subjectsOf = (open: OpenPage): Subjects => ({
  grid: GRID,
  meantAt: (spot) => meantAt(open, spot),
  movable: (items) => movable(open, items),
  withParts: (items) => withParts(open, items),
  anchorOf: (item) => anchorsOf(open, item)[0],
  middleOf: (items) => middleOf(open, items),
  inside: (box, isTouching) => itemsIn(open, box, isTouching),
  move: ({ items, by, hold, around }, label) => {
    const isTurned = hold.degrees !== 0 || hold.mirrored;
    const step = { type: "move", items, by, turn: turnOf(hold), mirrored: hold.mirrored } as const;
    return change(open.circuit.id, [{ ...step, around: isTurned ? around : null }], label);
  },
  // The text of a component is no thing of its own.
  copyable: (items) => items.filter((item) => itemOf(open, item)?.type !== "caption"),
  duplicate: ({ items, by, hold, around }) => {
    const isTurned = hold.degrees !== 0 || hold.mirrored;
    const step = { type: "duplicate", items, by, turn: turnOf(hold), mirrored: hold.mirrored } as const;
    return change(open.circuit.id, [{ ...step, ...(isTurned && { around }) }], "Duplicate");
  },
  removable: (items) => withoutFollowing(open, items.filter((item) => !item.startsWith("pin:"))),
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
