import {
  type Assembly,
  type Board,
  type BodyTopology,
  type CaseChoices,
  type CasePlan,
  type CaseSizes,
  type NeededPart,
  type Part,
  type Project,
  screws as screwTable,
  type Size,
} from "../shared/contract";
import { newId } from "../shared/model/ids";
import { AT_ORIGIN, newInstance } from "../shared/model/members";
import { namesInWords } from "../shared/units/count";
import { bodiesOfBoard, type BoardBody, obstacleOf } from "./boardBodies";
import { platePart } from "./platePart";
import { refusal } from "./refusal";
import { standingOn } from "./standing";

const SIZES: { [Name in keyof CaseSizes]: { usual: number; least: number; most: number } } = {
  gap: { usual: 1, least: 0.2, most: 100 },
  wall: { usual: 2, least: 1, most: 50 },
  floor: { usual: 2, least: 0.5, most: 50 },
  below: { usual: 5, least: 1, most: 1000 },
  above: { usual: 2, least: 1, most: 1000 },
  lip: { usual: 3, least: 0.5, most: 1000 },
  play: { usual: 0.3, least: 0, most: 2 },
  opening: { usual: 1, least: 0, most: 50 },
  corner: { usual: 3, least: 0, most: 100 },
};
/** By the diameter of the hole. */
const SCREWS = new Map([[2.2, "M2"], [2.7, "M2.5"], [3.2, "M3"], [4.3, "M4"]]);
/** So far a screw has to go into its insert. */
const HOLD = 3;
/** What is no further from the edge gets an opening if somebody wants one. */
const AT_EDGE = 0.5;
/** What plugs, sockets and switches are called. */
const FOR_PEOPLE = /^(J|P|X|CN|CON|USB|S|SW|BTN)\d/;

const refused = (field: keyof CaseChoices, reason: string) => refusal("INVALID_ARGS", `${field} ${reason}`, { field });

/** The size of the screw for each hole that is there for one, by the name of its footprint on the board. */
const screwsFor = (project: Project, board: Board) =>
  new Map(
    standingOn(project, board).flatMap(({ name, footprint }) => {
      const [pad, ...others] = footprint?.pads ?? [];
      const size = others.length === 0 ? SCREWS.get(pad?.hole?.[0] ?? 0) : undefined;
      return size ? [[name, size] as const] : [];
    }),
  );

const isAtEdge = ({ bounds_min: low, bounds_max: high }: BodyTopology, edge: BodyTopology) =>
  ([0, 1] as const).some(
    (axis) => low[axis] - edge.bounds_min[axis] <= AT_EDGE || edge.bounds_max[axis] - high[axis] <= AT_EDGE,
  );

/** The plate, and what stands on it without being only a hole. */
function bodiesOf(project: Project, board: Board): [plate: BoardBody, components: BoardBody[]] {
  const [plate, ...components] = bodiesOfBoard(project, board, new Set());
  if (!plate) throw refusal("INVALID_ARGS", obstacleOf(project, board) ?? "the board has no body");
  const holes = screwsFor(project, board);
  return [plate, components.filter(({ component }) => component && !holes.has(component.item))];
}

/** What the case for a board would be like. It looks only at how high things are, and what is at the edge. */
export function planOfCase(project: Project, board: Board, choices: CaseChoices): CasePlan {
  const [plate, components] = bodiesOf(project, board);
  const highest = Math.max(0, ...components.map(({ solid }) => solid.topology.bounds_max[2] - board.thickness));
  const sizeOf = (name: keyof CaseSizes) => {
    const { usual, least, most } = SIZES[name];
    const size = choices[name] ?? usual + (name === "above" ? Math.ceil(highest * 10) / 10 : 0);
    if (size < least || size > most) throw refused(name, `has to be from ${least} to ${most} mm`);
    return size;
  };
  const sizes = Object.fromEntries(Object.keys(SIZES).map((name) => [name, sizeOf(name as keyof CaseSizes)])) as CaseSizes;

  const holes = choices.screws === false ? [] : [...screwsFor(project, board).values()];
  if (choices.screws && holes.length === 0) throw refused("screws", "cannot be used. The board has no holes for them.");
  const parts = [...new Set(holes)].flatMap((size): NeededPart[] => {
    const count = holes.filter((other) => other === size).length;
    const { lengths = [] } = screwTable.parts.find(({ kind }) => kind === "cap_screw")?.sizes.find((one) => one.size === size) ?? {};
    const length = lengths.find((length) => length >= sizes.floor + sizes.above + board.thickness + HOLD) ?? null;
    return [{ kind: "cap_screw", size, length, count }, { kind: "insert", size, length: null, count }];
  });

  const guesses = components.flatMap(({ component, box }) =>
    component && box && !box.is_height_known && (box.is_similar || box.usual_height === null) ? [component.reference] : [],
  );
  const openings = components
    .filter(({ solid }) => isAtEdge(solid.topology, plate.solid.topology))
    .map(({ component }) => component?.reference ?? "")
    .map((component) => ({ component, is_open: choices.openings?.includes(component) ?? FOR_PEOPLE.test(component) }));
  return {
    sizes,
    follows_outline: choices.follows_outline ?? true,
    screws: holes.length > 0,
    openings,
    parts,
    not_done: [
      ...(holes.length === 0 && choices.screws !== false ? ["Without screws nothing but its lip holds the lid."] : []),
      ...(guesses.length === 1 ? [`The height of ${guesses[0]} is a guess.`] : []),
      ...(guesses.length > 1 ? [`The heights of ${namesInWords(guesses)} are guesses.`] : []),
    ],
  };
}

interface Case {
  box: Part;
  lid: Part;
  assembly: Assembly;
  plan: CasePlan;
}

/** Only the floor and the lid, one below the board and one above. */
export function caseAround(project: Project, board: Board, choices: CaseChoices): Case {
  const plan = planOfCase(project, board, choices);
  const { gap, wall, floor, below, above } = plan.sizes;
  const [{ solid }] = bodiesOf(project, board);
  const { bounds_min: low, bounds_max: high } = solid.topology;
  const beyond = gap + wall;
  const size: Size = [high[0] - low[0] + 2 * beyond, high[1] - low[1] + 2 * beyond];
  const [box, lid] = [platePart(`${board.name} case`, size, floor), platePart(`${board.name} lid`, size, floor)];
  const at = (z: number) => ({ placement: { ...AT_ORIGIN, translation: [low[0] - beyond, low[1] - beyond, z] satisfies [number, number, number] } });
  const assembly: Assembly = {
    id: newId(),
    name: `${board.name} in its case`,
    instances: [
      { ...newInstance({ part: box.id }, true), name: "Case", ...at(-below - floor) },
      { ...newInstance({ board: board.id }, false), name: board.name },
      { ...newInstance({ part: lid.id }, false), name: "Lid", ...at(board.thickness + above) },
    ],
    joints: [],
  };
  return { box, lid, assembly, plan };
}
