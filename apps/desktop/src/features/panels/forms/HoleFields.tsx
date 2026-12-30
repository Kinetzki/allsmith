import type { DisplayUnits, HoleDepth, HoleStyle } from "../../../shared/contract";
import { placeError, readable, type Refusal } from "../../../shared/fields/gaps";
import type { FormulaSlot } from "../../../shared/formula/following";
import { AngleInput, LengthInput, Select } from "../../../shared/ui";

interface HoleFieldProps<T> extends Refusal {
  label: string;
  value: T;
  onChange(value: T): void;
  units: DisplayUnits;
  /** The formula for the number in this place of the step. */
  formulaAt(place: string): FormulaSlot;
}

export function HoleDepthField({ label, value, onChange, units, formulaAt, ...refusal }: HoleFieldProps<HoleDepth>) {
  const error = placeError(value, refusal);
  return (
    <>
      <Select
        label={label}
        value={value.type}
        error={error.choice}
        options={[
          { value: "through", label: "Through everything" },
          { value: "blind", label: "To a depth" },
        ]}
        onChange={(type) => onChange(type === "through" ? { type } : { type, depth: Number.NaN })}
      />
      {value.type === "blind" && (
        <LengthInput
          label="Hole depth"
          units={units}
          value={readable(value.depth)}
          formula={formulaAt("depth.depth")}
          onChange={(depth) => onChange({ type: "blind", depth: depth ?? Number.NaN })}
          error={error.at("depth", "Enter a length.")}
        />
      )}
    </>
  );
}

export function HoleStyleField({ label, value, onChange, units, formulaAt, ...refusal }: HoleFieldProps<HoleStyle>) {
  const error = placeError(value, refusal);
  return (
    <>
      <Select
        label={label}
        value={value.type}
        error={error.choice}
        options={[
          { value: "simple", label: "None" },
          { value: "counterbore", label: "Counterbore" },
          { value: "countersink", label: "Countersink" },
        ]}
        onChange={(type) => {
          if (type === "simple") onChange({ type });
          else if (type === "counterbore") onChange({ type, diameter: Number.NaN, depth: Number.NaN });
          else onChange({ type, diameter: Number.NaN, angle: 90 });
        }}
      />
      {value.type !== "simple" && (
        <LengthInput
          label="Head diameter"
          units={units}
          value={readable(value.diameter)}
          formula={formulaAt("style.diameter")}
          onChange={(diameter) => onChange({ ...value, diameter: diameter ?? Number.NaN })}
          error={error.at("diameter", "Enter a length.")}
        />
      )}
      {value.type === "counterbore" && (
        <LengthInput
          label="Head depth"
          units={units}
          value={readable(value.depth)}
          formula={formulaAt("style.depth")}
          onChange={(depth) => onChange({ ...value, depth: depth ?? Number.NaN })}
          error={error.at("depth", "Enter a length.")}
        />
      )}
      {value.type === "countersink" && (
        <AngleInput
          label="Head angle"
          value={readable(value.angle)}
          formula={formulaAt("style.angle")}
          onChange={(angle) => onChange({ ...value, angle: angle ?? Number.NaN })}
          error={error.at("angle", "Enter an angle.")}
        />
      )}
    </>
  );
}
