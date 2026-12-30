import type { DisplayUnits } from "../../../shared/contract";
import { useSession } from "../../../shared/state/session";
import { Button, IconButton, RangeInput } from "../../../shared/ui";
import { formatLengthWithUnit } from "../../../shared/units/length";
import { AXES, type SectionView } from "./setting";

const MILLIMETERS: DisplayUnits = "millimeters";

/** Moves the cut through a model that is cut open. */
export function SectionBar({ section: { axis, at, ends, step, turnTo, moveTo, flip } }: { section: SectionView }) {
  const units = useSession(({ snapshot }) => snapshot?.project.units ?? MILLIMETERS);
  return (
    <div className="vp-bar vp-section">
      <div className="ui-toolbar" role="group" aria-label="Cut across">
        {AXES.map((one) => (
          <Button key={one} variant="quiet" aria-pressed={one === axis} onClick={() => turnTo(one)}>
            {one.toUpperCase()}
          </Button>
        ))}
      </div>
      <IconButton icon="flip" label="Show the other side" onClick={flip} />
      <RangeInput
        label="Cut at"
        value={at}
        {...{ ends, step }}
        text={formatLengthWithUnit(at, units)}
        onChange={moveTo}
      />
    </div>
  );
}
