import type { Board, BoardEdit, BoardTool, Component, LooseFootprint, Placement, Point, Project } from "../shared/contract";
import { compareNames } from "../shared/flat/listing";
import { distance2 } from "../shared/geometry/vector";
import { namesInWords } from "../shared/units/count";
import { nameOf } from "./boardEdits";
import { type CopperTool, copperWork, type Worked } from "./copperTools";
import { equalGroups } from "./equalGroups";
import { rounded } from "./nets";
import { standOf } from "./pads";
import { refusal } from "./refusal";
import { componentsOn, onBoard, type Stand, standingOn } from "./standing";

export const BOARD_TOOL_LABELS: Record<BoardTool["type"], string> = {
  align: "Align components",
  spread: "Spread components",
  grid: "Set in grid",
  circle: "Set on circle",
  stitch: "Stitch with vias",
  line_with_vias: "Line tracks with vias",
  heat_vias: "Set vias under pad",
  clean_up: "Clean up tracks",
  widen: "Widen tracks",
  place_names: "Place names",
  repeat_channel: "Repeat layout",
};

type RepeatChannel = Extract<BoardTool, { type: "repeat_channel" }>;
type Arrangement = Exclude<BoardTool, CopperTool | RepeatChannel | { type: "place_names" }>;

/** Two that stand nearer to each other than this are said to overlap, because the stand-in knows no courtyards. */
const ROOM = 1;
/** From one to the next where the user does not say it. */
const STEP = 5;

/** A footprint that a tool can move. */
interface Movable {
  item: string;
  name: string;
  before: Placement | LooseFootprint;
}

export function workedOut(project: Project, board: Board, tool: BoardTool): Worked {
  if (tool.type === "place_names") return named(project, board, tool.components);
  if (tool.type === "repeat_channel") return repeated(project, board, tool);
  return "components" in tool ? arranged(project, board, tool) : copperWork(project, board, tool);
}

/** What a tool for components does with a board. It goes by the origins of footprints instead of their courtyards. */
function arranged(project: Project, board: Board, tool: Arrangement): Worked {
  const chosen = [...new Set(tool.components)].map((name) => movableOf(project, board, name));
  const needed = tool.type === "spread" && tool.gap === null ? 3 : 2;
  if (chosen.length < needed) {
    const given = ["is none", "is one"][chosen.length] ?? `are ${chosen.length}`;
    throw refusal("INVALID_ARGS", `this needs at least ${needed} components, and there ${given}`, { field: "components" });
  }
  const parts = chosen.toSorted((a, b) => compareNames(a.name, b.name));
  const stands = standsOf(tool, parts);
  const wanted = parts.map((part, index) => ({ ...part, after: { ...part.before, ...stands[index] } }));
  const locked = wanted.filter(({ before }) => before.locked);
  const moved = wanted.filter(({ before, after }) => !before.locked && !isSame(before, after));
  const now = wanted.map(({ item, name, before, after }) => ({ item, name, at: before.locked ? before.at : after.at }));
  return {
    edits: editsFor(moved.map(({ after }) => after)),
    done: moved.map(({ item }) => item),
    summary: [],
    left_out: locked.map(({ item, name }) => ({ items: [item], what: name, reason: "is locked and stays where it is" })),
    to_check: now.flatMap((one, index) =>
      now
        .slice(index + 1)
        .filter(({ at }) => moved.length > 0 && distance2(one.at, at) < ROOM)
        .map((other) => ({ items: [one.item, other.item], what: `${one.name} and ${other.name}`, reason: "overlap" })),
    ),
    not_judged: [],
  };
}

/** Puts references back that somebody has moved. The stand-in does not know which of them can be read. */
function named(project: Project, board: Board, components: string[]): Worked {
  const chosen = components.length > 0 ? components : standingOn(project, board).map(({ name }) => name);
  const parts = [...new Set(chosen)].map((name) => movableOf(project, board, name));
  const shown = parts.filter(({ before }) => !before.reference_text?.hidden);
  const astray = shown.filter(({ before }) => before.reference_text !== null);
  const moved = astray.filter(({ before }) => !before.locked);
  const captionOf = ({ item }: Movable) => `reference:${item}`;
  return {
    edits: editsFor(moved.map(({ before }) => ({ ...before, reference_text: null }))),
    done: moved.map(captionOf),
    summary: [
      ...countOfNames(moved.length, "placed where it can be read", "placed where they can be read"),
      ...countOfNames(shown.length - astray.length, "can be read already"),
    ],
    left_out: astray
      .filter(({ before }) => before.locked)
      .map((part) => ({ items: [captionOf(part)], what: part.name, reason: "is locked, so its reference stays hard to read" })),
    to_check: [],
    not_judged: [],
  };
}

/** Moves the others of each group to where the chosen components stand around the one that stays. It lays no copper. */
function repeated(project: Project, board: Board, { components, to }: RepeatChannel): Worked {
  const { main, groups } = equalGroups(project, board, components);
  const standOfItem = (item: string) => movableOf(project, board, item);
  const isStaying = ([own, other]: [string, string]) => (to.length > 0 ? to.includes(other) : own === main);
  const wanted = groups.flatMap(({ pairs }) => pairs.filter(isStaying).map((stays) => ({ pairs, stays })));
  const moved = wanted.flatMap(({ pairs, stays: [from, onto] }) =>
    pairs.flatMap(([own, other]) => {
      const part = standOfItem(other);
      const stand = carried(standOfItem(own).before, standOfItem(from).before, standOfItem(onto).before);
      return isSame(part.before, stand) ? [] : [{ ...part, before: { ...part.before, ...stand } }];
    }),
  );
  const names = wanted.map(({ pairs }) => standOfItem(pairs.find(([own]) => own === main)?.[1] ?? main).name);
  const like = `${namesInWords(names)} ${names.length === 1 ? "is" : "are"} laid out like ${standOfItem(main).name}`;
  const were = moved.length === 1 ? "component was" : "components were";
  return {
    edits: editsFor(moved.map(({ before }) => before)),
    done: moved.map(({ item }) => item),
    summary: moved.length > 0 ? [like, `${moved.length} ${were} moved`] : [`${like} already`],
    left_out: [],
    to_check: [],
    not_judged: [],
  };
}

/** Where something belongs around `onto` that stands like this around `from`. */
function carried({ at, angle }: Stand, from: Stand, onto: Stand): Pick<Placement, "at" | "angle"> {
  const turn = onto.angle - from.angle;
  const away: Point = [at[0] - from.at[0], at[1] - from.at[1]];
  return { at: onBoard({ at: onto.at, angle: turn, side: "front" }, away), angle: rounded((angle + turn + 360) % 360) };
}

const countOfNames = (count: number, one: string, more = one): string[] =>
  count === 0 ? [] : [count === 1 ? `1 name ${one}` : `${count} names ${more}`];

/** As the app does it, each component by itself and all others at once. */
function editsFor(changed: (Placement | LooseFootprint)[]): BoardEdit[] {
  const loose = changed.flatMap((one) => ("component" in one ? [] : one));
  const drawn: BoardEdit = { type: "draw", areas: [], texts: [], drawings: [], loose };
  return [
    ...changed.flatMap((one): BoardEdit[] => ("component" in one ? [{ type: "place", placement: one }] : [])),
    ...(loose.length > 0 ? [drawn] : []),
  ];
}

function movableOf(project: Project, board: Board, item: string): Movable {
  const loose = board.loose.find(({ id }) => item === `loose:${id}`);
  if (loose) return { item, name: nameOf(loose), before: loose };
  const component = componentsOn(project, board).find(({ id }) => item === `component:${id}`);
  if (!component) throw refusal("NOT_FOUND", `${item} is not on this board`, { what: "component", id: item });
  return { item, name: component.reference, before: placementOf(project, board, component) };
}

const placementOf = (project: Project, board: Board, { id }: Component): Placement => ({
  component: id,
  locked: false,
  reference_text: null,
  value_text: null,
  ...standOf(project, board, id),
});

const isSame = (a: Pick<Placement, "at" | "angle">, b: Pick<Placement, "at" | "angle">): boolean =>
  a.at.join() === b.at.join() && a.angle === b.angle;

/** Where each of them is to stand, in their order. */
function standsOf(tool: Arrangement, parts: Movable[]): Pick<Placement, "at" | "angle">[] {
  const places = parts.map(({ before }) => before.at);
  const givers = parts.filter(({ before }) => before.locked);
  const stays = ({ before: { at, angle } }: Movable, axis: 0 | 1, value: number) => ({
    at: at.with(axis, rounded(value)) as Point,
    angle,
  });
  switch (tool.type) {
    case "align": {
      const axis = tool.to === "left" || tool.to === "right" || tool.to === "column" ? 0 : 1;
      const given = (givers.length > 0 ? givers : parts).map(({ before }) => before.at[axis]);
      const [least, most] = [Math.min(...given), Math.max(...given)];
      const line = { left: least, bottom: least, right: most, top: most, column: (least + most) / 2, row: (least + most) / 2 };
      return parts.map((part) => stays(part, axis, line[tool.to]));
    }
    case "spread": {
      const axis = tool.along === "x" ? 0 : 1;
      const way = axis === 0 ? 1 : -1;
      const order = places.map((_, index) => index).toSorted((a, b) => way * ((places[a]?.[axis] ?? 0) - (places[b]?.[axis] ?? 0)));
      const [first = 0, last = 0] = [places[order[0] ?? 0]?.[axis], places[order.at(-1) ?? 0]?.[axis]];
      const step = tool.gap === null ? (last - first) / (parts.length - 1) : way * tool.gap;
      return parts.map((part, index) => stays(part, axis, first + step * order.indexOf(index)));
    }
    case "grid": {
      const [x, y] = tool.at ?? places[0] ?? [0, 0];
      const [across, down] = [tool.across ?? STEP, tool.down ?? STEP];
      return parts.map(({ before: { angle } }, index) => ({
        at: [rounded(x + (index % tool.columns) * across), rounded(y - Math.floor(index / tool.columns) * down)],
        angle,
      }));
    }
    case "circle": {
      const mean = (axis: 0 | 1) => places.reduce((sum, place) => sum + place[axis], 0) / places.length;
      const [x, y] = tool.center ?? [mean(0), mean(1)];
      const radius = tool.radius ?? STEP;
      const first = parts[0]?.before.angle ?? 0;
      return parts.map(({ before: { angle } }, index) => {
        const way = ((tool.clockwise ? -360 : 360) * index) / parts.length;
        const direction = ((tool.start + way) * Math.PI) / 180;
        return {
          at: [rounded(x + radius * Math.cos(direction)), rounded(y + radius * Math.sin(direction))],
          angle: tool.turn ? rounded((first + way + 360) % 360) : angle,
        };
      });
    }
  }
}
