import type { DisplayUnits, Footprint } from "../contract";
import type { Failure } from "../ipc/failure";
import { OwnShape } from "./OwnShape";

interface ShapeListProps {
  footprint: Footprint;
  units: DisplayUnits;
  /** Hears of a refusal when its button or field is gone. */
  onLost(failure: Failure): void;
}

/** The 3D shapes of a footprint, each with what corrects it. */
export const ShapeList = ({ footprint: { id, models }, units, onLost }: ShapeListProps) => (
  <ul>
    {models.map((shape, index) => (
      <li key={`${index} ${shape.copy ?? shape.file}`}>
        <OwnShape shown={{ footprint: id, index, shape }} units={units} onLost={onLost} />
      </li>
    ))}
  </ul>
);
