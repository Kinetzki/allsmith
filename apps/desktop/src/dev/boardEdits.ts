import type { Board, BoardEdit, LooseFootprint, Project } from "../shared/contract";
import { USUAL_COPPER } from "../shared/model/copper";
import { checkArea, checkOpenings, checkOutline, checkRules, checkSize } from "./boardChecks";
import { withAll, without } from "./lists";
import { decide } from "./problems";
import { refusal } from "./refusal";
import { circuitOf } from "./standing";

type Of<T extends BoardEdit["type"]> = Extract<BoardEdit, { type: T }>;

/** Changes a board as it is told. It refuses the same things as the app, but knows only a few of its reasons. */
export function editBoard(project: Project, board: Board, edit: BoardEdit): void {
  switch (edit.type) {
    case "set_outline":
      checkOutline(edit.outline, invalid, project);
      board.outline = edit.outline;
      return;
    case "set_layers":
      return setLayers(board, edit);
    case "set_rules":
      checkRules(edit.rules, invalid);
      board.rules = edit.rules;
      return;
    case "set_openings":
      checkOpenings(edit.openings, invalid);
      board.openings = edit.openings;
      return;
    case "place":
      return place(project, board, edit);
    case "take_off": {
      const locked = board.placements.find((one) => one.locked && edit.components.includes(one.component));
      if (locked) throw isLocked(referenceOf(project, board, locked.component));
      board.placements = board.placements.filter(({ component }) => !edit.components.includes(component));
      return;
    }
    case "lay":
      board.tracks = withAll(board.tracks, edit.tracks);
      board.vias = withAll(board.vias, edit.vias);
      return;
    case "draw":
      edit.areas.forEach((area, index) => checkArea(area, `areas[${index}]`, invalid));
      if (edit.drawings.some(({ drawing }) => drawing.layer === "Edge.Cuts")) {
        throw invalid("drawings[0].drawing.layer", "belongs to the outline of the board");
      }
      board.areas = withAll(board.areas, edit.areas);
      board.texts = withAll(board.texts, edit.texts);
      board.drawings = withAll(board.drawings, edit.drawings);
      board.loose = withAll(board.loose, edit.loose);
      return;
    case "delete":
      for (const loose of board.loose) if (loose.locked && edit.loose.includes(loose.id)) throw isLocked(nameOf(loose));
      board.tracks = without(board.tracks, ...edit.tracks);
      board.vias = without(board.vias, ...edit.vias);
      board.areas = without(board.areas, ...edit.areas);
      board.texts = without(board.texts, ...edit.texts);
      board.drawings = without(board.drawings, ...edit.drawings);
      board.loose = without(board.loose, ...edit.loose);
      return;
    case "rename_nets":
      return renameNets(board, edit);
    case "accept_problem":
    case "take_back_accepted":
      return decide(board, edit);
    case "split_net":
      throw new Error(`The stand-in cannot do ${edit.type} on a board yet.`);
  }
}

export const isLocked = (reference: string) => refusal("LOCKED", `${reference} is locked`, { reference });

/** What the app calls a footprint that belongs to no component. */
export const nameOf = ({ reference }: LooseFootprint): string => reference || "the footprint";

export const referenceOf = (project: Project, board: Board, component: string): string =>
  circuitOf(project, board)?.components.find(({ id }) => id === component)?.reference ?? "the component";

function invalid(path: string, reason: string) {
  const field = `edits[0].${path}`;
  return refusal("INVALID_ARGS", `invalid value for ${field}: ${reason}`, { field });
}

function setLayers(board: Board, { copper_layers, thickness, copper_thickness }: Of<"set_layers">): void {
  const { outer, inner } = copper_thickness;
  checkSize("thickness", thickness, 1000, invalid);
  checkSize("copper_thickness.outer", outer, 1, invalid);
  checkSize("copper_thickness.inner", inner, 1, invalid);
  const isGone = (layer: string) => Number(/^In(\d+)\.Cu$/.exec(layer)?.[1] ?? 0) > copper_layers - 2;
  const tracks = board.tracks.filter(({ layer }) => isGone(layer)).length;
  const vias = board.vias.filter(({ from, to }) => isGone(from) || isGone(to)).length;
  if (tracks + vias > 0) {
    throw invalid("copper_layers", `${tracks} track pieces and ${vias} vias need a layer that would vanish`);
  }
  Object.assign(board, { copper_layers, thickness, copper_thickness });
  if (outer === USUAL_COPPER.outer && inner === USUAL_COPPER.inner) delete board.copper_thickness;
}

function place(project: Project, board: Board, { placement }: Of<"place">): void {
  const { component, at, angle, side } = placement;
  if (circuitOf(project, board)?.components.find(({ id }) => id === component)?.footprint === null) {
    throw invalid("placement.component", `${referenceOf(project, board, component)} has no footprint`);
  }
  const before = board.placements.find((one) => one.component === component);
  const hasMoved = before && (before.at.join() !== at.join() || before.angle !== angle || before.side !== side);
  if (before?.locked && hasMoved) throw isLocked(referenceOf(project, board, component));
  board.placements = [...board.placements.filter((one) => one !== before), placement];
}

function renameNets(board: Board, { names }: Of<"rename_nets">): void {
  const areas = board.areas.flatMap(({ kind }) => (kind.type === "copper" ? kind : []));
  for (const copper of [...board.tracks, ...board.vias, ...board.drawings, ...areas]) {
    if (copper.net !== null) copper.net = names[copper.net] ?? copper.net;
  }
  for (const { pads } of board.loose) {
    for (const [number, net] of Object.entries(pads)) pads[number] = names[net] ?? net;
  }
}
