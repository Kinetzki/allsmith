import type { DisplayUnits, ShapeRef } from "../../../shared/contract";
import { FaceField, refuseCurved } from "../../../shared/fields/FaceField";
import { placeError, readable, type Refusal } from "../../../shared/fields/gaps";
import type { IsLost } from "../../../shared/fields/useLostShapes";
import type { FormulaSlot } from "../../../shared/formula/following";
import { Checkbox, LengthInput, Select } from "../../../shared/ui";

/** Where an extrusion ends, or null for one that ends after a distance. The face is undefined until it is picked. */
export type EndDraft = { type: "through_all" } | { type: "face"; face: ShapeRef | undefined; offset: number } | null;

interface ExtrudeEndFieldProps extends Refusal {
  label: string;
  value: EndDraft;
  onChange(value: EndDraft): void;
  units: DisplayUnits;
  formulaAt(place: string): FormulaSlot;
  isLost: IsLost | undefined;
}

export function ExtrudeEndField({ label, value, onChange, units, formulaAt, isLost, ...refusal }: ExtrudeEndFieldProps) {
  const error = placeError(value, refusal);
  return (
    <>
      <Select
        label={label}
        value={value?.type ?? "distance"}
        error={error.choice}
        options={[
          { value: "distance", label: "After a distance" },
          { value: "through_all", label: "Through all" },
          { value: "face", label: "At a face" },
        ]}
        onChange={(type) => {
          if (type === "distance") onChange(null);
          else onChange(type === "face" ? { type, face: undefined, offset: 0 } : { type });
        }}
      />
      {value?.type === "face" && (
        <>
          <FaceField
            label="Face"
            value={value.face}
            onChange={(face) => onChange({ ...value, face })}
            refuse={refuseCurved}
            isLost={isLost}
            error={error.at("face", "Pick a flat face.")}
          />
          <LengthInput
            label="Past the face"
            hint="Below 0 it stops before the face."
            units={units}
            value={readable(value.offset)}
            formula={formulaAt("until.offset")}
            onChange={(offset) => onChange({ ...value, offset: offset ?? Number.NaN })}
            error={error.at("offset", "Enter a length.")}
          />
        </>
      )}
    </>
  );
}

interface OtherSideFieldProps {
  label: string;
  /** Null when it goes to one side only. */
  value: number | null;
  onChange(value: number | null): void;
  units: DisplayUnits;
  formula: FormulaSlot;
  error?: string | undefined;
}

/** How far an extrusion goes to the other side of its sketch as well. */
export function OtherSideField({ label, value, onChange, units, formula, error }: OtherSideFieldProps) {
  return (
    <>
      <Checkbox
        label="Also to the other side"
        value={value !== null}
        onChange={(isWanted) => {
          if (!isWanted) formula.onChange(undefined);
          onChange(isWanted ? Number.NaN : null);
        }}
      />
      {value !== null && (
        <LengthInput
          {...{ label, units, formula, error }}
          value={readable(value)}
          onChange={(distance) => onChange(distance ?? Number.NaN)}
        />
      )}
    </>
  );
}
