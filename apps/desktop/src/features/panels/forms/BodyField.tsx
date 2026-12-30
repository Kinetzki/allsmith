import { useId } from "react";

import type { BodyId, Feature } from "../../../shared/contract";
import { bodyName } from "../../../shared/model/lookup";
import { isSameBody } from "../../../shared/state/topology";
import { Checkbox, type Option, Select } from "../../../shared/ui";

interface BodyFieldProps {
  label: string;
  value: BodyId | null | undefined;
  onChange(value: BodyId | null): void;
  /** Allows leaving the choice to the session, which takes the latest body. */
  isOptional: boolean;
  bodies: BodyId[];
  features: Feature[];
  error?: string;
}

const LATEST = "latest";
const keyOf = ({ feature, index }: BodyId) => `${feature}:${index}`;

/** Keeps a saved body in the list even when it does not exist at the moment. */
const withSaved = (bodies: BodyId[], saved: BodyId | null | undefined) =>
  saved && !bodies.some((body) => isSameBody(body, saved)) ? [...bodies, saved] : bodies;

export function BodyField({ label, value, onChange, isOptional, bodies, features, error }: BodyFieldProps) {
  const known = withSaved(bodies, value);
  const options: Option<string>[] = [
    ...(isOptional ? [{ value: LATEST, label: "The latest body" }] : []),
    ...known.map((body) => ({ value: keyOf(body), label: bodyName(features, body) })),
  ];
  return (
    <Select
      label={label}
      value={value ? keyOf(value) : value === null ? LATEST : ""}
      options={options}
      onChange={(next) => onChange(known.find((body) => keyOf(body) === next) ?? null)}
      error={error}
    />
  );
}

interface BodiesFieldProps {
  label: string;
  value: BodyId[];
  onChange(value: BodyId[]): void;
  bodies: BodyId[];
  features: Feature[];
  error?: string;
}

export function BodiesField({ label, value, onChange, bodies, features, error }: BodiesFieldProps) {
  const id = useId();
  const known = value.reduce(withSaved, bodies);
  return (
    <div className="ui-field" role="group" aria-labelledby={id}>
      <span className="ui-field-label" id={id}>
        {label}
      </span>
      <div className="ui-field-control">
        {known.map((body) => (
          <Checkbox
            key={keyOf(body)}
            label={bodyName(features, body)}
            value={value.some((other) => isSameBody(other, body))}
            onChange={(isChosen) =>
              onChange(isChosen ? [...value, body] : value.filter((other) => !isSameBody(other, body)))
            }
          />
        ))}
        {known.length === 0 && <p className="ui-field-hint">There is no body to choose.</p>}
        {error && (
          <p className="ui-field-error" role="alert">
            {error}
          </p>
        )}
      </div>
    </div>
  );
}
