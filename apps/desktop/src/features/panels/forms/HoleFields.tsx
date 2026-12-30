import type { DisplayUnits, HoleDepth, HoleStyle } from "../../../shared/contract";
import type { FormulaSlot } from "../../../shared/formula/following";
import { AngleInput, LengthInput, Select } from "../../../shared/ui";

interface HoleFieldProps<T> {
  label: string;
  value: T;
  onChange(value: T): void;
  units: DisplayUnits;
  /** The formula for the number in this place of the step. */
  formulaAt(place: string): FormulaSlot;
  error?: string;
  /** The number in `value` that the session refused. */
  failedPart?: string;
}

const number = (value: number) => (Number.isNaN(value) ? undefined : value);

/** An error stands at the numbers that are missing, at the one that was refused, or else at the choice above them. */
function placeError({ value, error, failedPart }: Pick<HoleFieldProps<HoleDepth | HoleStyle>, "value" | "error" | "failedPart">) {
  const numbers = new Map<string, unknown>(Object.entries(value).filter(([part]) => part !== "type"));
  const isAtNumber = [...numbers].some(([part, amount]) => part === failedPart || Number.isNaN(amount));
  const at = (part: string, missing: string) =>
    error && Number.isNaN(numbers.get(part)) ? missing : part === failedPart ? error : undefined;
  return { choice: isAtNumber ? undefined : error, at };
}

export function HoleDepthField({ label, value, onChange, units, formulaAt, ...rest }: HoleFieldProps<HoleDepth>) {
  const error = placeError({ value, ...rest });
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
          value={number(value.depth)}
          formula={formulaAt("depth.depth")}
          onChange={(depth) => onChange({ type: "blind", depth: depth ?? Number.NaN })}
          error={error.at("depth", "Enter a length.")}
        />
      )}
    </>
  );
}

export function HoleStyleField({ label, value, onChange, units, formulaAt, ...rest }: HoleFieldProps<HoleStyle>) {
  const error = placeError({ value, ...rest });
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
          value={number(value.diameter)}
          formula={formulaAt("style.diameter")}
          onChange={(diameter) => onChange({ ...value, diameter: diameter ?? Number.NaN })}
          error={error.at("diameter", "Enter a length.")}
        />
      )}
      {value.type === "counterbore" && (
        <LengthInput
          label="Head depth"
          units={units}
          value={number(value.depth)}
          formula={formulaAt("style.depth")}
          onChange={(depth) => onChange({ ...value, depth: depth ?? Number.NaN })}
          error={error.at("depth", "Enter a length.")}
        />
      )}
      {value.type === "countersink" && (
        <AngleInput
          label="Head angle"
          value={number(value.angle)}
          formula={formulaAt("style.angle")}
          onChange={(angle) => onChange({ ...value, angle: angle ?? Number.NaN })}
          error={error.at("angle", "Enter an angle.")}
        />
      )}
    </>
  );
}
