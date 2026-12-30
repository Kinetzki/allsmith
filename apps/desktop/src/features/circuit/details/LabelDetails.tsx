import type { Label } from "../../../shared/contract";
import { LONGEST_TEXT } from "../../../shared/model/limits";
import { Facts, TextProperty } from "../../../shared/ui";
import { correctExactly } from "../corrections";
import { drawnAnew } from "../model/edits";
import type { OpenPage } from "../model/open";
import { useNetNames } from "../useNetNames";
import { NetButtons } from "./NetButtons";

export function LabelDetails({ open, label }: { open: OpenPage; label: Label }) {
  const { circuit, page } = open;
  return (
    <div className="fl-form">
      <TextProperty
        label="Name"
        value={label.net}
        hint="At this place only."
        maxLength={LONGEST_TEXT}
        suggestions={useNetNames(open)}
        send={(net) => correctExactly(circuit.id, [drawnAnew(page, { labels: [{ ...label, net }] })], "Change net name")}
      />
      <NetButtons open={open} net={label.net} />
      <Facts facts={[["Page", page.name]]} />
    </div>
  );
}
