import { sentence } from "../ipc/failure";

/** The app says it only in words. */
const NOTHING_DRAWN = "the board has no outline: none has been drawn yet";

/** Why a board cannot be shown. What the app calls an outline is an edge for people. */
export const whyNoBody = (reason: string): string =>
  reason === NOTHING_DRAWN ? "The board has no edge yet." : sentence(reason);
