import type { BodyId, BodyOperation, Feature } from "../../../shared/contract";
import { Select } from "../../../shared/ui";
import { BodyField } from "./BodyField";

interface OperationFieldProps {
  label: string;
  value: BodyOperation;
  onChange(value: BodyOperation): void;
  bodies: BodyId[];
  features: Feature[];
  error?: string;
}

const OPTIONS = [
  { value: "new_body", label: "New body" },
  { value: "join", label: "Join to a body" },
  { value: "cut", label: "Cut from a body" },
  { value: "intersect", label: "Keep the overlap" },
] as const;

/** What happens to the solid that a step makes. */
export function OperationField({ label, value, onChange, bodies, features, error }: OperationFieldProps) {
  return (
    <>
      <Select
        label={label}
        value={value.type}
        options={OPTIONS}
        onChange={(type) => onChange(type === "new_body" ? { type } : { type, target: null })}
        error={value.type === "new_body" ? error : undefined}
      />
      {value.type !== "new_body" && (
        <BodyField
          label="Body"
          isOptional
          value={value.target}
          onChange={(target) => onChange({ type: value.type, target })}
          bodies={bodies}
          features={features}
          error={error}
        />
      )}
    </>
  );
}
