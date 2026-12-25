import { useMemo } from "react";

import type { DisplayUnits, Footprint } from "../../../shared/contract";
import { unitSymbol } from "../../../shared/units/length";
import { correctFootprint, type OnFailure } from "./corrections";
import { EditTable } from "./EditTable";
import { PadCells } from "./PadCells";
import { PartPicture } from "./PartPicture";
import { padLines } from "./rows";
import { useActiveRow } from "./useActiveRow";

interface FootprintPaneProps {
  footprint: Footprint;
  units: DisplayUnits;
  onFailure: OnFailure;
}

export function FootprintPane({ footprint, units, onFailure }: FootprintPaneProps) {
  const { id, name } = footprint;
  const lines = useMemo(() => padLines(footprint), [footprint]);
  const { marked, onPick, table } = useActiveRow(lines);
  const correct = correctFootprint(id, onFailure);
  const lengths = ["X", "Y", "Width", "Height"].map((column) => `${column} (${unitSymbol(units)})`);
  return (
    <div className="lb-open">
      <PartPicture {...{ id, name, marked, onPick }} unit={1} part={{ type: "footprint", footprint: id }} />
      <EditTable title="Pads" columns={["Number", ...lengths, "Angle (°)", `Hole (${unitSymbol(units)})`]} {...table}>
        {(line) => <PadCells {...{ line, units, correct }} />}
      </EditTable>
    </div>
  );
}
