import type { Axis, DisplayUnits } from "../contract";
import type { Failure } from "../ipc/failure";
import { turnShape } from "../state/session";
import { Button, DeleteButton } from "../ui";
import { correctShape, type ShownShape } from "./corrections";
import { ExactPlace } from "./ExactPlace";
import { fileName, originOf } from "./shapes";
import { useShapeAction } from "./useShapeAction";

const AXES: Axis[] = ["x", "y", "z"];

interface OwnShapeProps {
  shown: ShownShape;
  units: DisplayUnits;
  /** Hears of a refusal when its button or field is gone. */
  onLost(failure: Failure): void;
}

/** A 3D shape of a footprint: where it comes from, and what brings it to its right place. */
export function OwnShape({ shown, units, onLost }: OwnShapeProps) {
  const { reason, run } = useShapeAction(onLost);
  const { footprint, index, shape } = shown;
  const name = fileName(shape.file);
  const buttons = <PlaceButtons onTurn={(about) => run(() => turnShape(footprint, index, about))} />;
  // KiCad's stand where they belong, so what moves them is not in the way.
  const isFromFile = shape.origin?.type === "file";
  const remove = async () => {
    const failure = await correctShape(shown, () => ({ type: "remove_shape", index }), "Remove 3D shape");
    if (failure) throw failure;
  };
  return (
    <>
      <div className="sh-head">
        <div className="sh-words">
          <span title={shape.file}>{name}</span>
          {originOf(shape).map((line) => (
            <span key={line} className="sh-origin">
              {line}
            </span>
          ))}
        </div>
        <DeleteButton label={`Remove ${name}`} onDelete={() => run(remove)} />
      </div>
      {isFromFile && buttons}
      {reason && (
        <p className="ui-field-error" role="alert">
          {reason}
        </p>
      )}
      <details>
        <summary>{isFromFile ? "Exact place and source" : "Place"}</summary>
        {!isFromFile && buttons}
        <ExactPlace shown={shown} units={units} onLost={onLost} />
      </details>
    </>
  );
}

/** Without an axis, the shape goes on to the next of the places that come into question. */
const PlaceButtons = ({ onTurn }: { onTurn(about: Axis | null): void }) => (
  <div className="sh-buttons">
    <Button title="Set it down in another way" onClick={() => onTurn(null)}>
      Next place
    </Button>
    <span className="sh-turns">
      {AXES.map((axis) => {
        const label = `Turn about ${axis.toUpperCase()} by 90°`;
        return (
          <Button key={axis} icon="turn" aria-label={label} title={label} onClick={() => onTurn(axis)}>
            {axis.toUpperCase()}
          </Button>
        );
      })}
    </span>
  </div>
);
