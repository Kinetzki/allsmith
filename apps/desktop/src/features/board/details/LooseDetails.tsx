import type { LooseFootprint } from "../../../shared/contract";
import { nameIn, statusFact } from "../../../shared/flat/facts";
import { LONGEST_NAME, LONGEST_TEXT } from "../../../shared/model/limits";
import { Facts, TextProperty } from "../../../shared/ui";
import { correct } from "../corrections";
import { draw } from "../model/edits";
import type { OpenBoard } from "../model/open";
import { LoosePadNets } from "./PadNets";
import { StandFields } from "./StandFields";

/** A footprint that belongs to no component, such as a mounting hole. All that there is about it lies on the board. */
export function LooseDetails({ open, loose }: { open: OpenBoard; loose: LooseFootprint }) {
  const set = (changed: Partial<LooseFootprint>, label: string) =>
    correct(open.board.id, [draw({ loose: [{ ...loose, ...changed }] })], label);
  return (
    <div className="fl-form">
      <TextProperty
        label="Reference"
        value={loose.reference}
        maxLength={LONGEST_NAME}
        send={(reference) => set({ reference }, "Change reference")}
      />
      <TextProperty
        label="Value"
        value={loose.value}
        maxLength={LONGEST_TEXT}
        send={(value) => set({ value }, "Change value")}
      />
      <Facts
        facts={[
          ["Footprint", nameIn(open.project.footprints, loose.footprint)],
          ...statusFact(!loose.fitted && "not fitted"),
        ]}
      />
      <StandFields open={open} standings={{ placements: [], loose: [loose] }} />
      <LoosePadNets open={open} loose={loose} />
    </div>
  );
}
