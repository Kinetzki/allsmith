import { memo, type ReactNode, useId, useState } from "react";

import type { DisplayUnits } from "../contract";
import { formatAngle, parseAngle } from "../units/angle";
import { formatLength, type Parsed, parseLength, trimmed, unitSymbol, withinReach } from "../units/length";
import { formatQuantity, parseQuantity } from "../units/quantity";
import { Field } from "./Field";

interface InputProps<T> {
  label: string;
  value: T;
  onChange(value: T): void;
  error?: string;
  hint?: string;
  autoFocus?: boolean;
}

export interface QuantityInputProps extends InputProps<number | undefined> {
  /** Takes the place of `onChange` for an empty input, where that says something else than one that cannot be read. */
  onEmpty?(): void;
  /** In place of a value, as long as there is none. */
  placeholder?: string | undefined;
}

interface QuantityProps extends QuantityInputProps {
  format(value: number): string;
  parse(text: string): Parsed;
  suffix: string;
}

/** Keeps what was typed. Reports `undefined` while that is not a valid quantity. */
function QuantityInput(props: QuantityProps) {
  const { label, value, onChange, onEmpty, error, hint, autoFocus, placeholder, format, parse, suffix } = props;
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
            placeholder={placeholder}
            value={text}
            onFocus={(event) => event.currentTarget.select()}
            onBlur={() => setTouched(text !== "")}
            onChange={(event) => {
              const next = event.currentTarget.value;
              const result = parse(next);
              const amount = result.ok ? result.value : undefined;
              setDraft({ text: next, value: amount });
              setTouched(false);
              if (onEmpty && next.trim() === "") onEmpty();
              else onChange(amount);
            }}
          />
          <span aria-hidden="true">{suffix}</span>
        </span>
      )}
    </Field>
  );
}

/** Reads and shows the display unit, reports millimetres. */
export function LengthInput({ units, ...rest }: QuantityInputProps & { units: DisplayUnits }) {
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

export function AngleInput(props: QuantityInputProps) {
  return <QuantityInput {...props} suffix="°" format={formatAngle} parse={parseAngle} />;
}

/** So many digits of what was typed are shown again. */
const TYPED_DIGITS = 12;

/** Volts, ohms, seconds and the like, with the prefix that suits the value. Reports the unit itself. */
export const ElectricInput = ({ unit, ...rest }: QuantityInputProps & { unit: string }) => (
  <QuantityInput
    key={unit}
    {...rest}
    suffix=""
    format={(value) => formatQuantity(value, unit, TYPED_DIGITS).replace("\u00a0", " ")}
    parse={(text) => parseQuantity(text, unit)}
  />
);

function parseCount(text: string): Parsed {
  return /^\d+$/.test(text.trim()) ? withinReach(Number(text)) : { ok: false, reason: "Enter a whole number." };
}

export function CountInput(props: QuantityInputProps) {
  return <QuantityInput {...props} suffix="" format={String} parse={parseCount} />;
}

const PERCENT = /^([+-]?(?:\d+\.?\d*|\.\d+))\s*%?$/;

function parsePercent(text: string): Parsed {
  const [, amount] = PERCENT.exec(text.trim()) ?? [];
  return amount === undefined ? { ok: false, reason: "Enter a number such as 5 or -10." } : withinReach(Number(amount) / 100);
}

/** Shows a part as percent. */
export function PercentInput(props: QuantityInputProps) {
  return <QuantityInput {...props} suffix="%" format={(part) => trimmed(part * 100, 4)} parse={parsePercent} />;
}

/** A share of something, from nothing to all of it, in steps of 1 %. */
export function Slider({ label, value, onChange, error, hint }: InputProps<number>) {
  const percent = `${Math.round(value * 100)} %`;
  return (
    <Field label={label} error={error} hint={hint}>
      {(ids) => (
        <span className="ui-slider">
          <input
            {...ids}
            type="range"
            min={0}
            max={100}
            value={Math.round(value * 100)}
            aria-valuetext={percent}
            onChange={({ currentTarget }) => onChange(currentTarget.valueAsNumber / 100)}
          />
          <span>{percent}</span>
        </span>
      )}
    </Field>
  );
}

export interface TextInputProps extends InputProps<string> {
  maxLength?: number;
  /** In place of a value, as long as there is none. */
  placeholder?: string;
  /** Offered while typing, if it is a single line. */
  suggestions?: string[];
  hasLines?: boolean;
}

export function TextInput({ label, value, onChange, error, hint, suggestions, hasLines, ...rest }: TextInputProps) {
  const list = useId();
  const common = {
    ...rest,
    autoComplete: "off",
    spellCheck: false,
    value,
    onChange: ({ currentTarget }: { currentTarget: { value: string } }) => onChange(currentTarget.value),
  };
  return (
    <Field label={label} error={error} hint={hint}>
      {(ids) =>
        hasLines ? (
          <textarea {...ids} {...common} rows={3} />
        ) : (
          <>
            <input {...ids} {...common} type="text" list={suggestions && list} />
            {suggestions && <Suggestions id={list} words={suggestions} />}
          </>
        )
      }
    </Field>
  );
}

/** There can be thousands, which need not be looked through again at every key. */
const Suggestions = memo(function Suggestions({ id, words }: { id: string; words: string[] }) {
  return (
    <datalist id={id}>
      {words.map((word) => (
        <option key={word} value={word} />
      ))}
    </datalist>
  );
});

export interface Option<T extends string> {
  value: T;
  label: string;
  /** The heading that it is listed under. */
  group?: string;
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
          {options.map(({ group }) => group).filter(isFirst).map((group) => {
            const shown = options
              .filter((option) => option.group === group)
              .map((option) => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ));
            return group === undefined ? shown : <optgroup key={group} label={group}>{shown}</optgroup>;
          })}
        </select>
      )}
    </Field>
  );
}

const isFirst = <T,>(item: T, index: number, items: T[]): boolean => items.indexOf(item) === index;

interface CheckboxProps extends Pick<InputProps<boolean>, "onChange"> {
  label: ReactNode;
  /** Nothing when several things differ in it. */
  value: boolean | undefined;
  disabled?: boolean;
  tabIndex?: number;
}

export function Checkbox({ label, value, disabled, tabIndex, onChange }: CheckboxProps) {
  return (
    <label className="ui-checkbox">
      <input
        type="checkbox"
        ref={(input) => {
          if (input) input.indeterminate = value === undefined;
        }}
        checked={value ?? false}
        disabled={disabled}
        tabIndex={tabIndex}
        onChange={(event) => onChange(event.currentTarget.checked)}
      />
      {label}
    </label>
  );
}
