import { memo, type ReactNode, useId, useRef, useState } from "react";

import type { DisplayUnits } from "../contract";
import type { FormulaSlot } from "../formula/following";
import { countIn, formulaIn, startOf, workOut } from "../formula/workOut";
import { formatAngle, parseAngle } from "../units/angle";
import { formatLength, type Parsed, parseLength, trimmed, unitSymbol, withinReach } from "../units/length";
import { formatQuantity, parseQuantity } from "../units/quantity";
import { formatDensity, parseDensity } from "../units/weight";
import { Field } from "./Field";
import { useOfferedNames } from "./useOfferedNames";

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
  /** Lets the user type a formula. Its result takes the place of `value`, and `onChange` hears of plain numbers only. */
  formula?: FormulaSlot | undefined;
}

interface QuantityProps extends QuantityInputProps {
  format(value: number): string;
  parse(text: string): Parsed;
  /** Whether what a formula gives can stand here. */
  check?(result: number): Parsed;
  suffix: string;
}

interface Typed {
  text: string;
  value: number | undefined;
  formula: string | undefined;
}

/** Keeps what was typed. Reports `undefined` while that is not a valid quantity. */
function QuantityInput(props: QuantityProps) {
  const { label, value, onChange, onEmpty, error, hint, autoFocus, placeholder, format, parse, suffix, formula } = props;
  const { check = withinReach } = props;
  const [typed, setTyped] = useState<Typed>();
  const [touched, setTouched] = useState(false);
  /** What the field had when the user began to type. */
  const before = useRef<Omit<Typed, "text">>(undefined);

  const isCurrent = typed && typed.formula === formula?.text && (typed.formula !== undefined || typed.value === value);
  const kept = formula?.text === undefined ? (value === undefined ? "" : format(value)) : `= ${formula.text}`;
  const text = isCurrent ? typed.text : kept;
  const result = formula?.text === undefined ? undefined : workOut(formula.text, formula.numbers);
  const parsed: Parsed = !result ? parse(text) : result.ok ? check(result.value) : result;

  const change = (next: string) => {
    before.current ??= { value, formula: formula?.text };
    const nextFormula = formula && formulaIn(next);
    const read = nextFormula === undefined ? parse(next) : undefined;
    const amount = read?.ok ? read.value : undefined;
    setTyped({ text: next, value: amount, formula: nextFormula });
    setTouched(false);
    if (nextFormula !== formula?.text) formula?.onChange(nextFormula);
    if (nextFormula !== undefined) return;
    if (onEmpty && next.trim() === "") onEmpty();
    else onChange(amount);
  };
  const names = useOfferedNames(formula?.numbers ?? [], change);

  const goBack = () => {
    if (!before.current) return;
    formula?.onChange(before.current.formula);
    onChange(before.current.value);
    before.current = undefined;
    setTyped(undefined);
  };

  const isStillTyped = names.isOpen || (result?.ok === false && result.isUnfinished);
  const isTold = touched || (result && (error !== undefined || !isStillTyped));
  const ownError = isTold && !parsed.ok ? parsed.reason : undefined;
  return (
    <Field label={label} error={ownError ?? error} hint={hint}>
      {(ids) => (
        <span className={result ? "ui-quantity ui-worked-out" : "ui-quantity"}>
          <input
            {...ids}
            {...(formula && names.props)}
            type="text"
            inputMode={formula ? undefined : "decimal"}
            autoComplete="off"
            spellCheck={false}
            autoFocus={autoFocus}
            placeholder={placeholder}
            value={text}
            onFocus={(event) => event.currentTarget.select()}
            onBlur={() => {
              setTouched(text !== "");
              names.close();
              before.current = undefined;
            }}
            onChange={({ currentTarget }) => {
              change(currentTarget.value);
              names.look(currentTarget, formula && startOf(currentTarget.value));
            }}
            onKeyDown={(event) => {
              names.onKeyDown(event);
              const isFormulaNew = formula && before.current?.formula !== formula.text;
              if (event.key !== "Escape" || event.defaultPrevented || !before.current || !isFormulaNew) return;
              event.preventDefault();
              goBack();
            }}
          />
          {result ? (
            <output htmlFor={ids.id}>{parsed.ok && withSuffix(format(parsed.value), suffix)}</output>
          ) : (
            <span aria-hidden="true">{suffix}</span>
          )}
          {names.list}
        </span>
      )}
    </Field>
  );
}

/** With a space at which no line breaks, except before the sign for degrees. */
const withSuffix = (amount: string, suffix: string) => `${amount}${suffix === "°" ? "" : "\u00a0"}${suffix}`.trim();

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

/** Of a material. Reports kilograms per cubic metre. */
export const DensityInput = (props: QuantityInputProps) => (
  <QuantityInput
    {...props}
    suffix=""
    format={(density) => formatDensity(density).replace("\u00a0", " ")}
    parse={parseDensity}
  />
);

function parseCount(text: string): Parsed {
  return /^\d+$/.test(text.trim()) ? withinReach(Number(text)) : { ok: false, reason: "Enter a whole number." };
}

function checkCount(result: number): Parsed {
  const count = countIn(result);
  const isCount = !Number.isNaN(count);
  return isCount ? withinReach(count) : { ok: false, reason: `This gives ${trimmed(result, 4)}, which is no whole number.` };
}

export function CountInput(props: QuantityInputProps) {
  return <QuantityInput {...props} suffix="" format={String} parse={parseCount} check={checkCount} />;
}

const FACTOR = /^\+?(?:\d+\.?\d*|\.\d+)$/;

const parseFactor = (text: string): Parsed =>
  FACTOR.test(text.trim()) ? withinReach(Number(text)) : { ok: false, reason: "Enter a number such as 1.5." };

/** How many times as large. */
export function FactorInput(props: QuantityInputProps) {
  return <QuantityInput {...props} suffix="×" format={(factor) => trimmed(factor, 6)} parse={parseFactor} />;
}

function parseRoughness(text: string): Parsed {
  const ra = FACTOR.test(text.trim()) ? Number(text) : NaN;
  if (ra >= 0.001 && ra <= 1000) return { ok: true, value: ra };
  return { ok: false, reason: "Enter a number from 0.001 to 1000." };
}

/** Of a surface. Reports micrometres. */
export const RoughnessInput = (props: QuantityInputProps) => (
  <QuantityInput {...props} suffix="µm" format={(ra) => trimmed(ra, 3)} parse={parseRoughness} />
);

const PERCENT = /^([+-]?(?:\d+\.?\d*|\.\d+))\s*%?$/;

function parsePercent(text: string): Parsed {
  const [, amount] = PERCENT.exec(text.trim()) ?? [];
  return amount === undefined ? { ok: false, reason: "Enter a number such as 5 or -10." } : withinReach(Number(amount) / 100);
}

/** Shows a part as percent. */
export function PercentInput(props: QuantityInputProps) {
  return <QuantityInput {...props} suffix="%" format={(part) => trimmed(part * 100, 4)} parse={parsePercent} />;
}

interface RangeInputProps extends InputProps<number> {
  ends: readonly [number, number];
  step: number;
  /** The value as people read it. */
  text: string;
}

/** A place between two ends. */
export function RangeInput({ label, value, onChange, error, hint, ends: [min, max], step, text }: RangeInputProps) {
  return (
    <Field label={label} error={error} hint={hint}>
      {(ids) => (
        <span className="ui-slider">
          <input
            {...ids}
            type="range"
            {...{ min, max, step, value }}
            aria-valuetext={text}
            onChange={({ currentTarget }) => onChange(currentTarget.valueAsNumber)}
          />
          <span>{text}</span>
        </span>
      )}
    </Field>
  );
}

/** A share of something, from nothing to all of it, in steps of 1 %. */
export function Slider({ value, onChange, ...rest }: InputProps<number>) {
  const percent = Math.round(value * 100);
  return (
    <RangeInput
      {...rest}
      value={percent}
      ends={[0, 100]}
      step={1}
      text={`${percent} %`}
      onChange={(next) => onChange(next / 100)}
    />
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
