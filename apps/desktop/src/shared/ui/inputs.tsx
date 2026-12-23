import { useState } from "react";

import type { DisplayUnits } from "../contract";
import { formatAngle, parseAngle } from "../units/angle";
import { formatLength, type Parsed, parseLength, unitSymbol, withinReach } from "../units/length";
import { Field } from "./Field";

interface InputProps<T> {
  label: string;
  value: T;
  onChange(value: T): void;
  error?: string;
  hint?: string;
  autoFocus?: boolean;
}

interface QuantityProps extends InputProps<number | undefined> {
  format(value: number): string;
  parse(text: string): Parsed;
  suffix: string;
}

/** Keeps what was typed. Reports `undefined` while that is not a valid quantity. */
function QuantityInput({ label, value, onChange, error, hint, autoFocus, format, parse, suffix }: QuantityProps) {
  const [draft, setDraft] = useState<{ text: string; value: number | undefined }>();
  const [touched, setTouched] = useState(false);
  const isCurrent = draft !== undefined && draft.value === value;
  const text = isCurrent ? draft.text : value === undefined ? "" : format(value);
  const parsed = parse(text);
  const ownError = touched && !parsed.ok ? parsed.reason : undefined;
  return (
    <Field label={label} error={ownError ?? error} hint={hint}>
      {(ids) => (
        <span className="ui-quantity">
          <input
            {...ids}
            type="text"
            inputMode="decimal"
            autoComplete="off"
            spellCheck={false}
            autoFocus={autoFocus}
            value={text}
            onFocus={(event) => event.currentTarget.select()}
            onBlur={() => setTouched(text !== "")}
            onChange={(event) => {
              const next = event.currentTarget.value;
              const result = parse(next);
              const amount = result.ok ? result.value : undefined;
              setDraft({ text: next, value: amount });
              setTouched(false);
              onChange(amount);
            }}
          />
          <span aria-hidden="true">{suffix}</span>
        </span>
      )}
    </Field>
  );
}

/** Reads and shows the display unit, reports millimetres. */
export function LengthInput({ units, ...rest }: InputProps<number | undefined> & { units: DisplayUnits }) {
  return (
    <QuantityInput
      key={units}
      {...rest}
      suffix={unitSymbol(units)}
      format={(mm) => formatLength(mm, units)}
      parse={(text) => parseLength(text, units)}
    />
  );
}

export function AngleInput(props: InputProps<number | undefined>) {
  return <QuantityInput {...props} suffix="°" format={formatAngle} parse={parseAngle} />;
}

function parseCount(text: string): Parsed {
  return /^\d+$/.test(text.trim()) ? withinReach(Number(text)) : { ok: false, reason: "Enter a whole number." };
}

export function CountInput(props: InputProps<number | undefined>) {
  return <QuantityInput {...props} suffix="" format={String} parse={parseCount} />;
}

export function TextInput({ label, value, onChange, error, hint, autoFocus }: InputProps<string>) {
  return (
    <Field label={label} error={error} hint={hint}>
      {(ids) => (
        <input
          {...ids}
          type="text"
          autoComplete="off"
          spellCheck={false}
          autoFocus={autoFocus}
          value={value}
          onChange={(event) => onChange(event.currentTarget.value)}
        />
      )}
    </Field>
  );
}

export interface Option<T extends string> {
  value: T;
  label: string;
}

interface SelectProps<T extends string> extends InputProps<T> {
  options: readonly Option<T>[];
}

export function Select<T extends string>({ label, value, onChange, error, hint, options }: SelectProps<T>) {
  return (
    <Field label={label} error={error} hint={hint}>
      {(ids) => (
        <select
          {...ids}
          value={value}
          onChange={(event) => {
            const chosen = options.find((option) => option.value === event.currentTarget.value);
            if (chosen) onChange(chosen.value);
          }}
        >
          {options.some((option) => option.value === value) || <option value={value}>Choose…</option>}
          {options.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </select>
      )}
    </Field>
  );
}

export function Checkbox({ label, value, onChange }: InputProps<boolean>) {
  return (
    <label className="ui-checkbox">
      <input type="checkbox" checked={value} onChange={(event) => onChange(event.currentTarget.checked)} />
      {label}
    </label>
  );
}
