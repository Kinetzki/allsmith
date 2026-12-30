import type { DisplayUnits, PlaneRef } from "../contract";
import type { FormulaSlot } from "../formula/following";
import { DATUM_PLANES } from "../geometry/planes";
import type { PickedShape } from "../state/selection";
import { LengthInput, Select } from "../ui";
import { ShapesField } from "./ShapesField";
import type { IsLost } from "./useLostShapes";

interface PlaneFieldProps {
  label: string;
  value: PlaneRef | undefined;
  onChange(value: PlaneRef | undefined): void;
  units: DisplayUnits;
  /** For the offset. */
  formula?: FormulaSlot;
  isLost?: IsLost | undefined;
  error?: string;
}

const OPTIONS = [...DATUM_PLANES, { value: "face", label: "Flat face" }] as const;

export const refuseCurved = (shape: PickedShape): string | undefined =>
  "surface" in shape.info && shape.info.surface === "plane" ? undefined : "Pick a flat face.";

/** One of the origin planes with an offset, or a flat face. `undefined` while incomplete. */
export function PlaneField({ label, value, onChange, units, formula, isLost, error }: PlaneFieldProps) {
  const type = value?.type ?? "face";
  return (
    <>
      <Select
        label={label}
        value={type}
        options={OPTIONS}
        onChange={(next) => onChange(next === "face" ? undefined : { type: next, offset: 0 })}
      />
      {type === "face" ? (
        <ShapesField
          label="Face"
          accepts={["face"]}
          single
          autoPick
          refuse={refuseCurved}
          isLost={isLost}
          prompt="Pick a flat face"
          value={value?.type === "face" ? [{ instance: null, shape: value.face }] : []}
          onChange={([target]) => onChange(target && { type: "face", face: target.shape })}
          error={error}
        />
      ) : (
        <OffsetInput key={type} plane={type} {...{ value, onChange, units, formula, error }} />
      )}
    </>
  );
}

function OffsetInput({
  plane,
  value,
  onChange,
  units,
  formula,
  error,
}: Omit<PlaneFieldProps, "label" | "isLost"> & { plane: "xy" | "xz" | "yz" }) {
  const offset = value && value.type !== "face" ? value.offset : undefined;
  return (
    <LengthInput
      label="Offset"
      units={units}
      formula={formula}
      value={Number.isNaN(offset) ? undefined : offset}
      onChange={(next) => onChange({ type: plane, offset: next ?? Number.NaN })}
      error={error}
    />
  );
}

/** An unreadable offset is kept as NaN, so that the plane choice survives while typing. */
export const isCompletePlane = (plane: PlaneRef | undefined): plane is PlaneRef =>
  plane !== undefined && (plane.type === "face" || Number.isFinite(plane.offset));
