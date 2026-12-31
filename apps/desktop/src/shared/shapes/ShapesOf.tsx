import type { DisplayUnits, Footprint } from "../contract";
import type { Failure } from "../ipc/failure";
import { ChooseShape } from "./ChooseShape";
import { ShapeList } from "./ShapeList";

interface ShapesOfProps {
  footprint: Footprint;
  units: DisplayUnits;
  /** Hears of a refusal when its button or field is gone. */
  onLost(failure: Failure): void;
}

/** The 3D shapes of a footprint and where they come from. */
export const ShapesOf = ({ footprint, units, onLost }: ShapesOfProps) => (
  <ChooseShape
    footprint={footprint}
    units={units}
    hint={footprint.models.length > 0 ? "Adds another 3D shape." : undefined}
    onLost={onLost}
  >
    {footprint.models.length === 0 ? (
      <p>None. Components with it are shown as simple parts.</p>
    ) : (
      <ShapeList footprint={footprint} units={units} onLost={onLost} />
    )}
  </ChooseShape>
);
