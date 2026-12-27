import type { CircuitSymbol, Command, Footprint, FootprintEdit, FootprintId, SymbolEdit, SymbolId } from "../../../shared/contract";
import { type Failure, fieldReason } from "../../../shared/ipc/failure";
import { correctInTurn } from "../../../shared/state/corrections";
import { session } from "../../../shared/state/session";
import { isOpenDocument } from "../../../shared/state/workspace";

/** Hears of a refusal whose field is no longer there, because the user has gone on to something else. */
export type OnFailure = (failure: Failure) => void;

/**
 * Sends what was typed. The edits are made from the part as the corrections before have left it. Resolves to why it
 * was refused, for the field that it comes from.
 */
export type Correct<Part, Edit> = (edits: (latest: Part) => Edit[], label: string) => Promise<string | undefined>;
export type CorrectSymbol = Correct<CircuitSymbol, SymbolEdit>;
export type CorrectFootprint = Correct<Footprint, FootprintEdit>;

export const correctSymbol =
  (symbol: SymbolId, onFailure: OnFailure): CorrectSymbol =>
  (edits, label) =>
    correct(symbol, onFailure, label, () => {
      const latest = session.get().snapshot?.project.symbols.find(({ id }) => id === symbol);
      return { type: "edit_symbol", symbol, edits: latest ? edits(latest) : [] };
    });

export const correctFootprint =
  (footprint: FootprintId, onFailure: OnFailure): CorrectFootprint =>
  (edits, label) =>
    correct(footprint, onFailure, label, () => {
      const latest = session.get().snapshot?.project.footprints.find(({ id }) => id === footprint);
      return { type: "edit_footprint", footprint, edits: latest ? edits(latest) : [] };
    });

type PartCommand = Extract<Command, { type: "edit_symbol" | "edit_footprint" }>;

async function correct(
  id: string,
  onFailure: OnFailure,
  label: string,
  make: () => PartCommand,
): Promise<string | undefined> {
  const failure = await correctInTurn(() => {
    const command = make();
    return command.edits.length > 0 ? command : undefined;
  }, label);
  if (!failure || isOpenDocument(id)) return failure && fieldReason(failure);
  onFailure(failure);
  return undefined;
}
