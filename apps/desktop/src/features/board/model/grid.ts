import type { BoardId } from "../../../shared/contract";
import { createDocumentMemory } from "../../../shared/state/documentMemory";

/** In millimetres, as KiCad offers them. */
export const GRIDS = [2.54, 1.27, 0.635, 0.5, 0.25, 0.1, 0.05, 0.025];
/** In millimetres. Finer than a thousandth cannot be told from the places between its points. */
export const SMALLEST_GRID = 0.001;
export const LARGEST_GRID = 100;
/** Fine enough for small parts, and still easy to count (A170). */
const FIRST = 0.1;

const chosen = createDocumentMemory<number>();

/** Distance of the points on which everything new is put on a board. */
export const useGrid = (board: BoardId): number => chosen.useValue(board) ?? FIRST;
export const chooseGrid = (board: BoardId, step: number) => chosen.set(board, step);
