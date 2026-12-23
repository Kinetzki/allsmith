import { useId } from "react";

import type { Feature, FeatureId } from "../../../shared/contract";
import { featureName } from "../../../shared/model/lookup";
import { IconButton } from "../../../shared/ui";

interface StepsFieldProps {
  label: string;
  value: FeatureId[];
  onChange(value: FeatureId[]): void;
  options: Feature[];
  error?: string;
}

/** An ordered choice of steps. The order matters to a loft. */
export function StepsField({ label, value, onChange, options, error }: StepsFieldProps) {
  const id = useId();
  const unused = options.filter((option) => !value.includes(option.id));
  return (
    <div className="ui-field">
      <label htmlFor={id}>{label}</label>
      <div className="ui-field-control">
        <select
          id={id}
          value=""
          disabled={unused.length === 0}
          onChange={(event) => onChange([...value, event.currentTarget.value])}
        >
          <option value="">{unused.length === 0 ? "No more sketches" : "Add a sketch…"}</option>
          {unused.map((option) => (
            <option key={option.id} value={option.id}>
              {option.name}
            </option>
          ))}
        </select>
        <ol className="pn-ordered">
          {value.map((step, index) => (
            <li key={step}>
              <span>
                {index + 1}. {featureName(options, step)}
              </span>
              <IconButton
                icon="close"
                label={`Remove ${featureName(options, step)}`}
                onClick={() => onChange(value.filter((other) => other !== step))}
              />
            </li>
          ))}
        </ol>
        {error && (
          <p className="ui-field-error" role="alert">
            {error}
          </p>
        )}
      </div>
    </div>
  );
}
