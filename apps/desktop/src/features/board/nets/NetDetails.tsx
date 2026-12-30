import type { NetName } from "../../../shared/contract";
import { CounterpartButton } from "../../../shared/flat/Counterpart";
import { ErrorNote, Facts } from "../../../shared/ui";
import { formatLengthWithUnit } from "../../../shared/units/length";
import { LaidButtons, StitchButton } from "../copper/CopperButtons";
import type { OpenBoard } from "../model/open";
import { useBoardFigures } from "./useBoardFigures";

/** Of a net that has nothing on the board yet. */
const NOTHING = { pads: 0, length: 0, vias: 0, has_areas: false };

/** How much there is of a net on the board, and what can be done with its copper. */
export function NetDetails({ open, net }: { open: OpenBoard; net: NetName }) {
  const { project, board } = open;
  const reply = useBoardFigures(board.id);
  if (reply?.failure) return <ErrorNote>The net could not be measured. {reply.failure.message}</ErrorNote>;
  const figures = reply?.value && (reply.value.nets.find((one) => one.net === net) ?? NOTHING);
  return (
    <div className="fl-form">
      <Facts
        facts={[
          ["Name", net],
          ["Pads", figures ? String(figures.pads) : ""],
          ["Length", figures ? formatLengthWithUnit(figures.length, project.units) : ""],
          ["Vias", figures ? String(figures.vias) : ""],
        ]}
      />
      <p className="bd-remark">
        The length is that of its tracks and of the way through its vias.
        {figures?.has_areas && " Its copper areas are not in it."}
      </p>
      <CounterpartButton sought={{ net }} />
      <StitchButton open={open} net={net} />
      <LaidButtons open={open} net={net} />
    </div>
  );
}
