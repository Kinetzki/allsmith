import { type ReactNode, useId } from "react";

export interface FieldIds {
  id: string;
  "aria-describedby"?: string;
  "aria-invalid"?: true;
}

interface FieldProps {
  label: string;
  error?: string;
  hint?: string;
  children: (ids: FieldIds) => ReactNode;
}

/** A label, one control and what is wrong with it. */
export function Field({ label, error, hint, children }: FieldProps) {
  const id = useId();
  const noteId = `${id}-note`;
  const note = error ?? hint;
  return (
    <div className="ui-field">
      <label htmlFor={id}>{label}</label>
      <div className="ui-field-control">
        {children({ id, ...(note ? { "aria-describedby": noteId } : {}), ...(error ? { "aria-invalid": true } : {}) })}
        {note && (
          <p id={noteId} className={error ? "ui-field-error" : "ui-field-hint"} role={error ? "alert" : undefined}>
            {note}
          </p>
        )}
      </div>
    </div>
  );
}
