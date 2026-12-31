import { id, IDS } from "../../src/dev/sample";
import type { Command, Footprint, Instance, Project } from "../../src/shared/contract";
import { component, electronics, footprint, ITEMS, pad, placement } from "./electronics";

/** Where the board of the sample stands, and the footprints of what is on it. */
export const PLACE = id(560);
export const HEADER = id(561);
export const COIL = id(562);
const [J1, L1, L2] = [id(563), id(564), id(565)];

/** R1 has a 3D shape, J1 a box of known height, L1 and L2 have boxes of unknown height. */
export const ON_BOARD = {
  r1: `component:${ITEMS.r1}`,
  j1: `component:${J1}`,
  l1: `component:${L1}`,
  l2: `component:${L2}`,
  /** Belongs to no component of the circuit. */
  h1: `loose:${ITEMS.hole}`,
};

const NO_SHAPE = "its footprint has no 3D shape";
export const LOADING = "its 3D shape is still loading";

/** A component on the board of the sample as the app names it when it has a simple body. */
export const boxed = (item: string, reference: string, is_height_known: boolean, reason = NO_SHAPE) => ({
  instance: PLACE,
  component: { item, reference },
  reason,
  is_loading: reason === LOADING,
  is_height_known,
  usual_height: null,
  is_similar: false,
});

export const onlyBoard = (): Instance => ({
  id: PLACE,
  name: "",
  board: ITEMS.board,
  grounded: false,
  placement: { translation: [0, 60, 0], rotation: [0, 0, 0, 1] },
});

const model = (file: string): Footprint["models"][number] => ({
  file,
  copy: null,
  offset: [0, 0, 0],
  rotation: [0, 0, 0],
  scale: [1, 1, 1],
});

const twoPads = () => [pad("1", -0.8, ["F.Cu"]), pad("2", 0.8, ["F.Cu"])];

/** Adds the circuit and board of the electronics sample, with more kinds of components on the board. */
export function withBoard(project: Project): void {
  Object.assign(project, electronics());
  const [board, circuit] = [project.boards[0], project.circuits[0]];
  if (!board || !circuit) throw new Error("The sample has no board.");
  circuit.components.push(
    component(J1, "J1", { value: "Header", footprint: HEADER }),
    component(L1, "L1", { value: "10u", footprint: COIL }),
    component(L2, "L2", { value: "22u", footprint: COIL }),
  );
  board.placements = [
    placement(ITEMS.r1, 10, 20),
    placement(J1, 20, 20),
    placement(L1, 30, 20),
    placement(L2, 40, 20, { side: "back" }),
  ];
  for (const known of project.footprints) known.models = [model(`${known.name}.step`)];
  project.footprints.push(
    { ...footprint(HEADER, "Header 1x02", twoPads(), []), height: 8.5 },
    footprint(COIL, "Coil 5 mm", twoPads(), []),
  );
}

/** Also puts the board into the sample assembly, beside the bracket. */
export function withBoardInAssembly(project: Project): void {
  withBoard(project);
  project.assemblies[0]?.instances.push(onlyBoard());
}

export const REMOVE_EDGE: Command = {
  type: "edit_board",
  board: ITEMS.board,
  edits: [{ type: "set_outline", outline: { type: "none" } }],
};
export const TAKE_R1_OFF: Command = {
  type: "edit_board",
  board: ITEMS.board,
  edits: [{ type: "take_off", components: [ITEMS.r1] }],
};
export const REMOVE_PLACE: Command = { type: "delete_instance", assembly: IDS.assembly, instance: PLACE };
export const DELETE_BOARD: Command = { type: "delete_board", board: ITEMS.board };
export const heightOf = (footprint: string, height: number | null): Command => ({
  type: "edit_footprint",
  footprint,
  edits: [{ type: "set_height", height }],
});
export const ASSEMBLY = { type: "assembly", id: IDS.assembly } as const;
