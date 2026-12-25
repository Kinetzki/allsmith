import type { Board, ChangedItem, Lifted, LooseLine, Motion, Point, Project, Shape } from "../shared/contract";
import { pointsOf } from "../shared/flat/shapes";
import { distance2 } from "../shared/geometry/vector";
import { PLACE_OF, placedAt } from "../shared/model/captions";
import { isLocked, nameOf, referenceOf } from "./boardEdits";
import { isCaption } from "./captions";
import { find } from "./lists";
import { placed, rounded } from "./nets";
import { padsOn, standOf } from "./pads";
import { refusal } from "./refusal";
import { onBoard, onOtherSide, type Stand, standingOn } from "./standing";

/** Moves things on a board as the app does: turned around a place, then turned over there, then moved. */
export function moveOnBoard(project: Project, id: string, items: string[], motion: Motion): ChangedItem[] {
  const board = find(project.boards, id);
  for (const item of new Set(items)) {
    placeOf(project, board, item);
    move(project, board, item, motion);
  }
  return [{ type: "board", id }];
}

export const changesNothing = ({ turn, flipped, by }: Motion): boolean => turn === 0 && !flipped && by.every((way) => way === 0);

/** What the window asks when something is picked up. Only the next pad of the same net is found for each pad. */
export function liftedFrom(project: Project, id: string, items: string[]): Lifted {
  const board = find(project.boards, id);
  const places = [...new Set(items)].map((item) => placeOf(project, board, item));
  const [at] = places;
  if (!at) throw refusal("INVALID_ARGS", "nothing is named that could be moved");
  const middle = ([0, 1] as const).map((axis) => {
    const along = places.map((place) => place[axis]);
    return rounded((Math.min(...along) + Math.max(...along)) / 2);
  });
  return { at, middle: [middle[0] ?? 0, middle[1] ?? 0], lines: openLines(project, board, items) };
}

function placeOf(project: Project, board: Board, item: string): Point {
  const [type, id = ""] = item.split(":");
  switch (type) {
    case "component": {
      const placement = board.placements.find(({ component }) => component === id);
      if (placement?.locked) throw isLocked(referenceOf(project, board, id));
      return standOf(project, board, id).at;
    }
    case "loose": {
      const loose = find(board.loose, id);
      if (loose.locked) throw isLocked(nameOf(loose));
      return loose.at;
    }
    case "area":
      return find(board.areas, id).outline[0] ?? [0, 0];
    case "text":
      return find(board.texts, id).text.place.at;
    case "drawing": {
      const { shape } = find(board.drawings, id).drawing;
      return shape.type === "circle" ? shape.center : (pointsOf(shape)[0] ?? [0, 0]);
    }
    default: {
      const text = captionOn(project, board, item);
      if (!text) throw refusal("INVALID_ARGS", `${type} cannot be moved`);
      return onBoard(text.stand, text.place.at);
    }
  }
}

/** The reference or value of a footprint that stands on the board, which moves without it. */
function captionOn(project: Project, board: Board, item: string) {
  const [caption, ...owner] = item.split(":");
  const standing = standingOn(project, board).find(({ name }) => name === owner.join(":"));
  if (!isCaption(caption) || !standing?.footprint) return undefined;
  const stand = [...board.placements, ...board.loose].find((one) => one === standing.stand);
  const field = PLACE_OF[caption];
  return stand && { caption, stand, place: stand[field] ?? standing.footprint[field].place };
}

function move(project: Project, board: Board, item: string, motion: Motion): void {
  const [type, id = ""] = item.split(":");
  const { turn, flipped } = motion;
  const isMeant = (one: { id: string }) => one.id === id;
  const to = (point: Point) => moved(motion, point);
  const side = (layer: string) => (flipped ? onOtherSide(layer) : layer);
  const stand = ({ at, angle, side }: Stand): Stand => ({
    at: to(at),
    angle: toAngle(flipped ? 180 - angle - turn : angle + turn),
    side: flipped === (side === "front") ? "back" : "front",
  });
  const text = captionOn(project, board, item);
  if (text) {
    if (flipped) throw refusal("INVALID_ARGS", "the reference or value of a component changes its side only together with it");
    const { caption, stand: owner, place } = text;
    const at = fromBoard(owner, to(onBoard(owner, place.at)));
    const way = owner.side === "front" ? turn : -turn;
    Object.assign(owner, placedAt(caption, { ...place, at, angle: toAngle(place.angle + way) }));
  }
  if (type === "component") {
    const before = board.placements.find(({ component }) => component === id);
    const start = before ?? { component: id, ...standOf(project, board, id), locked: false, reference_text: null, value_text: null };
    board.placements = [...board.placements.filter((one) => one !== before), { ...start, ...stand(start) }];
  }
  board.loose = board.loose.map((loose) => (isMeant(loose) ? { ...loose, ...stand(loose) } : loose));
  for (const area of board.areas.filter(isMeant)) {
    Object.assign(area, { layers: area.layers.map(side), outline: area.outline.map(to), cutouts: area.cutouts.map((ring) => ring.map(to)) });
  }
  for (const { text } of board.texts.filter(isMeant)) {
    const angle = text.place.angle + turn;
    Object.assign(text, { layer: side(text.layer), place: { ...text.place, at: to(text.place.at), angle: toAngle(flipped ? -angle : angle) } });
  }
  for (const { drawing } of board.drawings.filter(isMeant)) {
    Object.assign(drawing, { layer: side(drawing.layer), shape: movedShape(drawing.shape, to) });
  }
}

const toAngle = (degrees: number): number => ((degrees % 360) + 360) % 360;

/** The other way around than `onBoard`. */
function fromBoard({ at, angle, side }: Stand, place: Point): Point {
  const [x, y] = onBoard({ at: [0, 0], angle: -angle, side: "front" }, [place[0] - at[0], place[1] - at[1]]);
  return [x, side === "back" ? -y : y];
}

const moved = ({ around, turn, flipped, by }: Motion, point: Point): Point =>
  placed({ at: [around[0] + by[0], around[1] + by[1]], turn, mirrored: flipped }, [point[0] - around[0], point[1] - around[1]]);

function movedShape(shape: Shape, to: (point: Point) => Point): Shape {
  switch (shape.type) {
    case "lines":
    case "polygon":
      return { ...shape, points: shape.points.map(to) };
    case "rectangle":
      return { ...shape, from: to(shape.from), to: to(shape.to) };
    case "circle":
      return { ...shape, center: to(shape.center) };
    case "arc":
      return { ...shape, start: to(shape.start), middle: to(shape.middle), end: to(shape.end) };
    case "curve": {
      const [start, first, second, end] = shape.points;
      return { ...shape, points: [to(start), to(first), to(second), to(end)] };
    }
  }
}

function openLines(project: Project, board: Board, items: string[]): LooseLine[] {
  const pads = padsOn(project, board).filter(({ net }) => net !== null);
  return pads
    .filter(({ owner }) => items.includes(owner))
    .flatMap(({ net, at }) => {
      const others = pads.filter((other) => other.net === net && !items.includes(other.owner));
      const nearest = others.toSorted((a, b) => distance2(a.at, at) - distance2(b.at, at))[0];
      return nearest ? [{ from: at, to: nearest.at, moves: [true, false] as [boolean, boolean] }] : [];
    });
}
