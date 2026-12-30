import type { Supply } from "../../../shared/contract";
import { nameIn } from "../../../shared/flat/facts";
import { isMark } from "../../../shared/flat/netNames";
import { LONGEST_TEXT } from "../../../shared/model/limits";
import { type Fact, Facts, TextProperty } from "../../../shared/ui";
import { correctExactly } from "../corrections";
import { drawnAnew } from "../model/edits";
import { symbolOf } from "../model/items";
import type { OpenPage } from "../model/open";
import { useNetNames } from "../useNetNames";
import { NetButtons } from "./NetButtons";

export function SupplyDetails({ open, supply }: { open: OpenPage; supply: Supply }) {
  const { project, circuit, page } = open;
  const names = useNetNames(open);
  const facts: Fact[] = [
    ["Symbol", nameIn(project.symbols, supply.symbol)],
    ["Page", page.name],
  ];
  if (isMark(symbolOf(project, supply.symbol))) {
    return (
      <div className="fl-form">
        <Facts facts={facts} />
      </div>
    );
  }
  return (
    <div className="fl-form">
      <TextProperty
        label="Name"
        value={supply.net}
        hint="At this place only."
        maxLength={LONGEST_TEXT}
        suggestions={names}
        send={(net) => correctExactly(circuit.id, [drawnAnew(page, { supplies: [{ ...supply, net }] })], "Change net name")}
      />
      <NetButtons open={open} net={supply.net} />
      <Facts facts={facts} />
    </div>
  );
}
