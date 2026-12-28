import type { LooseFootprint } from "../../../shared/contract";
import { nameIn, statusFact } from "../../../shared/flat/facts";
import { CAPTIONS } from "../../../shared/model/captions";
import { Facts } from "../../../shared/ui";
import type { OpenBoard } from "../model/open";
import { BoxInSpace } from "./BoxInSpace";
import { CaptionProperty } from "./CaptionProperty";
import { LoosePadNets } from "./PadNets";
import { StandFields } from "./StandFields";

/** A footprint that belongs to no component, such as a mounting hole. All that there is about it lies on the board. */
export function LooseDetails({ open, loose }: { open: OpenBoard; loose: LooseFootprint }) {
  return (
    <div className="fl-form">
      {CAPTIONS.map((caption) => (
        <CaptionProperty key={caption} open={open} loose={loose} caption={caption} />
      ))}
      <Facts
        facts={[
          ["Footprint", nameIn(open.project.footprints, loose.footprint)],
          ...statusFact(!loose.fitted && "not fitted"),
        ]}
      />
      <BoxInSpace open={open} item={`loose:${loose.id}`} footprint={loose.footprint} />
      <StandFields open={open} standings={{ placements: [], loose: [loose] }} />
      <LoosePadNets open={open} loose={loose} />
    </div>
  );
}
