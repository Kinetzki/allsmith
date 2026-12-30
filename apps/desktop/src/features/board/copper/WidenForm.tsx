import { useState } from "react";

import type { BoardTool as Wish } from "../../../shared/contract";
import { formatLengthWithUnit } from "../../../shared/units/length";
import { formatQuantity } from "../../../shared/units/quantity";
import { classOf } from "../model/netClasses";
import { netAmong } from "../model/nets";
import { type FormProps, OptionalLength, type Typed, WishForm } from "../work/WishForm";

/** In mm, for a net without a current. */
const USUAL_WIDTH = 1;

/** Tracks of a net get as wide as typed or as their current asks for, or as wide as there is room. */
export function WidenForm({ open, selected }: FormProps) {
  const { project, board } = open;
  const [typed, setTyped] = useState<Typed>(null);
  const net = netAmong(selected);
  const { current } = classOf(board.rules, net ?? null).values;
  const amperes = current === undefined ? undefined : formatQuantity(current, "A");
  // The app works out itself what a current asks for.
  const width = typed === null && amperes === undefined ? USUAL_WIDTH : typed;
  const wish: Wish | undefined = net === undefined || width === undefined ? undefined : { type: "widen", nets: [net], width };
  const wanted = width === null ? `as wide as ${amperes} ask for` : "this wide";
  const about =
    net === undefined
      ? "Select a net."
      : `Tracks of ${net} that are narrower get ${wanted}, or as wide as the rules allow. Wider ones stay as they are.`;
  return (
    <WishForm open={open} title="Widen tracks" wish={wish} action="Widen" about={about}>
      <OptionalLength
        label="Width"
        units={project.units}
        value={typed}
        onChange={setTyped}
        without={amperes === undefined ? formatLengthWithUnit(USUAL_WIDTH, project.units) : `For ${amperes}`}
      />
    </WishForm>
  );
}
