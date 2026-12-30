import { turnOf, UPRIGHT } from "../../shared/flat/hold";
import { openDetails } from "../../shared/state/detailsRequest";
import { itemSelection } from "../../shared/state/itemSelection";
import { reshape } from "./areas";
import { change, move } from "./changes";
import { editor } from "./editor";
import { turnFlat } from "./look/look";
import { ringsOf } from "./model/areas";
import { connectedCopper } from "./model/connected";
import { itemsIn, meantAt } from "./model/extent";
import { middleOf, movable, removable, withParts } from "./model/handling";
import { itemOf } from "./model/items";
import { areLocked, lockEdits } from "./model/locking";
import type { OpenBoard } from "./model/open";
import { placeOfItem } from "./model/places";
import { removal } from "./model/removing";
import { showNetOf } from "./nets/show";
import { reach } from "./reaching";
import type { Shaped } from "./tools/reshape";
import type { BoardSubjects } from "./tools/select";

/** What there is to select on a board, and what becomes of it. */
export function subjectsOf(open: OpenBoard): BoardSubjects {
  const { project, board, grid } = open;
  const { selected } = itemSelection.get();
  const isLocked = areLocked(board, movable(project, board, selected));
  const hasCopper = selected.some((item) => /^(track|via):/.test(item));
  const subjects: BoardSubjects = {
    grid,
    meantAt: (spot) => meantAt(open, spot),
    movable: (items) => movable(project, board, items),
    withParts: (items) => withParts(project, board, items),
    anchorOf: (item) => placeOfItem(project, board, item),
    middleOf: (items) => middleOf(project, board, items),
    inside: (box, isTouching) => itemsIn(open, box, isTouching),
    move: ({ items, by, hold, around }, label) =>
      move(board.id, items, { around, turn: turnOf(hold), flipped: hold.mirrored, by }, label),
    removable: (items) => removable(project, board, items),
    remove: (items) => {
      const { edits, label } = removal(project, board, items);
      return change(board.id, edits, label);
    },
    open: openDetails,
    canGrab: (item) => canGrab(open, item),
    reach: (wanted) => void reach(open, wanted, subjects),
    flip: { key: "f", label: "Flip" },
    toggleLock:
      isLocked === undefined
        ? undefined
        : (items) =>
            change(board.id, lockEdits(board, movable(project, board, items), !isLocked), isLocked ? "Unlock" : "Lock"),
    connected: hasCopper ? (items) => connectedCopper(project, board, items) : undefined,
    showNetOf: (item) => void showNetOf(open, item),
    unplaced: unplacedAmong(open, selected),
    shaped: shapedIn(open, selected),
    corners: {
      grid,
      change: (corner, corners, label) => reshape(open, corner, corners, label),
      refuse: (note) => editor.set({ note }),
    },
  };
  return subjects;
}

/** The same for a time when nothing can be changed. */
export const onlyToSelect = (subjects: BoardSubjects): BoardSubjects => ({
  ...subjects,
  movable: () => [],
  removable: () => [],
  canGrab: () => false,
  toggleLock: undefined,
  unplaced: [],
  shaped: undefined,
});

/** Selects something and lets it follow the pointer over the flat picture, wherever it lies. */
export function takeUp(open: OpenBoard, item: string): void {
  turnFlat(open.board.id);
  itemSelection.set({ selected: [item], sought: null, origin: null });
  subjectsOf(open).reach({ items: [item], from: undefined, hold: UPRIGHT, isDragged: false });
}

/**
 * Tracks and vias stay where they are, and an area often covers the whole board. A drag that begins on one of them
 * rather pulls up a rectangle, unless the area is selected already.
 */
const canGrab = ({ project, board }: OpenBoard, item: string): boolean =>
  movable(project, board, [item]).length > 0 &&
  (!item.startsWith("area:") || itemSelection.get().selected.includes(item));

function shapedIn({ project, board }: OpenBoard, selected: string[]): Shaped | undefined {
  const [name, ...others] = selected;
  const item = name && others.length === 0 ? itemOf(project, board, name) : undefined;
  if (!name || item?.type !== "area") return undefined;
  return { item: name, rings: ringsOf(item.area), isCopper: item.area.kind.type === "copper" };
}

const unplacedAmong = ({ project, board }: OpenBoard, names: string[]): string[] =>
  names.filter((name) => {
    const item = itemOf(project, board, name);
    return item?.type === "component" && !item.placement;
  });
