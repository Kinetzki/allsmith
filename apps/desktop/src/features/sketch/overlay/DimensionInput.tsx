import { useEffect, useRef, useState } from "react";

import type { ConstraintRule, DisplayUnits, SketchEdit } from "../../../shared/contract";
import { formulaIn, startOf, workOut } from "../../../shared/formula/workOut";
import type { Vec2 } from "../../../shared/geometry/vector";
import { fieldReason } from "../../../shared/ipc/failure";
import { newId } from "../../../shared/model/ids";
import { useProject } from "../../../shared/state/session";
import { useOfferedNames } from "../../../shared/ui";
import { formatAngle, parseAngle } from "../../../shared/units/angle";
import { formatLength, formatLengthWithUnit, parseLength } from "../../../shared/units/length";
import { commit, type DimensionInput as Input, editor, openInput } from "../editor";
import { distancesLike, ruleValue, withValue } from "../model/constraints";
import type { OpenSketch } from "../useSketch";

const DIRECTIONS: Partial<Record<ConstraintRule["type"], string>> = {
  distance: "Aligned",
  horizontal_distance: "Horizontal",
  vertical_distance: "Vertical",
};

interface DimensionInputProps {
  target: OpenSketch;
  input: Input;
  at: Vec2;
  units: DisplayUnits;
}

/** The number of a dimension, or the formula that it follows, typed right where it stands. */
export function DimensionInput({ target, input, at, units }: DimensionInputProps) {
  const numbers = useProject()?.numbers ?? [];
  const value = ruleValue(input.rule);
  const sign = value && value.amount < 0 ? -1 : 1;
  const amount = Math.abs(value?.amount ?? 0);
  const plain = value?.isAngle ? formatAngle(amount) : formatLength(amount, units);
  const shown = input.formula === undefined ? plain : `= ${input.formula}`;
  const [text, setText] = useState(input.typed ?? shown);
  const formula = formulaIn(text);
  const result = formula === undefined ? undefined : workOut(formula, numbers);
  const [reason, setReason] = useState<string>();
  const [busy, setBusy] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => field.current?.select(), []);

  const type = (next: string) => {
    setText(next);
    setReason(undefined);
  };
  const names = useOfferedNames(numbers, type);

  const choices = input.constraint ? [] : distancesLike(input.rule, target.figure);

  /** The answer can come when the user is already typing the next dimension. */
  const close = () => {
    if (editor.get().input === input) editor.set({ input: null });
  };

  /** What to ask for, or nothing when it is there already. */
  const editFor = (typed: number): SketchEdit | undefined => {
    const { constraint, rule } = input;
    if (formula === undefined) {
      // The shown text is rounded, so an untouched field must not replace the exact number.
      const exact = sign * (text === shown ? amount : typed);
      if (!constraint) return { type: "add_constraint", constraint: { id: newId(), rule: withValue(rule, exact) } };
      const isThere = input.formula === undefined && exact === value?.amount;
      return isThere ? undefined : { type: "set_constraint_value", constraint, value: exact };
    }
    if (formula === input.formula) return undefined;
    // A distance can be measured backwards, which nobody sees in its number.
    const isTurned = sign < 0 && input.formula === undefined;
    const wanted = isTurned ? `-(${formula})` : formula;
    if (constraint) return { type: "set_constraint_formula", constraint, formula: wanted };
    return { type: "add_constraint", constraint: { id: newId(), rule: withValue(rule, sign * typed), formula: wanted } };
  };

  const submit = async () => {
    const parsed = result ?? (value?.isAngle ? parseAngle(text) : parseLength(text, units));
    if (!parsed.ok) return setReason(parsed.reason);
    const edit = editFor(parsed.value);
    if (!edit) return close();
    setBusy(true);
    const done = await commit(target, [edit], input.constraint ? "Change dimension" : "Add dimension");
    setBusy(false);
    const { failure } = editor.get();
    if (done) close();
    else if (failure) setReason(fieldReason(failure));
  };

  return (
    <form
      className={result ? "sk-input sk-formula" : "sk-input"}
      style={{ left: at[0], top: at[1] }}
      onPointerDown={(event) => event.stopPropagation()}
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.stopPropagation();
        close();
      }}
    >
      <input
        ref={field}
        {...names.props}
        type="text"
        autoComplete="off"
        spellCheck={false}
        aria-label={value?.isAngle ? "Angle" : "Length"}
        aria-invalid={reason !== undefined}
        disabled={busy}
        value={text}
        onChange={({ currentTarget }) => {
          type(currentTarget.value);
          names.look(currentTarget, startOf(currentTarget.value));
        }}
        onKeyDown={names.onKeyDown}
        onBlur={names.close}
      />
      {choices.length > 1 && (
        <select
          aria-label="Measured"
          disabled={busy}
          value={input.rule.type}
          onChange={(event) => {
            const chosen = choices.find(({ type }) => type === event.currentTarget.value);
            if (chosen) openInput({ rule: chosen, typed: text === shown ? undefined : text });
          }}
        >
          {choices.map(({ type }) => (
            <option key={type} value={type}>
              {DIRECTIONS[type]}
            </option>
          ))}
        </select>
      )}
      {names.list}
      {result?.ok && !names.isOpen && !reason && (
        <output>{value?.isAngle ? `${formatAngle(result.value)}°` : formatLengthWithUnit(result.value, units)}</output>
      )}
      {reason && <p role="alert">{reason}</p>}
    </form>
  );
}
