import type { Component } from "../../../shared/contract";
import { unitName } from "../../../shared/model/symbolUnits";
import { Button } from "../../../shared/ui";
import { placeRest } from "../choosing";
import { symbolOf } from "../model/items";
import type { OpenPage } from "../model/open";

/** The units that stand on no page yet, for example because the user stopped before the last one. */
export function RestOfUnits({ open, component }: { open: OpenPage; component: Component }) {
  const symbol = symbolOf(open.project, component.symbol);
  const missing = (symbol?.units ?? []).flatMap((_, index) =>
    component.units.some(({ unit }) => unit === index + 1) ? [] : [index + 1],
  );
  if (!symbol || missing.length === 0) return null;
  const names = missing.map((unit) => unitName(symbol, unit)).join(", ");
  return (
    <>
      <p>{missing.length === 1 ? `Unit ${names} stands on no page.` : `Units ${names} stand on no page.`}</p>
      {symbol.source && (
        <div className="ui-chooser">
          <Button onClick={() => placeRest(symbol, component)}>{missing.length === 1 ? "Place it" : "Place them"}</Button>
        </div>
      )}
    </>
  );
}
