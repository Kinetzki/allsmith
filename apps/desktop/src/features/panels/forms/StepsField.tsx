import { useId } from "react";

import type { Feature, FeatureId } from "../../../shared/contract";
import { featureName } from "../../../shared/model/lookup";
import { IconButton } from "../../../shared/ui";

interface StepsFieldProps {
  label: string;
  value: FeatureId[];
  onChange(value: FeatureId[]): void;
  options: Feature[];
  noun: "sketch" | "step";
  /** Whether the order matters, as it does to a loft. */
  isOrdered?: boolean;
  error?: string | undefined;
}

export function StepsField({ label, value, onChange, options, noun, isOrdered = false, error }: StepsFieldProps) {
  const id = useId();
  const unused = options.filter((option) => !value.includes(option.id));
  const List = isOrdered ? "ol" : "ul";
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
          <option value="">
            {unused.length > 0 ? `Add a ${noun}…` : `No more ${noun === "sketch" ? "sketches" : "steps"}`}
          </option>
          {unused.map((option) => (
            <option key={option.id} value={option.id}>
              {option.name}
            </option>
          ))}
        </select>
        <List className="pn-steps">
          {value.map((step, index) => (
            <li key={step}>
              <span>
                {isOrdered && `${index + 1}. `}
                {featureName(options, step)}
              </span>
              <IconButton
                icon="close"
                label={`Remove ${featureName(options, step)}`}
                onClick={() => onChange(value.filter((other) => other !== step))}
              />
            </li>
          ))}
        </List>
        {error && (
          <p className="ui-field-error" role="alert">
            {error}
          </p>
        )}
      </div>
    </div>
  );
}
