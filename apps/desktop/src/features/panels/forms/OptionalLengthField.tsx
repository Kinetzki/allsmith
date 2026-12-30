import type { DisplayUnits } from "../../../shared/contract";
import { readable } from "../../../shared/fields/gaps";
import type { FormulaSlot } from "../../../shared/formula/following";
import { Checkbox, LengthInput } from "../../../shared/ui";

interface OptionalLengthFieldProps {
  label: string;
  /** What the user says yes to for entering one. */
  question: string;
  value: number | null;
  onChange(value: number | null): void;
  units: DisplayUnits;
  formula: FormulaSlot;
  error?: string | undefined;
}

export function OptionalLengthField({ question, value, onChange, ...input }: OptionalLengthFieldProps) {
  return (
    <>
      <Checkbox
        label={question}
        value={value !== null}
        onChange={(isWanted) => {
          if (!isWanted) input.formula.onChange(undefined);
          onChange(isWanted ? Number.NaN : null);
        }}
      />
      {value !== null && (
        <LengthInput {...input} value={readable(value)} onChange={(length) => onChange(length ?? Number.NaN)} />
      )}
    </>
  );
}
