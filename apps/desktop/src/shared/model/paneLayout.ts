/** Never given to a second pane, not even after the first is closed. */
export type PaneId = number;
/** Whether two sides lie beside each other or one above the other. */
export type Direction = "row" | "column";

/** Room that two sides share. */
interface Split {
  /** The pane that it was made for. */
  id: PaneId;
  direction: Direction;
  /** How much of the room the first side has, from 0 to 1. */
  share: number;
  sides: [PaneLayout, PaneLayout];
}

export type PaneLayout = PaneId | Split;

/** In parts of everything there is, from 0 to 1. */
export interface Room {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface Divider extends Pick<Split, "direction" | "share"> {
  split: PaneId;
  /** What both sides have together. */
  room: Room;
}

export interface Arrangement {
  panes: { id: PaneId; room: Room }[];
  dividers: Divider[];
}

const SMALLEST_SHARE = 0.15;
export const EVERYTHING: Room = { left: 0, top: 0, width: 1, height: 1 };

/** Leaves each side of a divider enough to be found again. */
export const withinReach = (share: number): number => Math.min(Math.max(share, SMALLEST_SHARE), 1 - SMALLEST_SHARE);

export const panesIn = (layout: PaneLayout): PaneId[] =>
  typeof layout === "number" ? [layout] : layout.sides.flatMap(panesIn);

/** Gives half of a pane's room to a new one, to the right of it or below it. */
export function withPane(layout: PaneLayout, beside: PaneId, direction: Direction, added: PaneId): PaneLayout {
  if (layout === beside) return { id: added, direction, share: 0.5, sides: [beside, added] };
  if (typeof layout === "number") return layout;
  const [first, second] = layout.sides;
  return { ...layout, sides: [withPane(first, beside, direction, added), withPane(second, beside, direction, added)] };
}

/** Gives the room of a pane to the other side of its divider. Nothing is left without the last one. */
export function withoutPane(layout: PaneLayout, closed: PaneId): PaneLayout | undefined {
  if (typeof layout === "number") return layout === closed ? undefined : layout;
  const [first, second] = layout.sides.map((side) => withoutPane(side, closed));
  if (first === undefined || second === undefined) return first ?? second;
  return { ...layout, sides: [first, second] };
}

/** A pane on the other side of its divider, unless it is the only one. */
export function neighbourOf(layout: PaneLayout, pane: PaneId): PaneId | undefined {
  if (typeof layout === "number") return undefined;
  const [first, second] = layout.sides;
  if (first === pane) return panesIn(second)[0];
  if (second === pane) return panesIn(first)[0];
  return neighbourOf(first, pane) ?? neighbourOf(second, pane);
}

/** Moves a divider as far as it goes. */
export function withShare(layout: PaneLayout, split: PaneId, share: number): PaneLayout {
  if (typeof layout === "number") return layout;
  if (layout.id === split) return { ...layout, share: withinReach(share) };
  const [first, second] = layout.sides;
  return { ...layout, sides: [withShare(first, split, share), withShare(second, split, share)] };
}

/** Where everything goes. The panes keep their order when others come and go. */
export function arrange(layout: PaneLayout, room = EVERYTHING): Arrangement {
  if (typeof layout === "number") return { panes: [{ id: layout, room }], dividers: [] };
  const { id: split, direction, share, sides } = layout;
  const { left, top, width, height } = room;
  const [first, second] =
    direction === "row"
      ? [
          { ...room, width: width * share },
          { ...room, left: left + width * share, width: width * (1 - share) },
        ]
      : [
          { ...room, height: height * share },
          { ...room, top: top + height * share, height: height * (1 - share) },
        ];
  const one = arrange(sides[0], first);
  const other = arrange(sides[1], second);
  return {
    panes: [...one.panes, ...other.panes],
    dividers: [{ split, direction, share, room }, ...one.dividers, ...other.dividers],
  };
}
