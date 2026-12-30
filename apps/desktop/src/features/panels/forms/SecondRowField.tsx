import type { AxisRef, DisplayUnits } from "../../../shared/contract";
import { AxisField, type AxisSources } from "../../../shared/fields/AxisField";
import { placeError, readable, type Refusal } from "../../../shared/fields/gaps";
import type { IsLost } from "../../../shared/fields/useLostShapes";
import type { FormulaSlot } from "../../../shared/formula/following";
import { Checkbox, CountInput, LengthInput } from "../../../shared/ui";

/** The other direction of a grid, or null for a single row. The axis is undefined until its edge is picked. */
export type SecondRowDraft = { axis: AxisRef | undefined; spacing: number; count: number } | null;

interface SecondRowFieldProps extends AxisSources, Refusal {
  label: string;
  value: SecondRowDraft;
  onChange(value: SecondRowDraft): void;
  /** What a new one begins with. */
  initial: SecondRowDraft;
  units: DisplayUnits;
  formulaAt(place: string): FormulaSlot;
  isLost: IsLost | undefined;
}

export function SecondRowField(props: SecondRowFieldProps) {
  const { label, value, onChange, initial, units, formulaAt, isLost, earlier, points, ...refusal } = props;
  const error = placeError(value, refusal);
  return (
    <>
      <Checkbox
        label="In a second direction too"
        value={value !== null}
        onChange={(isGrid) => onChange(isGrid ? initial : null)}
      />
      {value && (
        <>
          <AxisField
            label={label}
            value={value.axis}
            onChange={(axis) => onChange({ ...value, axis })}
            {...{ earlier, points, units, isLost }}
            error={error.at("axis", "Choose an axis.")}
          />
          <LengthInput
            label="Second spacing"
            units={units}
            value={readable(value.spacing)}
            formula={formulaAt("second.spacing")}
            onChange={(spacing) => onChange({ ...value, spacing: spacing ?? Number.NaN })}
            error={error.at("spacing", "Enter a length.")}
          />
          <CountInput
            label="Second count"
            value={readable(value.count)}
            formula={formulaAt("second.count")}
            onChange={(count) => onChange({ ...value, count: count ?? Number.NaN })}
            error={error.at("count", "Enter a whole number.")}
          />
        </>
      )}
    </>
  );
}
