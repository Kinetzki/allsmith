import type { AxisRef, BasePlane, DisplayUnits, PlaneRef, ShapeRef } from "../contract";
import type { FormulaSlot } from "../formula/following";
import { DATUM_PLANES } from "../geometry/planes";
import { type Failure, failedPath, fieldReason } from "../ipc/failure";
import { isSameRef, type PickedShape } from "../state/selection";
import { AngleInput, LengthInput, Select } from "../ui";
import { AxisField, type AxisSources } from "./AxisField";
import { FaceField, refuseCurved } from "./FaceField";
import { hasGap, placeError, readable, type Refusal } from "./gaps";
import type { IsLost } from "./useLostShapes";

type Datum = Exclude<BasePlane["type"], "face">;
type Face = ShapeRef | undefined;
type BaseDraft = { type: Datum } | { type: "face"; face: Face };
type TurnedDraft = { type: "turned"; from: BaseDraft; around: AxisRef | undefined; angle: number; offset: number };

/** A plane while it is being entered. What is not picked yet is undefined, and a number that cannot be read is NaN. */
export type PlaneDraft =
  | { type: Datum; offset: number }
  | { type: "face"; face: Face; offset: number }
  | { type: "middle"; first: Face; second: Face; offset: number }
  | TurnedDraft;

interface PlaneFieldProps extends AxisSources, Refusal {
  label: string;
  value: PlaneDraft;
  onChange(value: PlaneDraft): void;
  units: DisplayUnits;
  /** For the number with this name in the plane. */
  formulaAt(number: "offset" | "angle"): FormulaSlot;
  isLost?: IsLost | undefined;
}

const BASES = [...DATUM_PLANES, { value: "face", label: "Flat face" }] as const;
const OPTIONS = [
  ...BASES,
  { value: "middle", label: "Midway between faces" },
  { value: "turned", label: "At an angle" },
] as const;

/** An origin plane or one that faces and edges place. Each can lie at a distance from there. */
export function PlaneField({ label, value, onChange, ...rest }: PlaneFieldProps) {
  const { units, formulaAt, isLost } = rest;
  const error = placeError(value, rest);
  return (
    <>
      <Select
        label={label}
        value={value.type}
        options={OPTIONS}
        error={error.choice}
        onChange={(type) => onChange(changedTo(type, value))}
      />
      {value.type === "face" && (
        <FaceField
          label="Face"
          value={value.face}
          onChange={(face) => onChange({ ...value, face })}
          refuse={refuseCurved}
          isLost={isLost}
          error={error.at("face", "Pick a flat face.")}
        />
      )}
      {value.type === "middle" && (
        <>
          <FaceField
            label="First face"
            value={value.first}
            onChange={(first) => onChange({ ...value, first })}
            refuse={apartFrom(value.second)}
            isLost={isLost}
            error={error.at("first", "Pick a flat face.")}
          />
          <FaceField
            label="Second face"
            value={value.second}
            onChange={(second) => onChange({ ...value, second })}
            refuse={apartFrom(value.first)}
            autoPick={value.first !== undefined}
            isLost={isLost}
            error={error.at("second", "Pick a flat face.")}
          />
        </>
      )}
      {value.type === "turned" && <TurnFields {...rest} value={value} onChange={onChange} />}
      <LengthInput
        label="Offset"
        units={units}
        value={readable(value.offset)}
        formula={formulaAt("offset")}
        onChange={(offset) => onChange({ ...value, offset: offset ?? Number.NaN })}
        error={error.at("offset", "Enter a length.")}
      />
    </>
  );
}

interface TurnFieldsProps extends Omit<PlaneFieldProps, "label" | "value"> {
  value: TurnedDraft;
}

function TurnFields({ value, onChange, units, formulaAt, isLost, earlier, points, ...refusal }: TurnFieldsProps) {
  const { from, around, angle } = value;
  const error = placeError(value, refusal);
  const baseError = error.at("from", "Pick a flat face.");
  return (
    <>
      <Select
        label="Turn"
        value={from.type}
        options={BASES}
        error={from.type === "face" ? undefined : baseError}
        onChange={(type) => onChange({ ...value, from: type === "face" ? { type, face: undefined } : { type } })}
      />
      {from.type === "face" && (
        <FaceField
          label="Face"
          value={from.face}
          onChange={(face) => onChange({ ...value, from: { type: "face", face } })}
          refuse={refuseCurved}
          isLost={isLost}
          error={baseError}
        />
      )}
      <AxisField
        label="Around"
        value={around}
        onChange={(next) => onChange({ ...value, around: next })}
        autoPick={!hasGap(from)}
        {...{ earlier, points, units, isLost }}
        error={error.at("around", "Choose an axis.")}
      />
      <AngleInput
        label="Angle"
        value={readable(angle)}
        formula={formulaAt("angle")}
        onChange={(next) => onChange({ ...value, angle: next ?? Number.NaN })}
        error={error.at("angle", "Enter an angle.")}
      />
    </>
  );
}

const apartFrom = (other: Face) => (shape: PickedShape): string | undefined =>
  refuseCurved(shape) ?? (other && isSameRef(shape.info.reference, other) ? "Pick two different faces." : undefined);

/** Another kind of plane, which begins with what was chosen for the last one. */
function changedTo(type: PlaneDraft["type"], before: PlaneDraft): PlaneDraft {
  const { offset } = before;
  const from = baseOf(before);
  const face = from.type === "face" ? from.face : undefined;
  switch (type) {
    case "face":
      return { type, face, offset };
    case "middle":
      return { type, first: face, second: undefined, offset };
    case "turned":
      return { type, from, around: undefined, angle: 45, offset };
    default:
      return { type, offset };
  }
}

function baseOf(plane: PlaneDraft): BaseDraft {
  switch (plane.type) {
    case "face":
      return { type: "face", face: plane.face };
    case "middle":
      return { type: "face", face: plane.first };
    case "turned":
      return plane.from;
    default:
      return { type: plane.type };
  }
}

/** With a place for the offset, which a plane leaves out when there is none. */
export const draftOfPlane = (plane: PlaneRef): PlaneDraft => ({ offset: 0, ...plane });

export const isCompletePlane = (plane: PlaneDraft): plane is PlaneDraft & PlaneRef => !hasGap(plane);

/** What was refused about a plane, for its field. Nothing when something else was. */
export function refusedPlane(failure: Failure | null): Refusal {
  const path = failedPath(failure);
  const plane = path.indexOf("plane");
  return failure && plane >= 0 ? { error: fieldReason(failure), failedPart: path[plane + 1] } : {};
}
