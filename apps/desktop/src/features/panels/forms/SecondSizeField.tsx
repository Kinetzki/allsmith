import type { DisplayUnits, ShapeRef } from "../../../shared/contract";
import { FaceField } from "../../../shared/fields/FaceField";
import { placeError, readable, type Refusal } from "../../../shared/fields/gaps";
import type { IsLost } from "../../../shared/fields/useLostShapes";
import type { FormulaSlot } from "../../../shared/formula/following";
import { Checkbox, LengthInput } from "../../../shared/ui";

/** The other distance of an uneven chamfer, or null for an even one. The face is undefined until it is picked. */
export type SecondDraft = { distance: number; on: ShapeRef | undefined } | null;

interface SecondSizeFieldProps extends Refusal {
  label: string;
  value: SecondDraft;
  onChange(value: SecondDraft): void;
  units: DisplayUnits;
  formulaAt(place: string): FormulaSlot;
  isLost: IsLost | undefined;
}

export function SecondSizeField({ label, value, onChange, units, formulaAt, isLost, ...refusal }: SecondSizeFieldProps) {
  const error = placeError(value, refusal);
  return (
    <>
      <Checkbox
        label="Two different distances"
        value={value !== null}
        onChange={(isUneven) => onChange(isUneven ? { distance: Number.NaN, on: undefined } : null)}
      />
      {value && (
        <>
          <LengthInput
            label={label}
            units={units}
            value={readable(value.distance)}
            formula={formulaAt("second.distance")}
            onChange={(distance) => onChange({ ...value, distance: distance ?? Number.NaN })}
            error={error.at("distance", "Enter a length.")}
          />
          <FaceField
            label="Measured on"
            value={value.on}
            onChange={(on) => onChange({ ...value, on })}
            prompt="Pick a face at the edges"
            // Edges can be added to a chamfer that has its face already.
            autoPick={value.on === undefined}
            isLost={isLost}
            error={error.at("on", "Pick a face.")}
          />
        </>
      )}
    </>
  );
}
