import type { Board, BoardEdit } from "../../../shared/contract";
import { stancesOf, standEdits, standingsAmong } from "./stands";

/** Whether all of them are locked, or nothing when none can be, because only footprints with a place can. */
export function areLocked(board: Board, names: string[]): boolean | undefined {
  const stances = stancesOf(standingsAmong(board, names));
  return stances.length === 0 ? undefined : stances.every(({ locked }) => locked);
}

export const lockEdits = (board: Board, names: string[], locked: boolean): BoardEdit[] =>
  standEdits(standingsAmong(board, names), () => ({ locked }));
