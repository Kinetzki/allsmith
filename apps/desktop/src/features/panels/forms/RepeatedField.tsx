import type { Feature, FeatureId } from "../../../shared/contract";
import { Select } from "../../../shared/ui";
import { StepsField } from "./StepsField";

interface RepeatedFieldProps {
  label: string;
  value: FeatureId[];
  onChange(value: FeatureId[]): void;
  /** The steps that can be repeated. */
  options: Feature[];
  error?: string | undefined;
  /** The position of the step that the session refused, if it named one. */
  failedPart?: string | undefined;
}

/** A step to repeat, with those that are repeated together with it. */
export function RepeatedField({ label, value, onChange, options, error, failedPart }: RepeatedFieldProps) {
  const [first, ...others] = value;
  const rest = options.filter(({ id }) => id !== first);
  const isOther = Number(failedPart) > 0;
  return (
    <>
      <Select
        label={label}
        value={first ?? ""}
        options={options.map(({ id, name }) => ({ value: id, label: name }))}
        onChange={(step) => onChange([step, ...others.filter((other) => other !== step)])}
        error={isOther ? undefined : error}
      />
      {first !== undefined && rest.length + others.length > 0 && (
        <StepsField
          label="Together with"
          noun="step"
          value={others}
          options={rest}
          onChange={(next) => onChange([first, ...next])}
          error={isOther ? error : undefined}
        />
      )}
    </>
  );
}
