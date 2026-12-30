import type { Footprint } from "../contract";
import type { Failure } from "../ipc/failure";
import { ChooseShape } from "./ChooseShape";
import { fileName, originOf } from "./shapes";

interface ShapesOfProps {
  footprint: Footprint;
  /** Hears of a refusal when the button is gone. */
  onLost(failure: Failure): void;
}

/** The 3D shapes of a footprint and where they come from. */
export const ShapesOf = ({ footprint, onLost }: ShapesOfProps) => (
  <ChooseShape
    footprint={footprint}
    hint={footprint.models.length > 0 ? "Adds another 3D shape." : undefined}
    onLost={onLost}
  >
    {footprint.models.length === 0 ? (
      <p>None. Components with it are shown as simple parts.</p>
    ) : (
      <ul>
        {footprint.models.map((shape, index) => (
          <li key={index}>
            <span title={shape.file}>{fileName(shape.file)}</span>
            {originOf(shape).map((line) => (
              <span key={line} className="sh-origin">
                {line}
              </span>
            ))}
          </li>
        ))}
      </ul>
    )}
  </ChooseShape>
);
