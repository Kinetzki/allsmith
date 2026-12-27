import type { Command } from "../contract";
import { type Failure, toFailure } from "../ipc/failure";
import { applyToLatest } from "./session";

/**
 * Sends a correction that is made from the latest project. Without a command there is nothing left to correct, because
 * somebody else has taken it away. Resolves to why it was refused.
 */
export const correctInTurn = (make: () => Command | undefined, label: string): Promise<Failure | undefined> =>
  applyToLatest(make, label).then(() => undefined, toFailure);
