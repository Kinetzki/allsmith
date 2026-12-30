import { useState } from "react";

import type { BoardTool as Wish } from "../../../shared/contract";
import { LengthInput } from "../../../shared/ui";
import { netAmong } from "../model/nets";
import { type FormProps, WishForm } from "../work/WishForm";

/** Tracks of a net get as wide as they should be, or as wide as there is room. */
export function WidenForm({ open, selected }: FormProps) {
  const [width, setWidth] = useState<number | undefined>(1);
  const net = netAmong(selected);
  const wish: Wish | undefined = net === undefined || width === undefined ? undefined : { type: "widen", nets: [net], width };
  const about =
    net === undefined
      ? "Select a net."
      : `Tracks of ${net} that are narrower get this wide, or as wide as the rules allow. Wider ones stay as they are.`;
  return (
    <WishForm open={open} title="Widen tracks" wish={wish} action="Widen" about={about}>
      <LengthInput label="Width" units={open.project.units} value={width} onChange={setWidth} />
    </WishForm>
  );
}
