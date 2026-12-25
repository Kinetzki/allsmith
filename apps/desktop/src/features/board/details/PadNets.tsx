import { useMemo } from "react";

import type { FootprintId, LooseFootprint } from "../../../shared/contract";
import { NetTable } from "../../../shared/flat/NetTable";
import { useFirstOnes } from "../../../shared/flat/useFirstOnes";
import { correct } from "../corrections";
import { draw } from "../model/edits";
import { type OpenBoard, requestFor } from "../model/open";
import { numberedPads } from "../model/standing";
import { NetProperty } from "./NetProperty";

/** The pads of a component. Their nets come from the circuit. */
export function PadNets({ open, item, footprint }: { open: OpenBoard; item: string; footprint: FootprintId | null }) {
  const { project } = open;
  const rows = useMemo(() => numberedPads(project, item, footprint), [project, item, footprint]);
  return <NetTable title="Pads" request={requestFor(open)} rows={rows} />;
}

/** The pads of a footprint that belongs to no component. Only here they can get a net. */
export function LoosePadNets({ open, loose }: { open: OpenBoard; loose: LooseFootprint }) {
  const { project, board } = open;
  const { id, footprint, pads } = loose;
  const all = useMemo(() => numberedPads(project, `loose:${id}`, footprint), [project, id, footprint]);
  const { shown, rest } = useFirstOnes(all, "pads");
  if (all.length === 0) return null;
  const connect = (number: string, net: string | null) => {
    const { [number]: _, ...others } = pads;
    const next = { ...loose, pads: net === null ? others : { ...others, [number]: net } };
    return correct(board.id, [draw({ loose: [next] })], "Change net");
  };
  return (
    <>
      <h4>Nets of pads</h4>
      {shown.map(({ number }) => (
        <NetProperty
          key={number}
          open={open}
          label={number}
          value={pads[number] ?? null}
          send={(net) => connect(number, net)}
        />
      ))}
      {rest}
    </>
  );
}
