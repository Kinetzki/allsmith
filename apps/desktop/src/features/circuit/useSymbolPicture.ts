import { useEffect } from "react";

import { turnOf } from "../../shared/flat/hold";
import { backend } from "../../shared/ipc/backend";
import { titleOf } from "../../shared/model/libraryNames";
import { useReply } from "../../shared/state/useReply";
import { editor } from "./editor";
import type { SymbolInHand, SymbolPicture } from "./tools/inHand";

/**
 * What the symbol in the user's hand looks like. It is drawn anew after each turn, so that its texts can be read.
 * Until then the last picture is given, which can still be turned as a whole.
 */
export function useSymbolPicture(wanted: SymbolInHand | undefined): SymbolPicture | undefined {
  const reply = useReply(wanted && JSON.stringify(wanted), async (question): Promise<SymbolPicture> => {
    const of = JSON.parse(question) as SymbolInHand;
    const { symbol, unit, hold } = of;
    return { of, bytes: await backend.library.scene("symbol", symbol, unit, turnOf(hold), hold.mirrored) };
  });
  const { value, failure } = reply ?? {};
  useEffect(() => {
    if (wanted && failure) editor.set({ note: `There is no picture of ${titleOf(wanted.symbol)}. ${failure.message}` });
  }, [failure]);
  return value?.of.symbol === wanted?.symbol && value?.of.unit === wanted?.unit ? value : undefined;
}
