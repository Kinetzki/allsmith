import type { FakeBackend } from "../../src/dev/fakeBackend";
import type { Board, BoardEdit, BoardWork, Motion, Placement, Project, SceneRequest } from "../../src/shared/contract";
import type { Stroke } from "../../src/shared/flat/tool";
import type { Vec2 } from "../../src/shared/geometry/vector";
import { session } from "../../src/shared/state/session";
import { BOARD, captionsOf, ITEMS, placement } from "./electronics";
import type { FakeFlatRenderer } from "./fakeFlatRenderer";
import { open } from "./flat";
import { mouseOver } from "./mouse";

export const R1 = `component:${ITEMS.r1}`;
export const R2 = `component:${ITEMS.r2}`;
export const R10 = `component:${ITEMS.r10}`;
export const HOLE = `loose:${ITEMS.hole}`;
export const TRACK = `track:${ITEMS.track}`;
export const VIA = `via:${ITEMS.via}`;
export const TITLE = `text:${ITEMS.title}`;
export const CIRCLE = `drawing:${ITEMS.arrow}`;

/** R1 on the board of the sample. Its pads lie 0.8 mm to the left and to the right of it. */
export const AT_R1: Vec2 = [10, 20];
export const AT_HOLE: Vec2 = [3, 4];

/** What the picture has names for of a footprint with two pads that lies beside the board. */
export const piecesBeside = (item: string) => [item, `pad:${item}:0`, `pad:${item}:1`];

/** The same of one that has a place. Its texts can be moved alone. */
export const piecesOf = (item: string) => [...piecesBeside(item), ...captionsOf(item)];

/** R1 can be moved, and the first pads of R1 and R10 belong together. R10 lies beside the board. */
export function layOut({ boards, circuits }: Project): void {
  const [board] = boards;
  if (!board) throw new Error("The sample has no board.");
  board.placements = [placement(ITEMS.r1, ...AT_R1)];
  for (const component of circuits[0]?.components ?? []) {
    component.pins = component.reference === "R2" ? {} : { "1": { type: "net", net: "LED", length: 1 } };
  }
}

export const place = (component: string, x: number, y: number, content: Partial<Placement> = {}) =>
  ({ boards }: Project): void => {
    const [board] = boards;
    if (board) board.placements = [...board.placements.filter((one) => one.component !== component), placement(component, x, y, content)];
  };

export const withoutEdge = ({ boards }: Project): void => {
  if (boards[0]) boards[0].outline = { type: "none" };
};

/** Opens the board of the sample and puts a mouse over it. */
export async function openBoard(...prepare: ((project: Project) => void)[]) {
  const opened = await open(BOARD, (project) => {
    for (const change of [layOut, ...prepare]) change(project);
  });
  return { ...opened, mouse: mouseOver(opened.renderer) };
}

/** The board of the sample as the window has it. */
export function shownBoard(): Board {
  const board = session.get().snapshot?.project.boards[0];
  if (!board) throw new Error("The window has no board.");
  return board;
}

/** What a board tool answers that has done this. */
export const didOnBoard = (work: Partial<BoardWork>): BoardWork => ({
  outcome: { revision: session.get().snapshot?.revision ?? 0, changed: [], failures: [], skipped: [], warnings: [] },
  done: [],
  summary: [],
  left_out: [],
  to_check: [],
  not_judged: [],
  ...work,
});

/** What the app was asked to move, one entry for each change. */
export const sentMoves = (fake: FakeBackend) =>
  fake.calls.flatMap(({ command, args }) =>
    command === "change_move" ? [args as { board: string; items: string[]; motion: Motion; label: string }] : [],
  );

/** The edits of boards that the app was asked for, one entry for each change. */
export const sentBoardEdits = (fake: FakeBackend): BoardEdit[][] =>
  fake.applied.flatMap(({ commands }) =>
    commands.flatMap((command) => (command.type === "edit_board" ? [command.edits] : [])),
  );

/** What the undo steps of the exact edits are called. */
export const sentBoardLabels = (fake: FakeBackend) => fake.applied.map(({ label }) => label);

export const motion = (by: Vec2, content: Partial<Motion> = {}): Motion => ({
  around: AT_R1,
  turn: 0,
  flipped: false,
  by,
  ...content,
});

/** How the picture was asked for the last time. */
export function shownView(fake: FakeBackend) {
  const last = fake.calls.findLast(({ command }) => command === "flat_scene_changes")?.args.request as SceneRequest;
  if (last.type !== "board") throw new Error("No board is shown.");
  return last.view;
}

const rounded = (mm: number) => Number(mm.toFixed(3));

/** The lines over the picture, in the order of their colours. */
export function strokes(renderer: FakeFlatRenderer): Stroke[] {
  const [colors, counts, numbers] = (renderer.last("setGuides") ?? [[], [], []]) as [Uint8Array, Uint32Array, Float32Array];
  const colorOf = [...counts].flatMap((count, group) => Array<number>(count).fill(group));
  return colorOf.map((group, index) => {
    const [x1 = 0, y1 = 0, x2 = 0, y2 = 0, width = 0] = [...numbers.slice(index * 5, index * 5 + 5)].map(rounded);
    const [red = 0, green = 0, blue = 0, alpha = 0] = colors.slice(group * 4);
    return { from: [x1, y1], to: [x2, y2], width, color: [red, green, blue, alpha] };
  });
}

/** Those that have a width, such as tracks and vias. Marks have none. */
export const copper = (renderer: FakeFlatRenderer) => strokes(renderer).filter(({ width }) => width > 0);

/** The ends of all lines over the picture. */
export const guides = (renderer: FakeFlatRenderer) => strokes(renderer).map(({ from, to }) => [from, to]);
