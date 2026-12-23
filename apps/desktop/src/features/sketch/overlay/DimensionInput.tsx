import { useEffect, useRef, useState } from "react";

import type { ConstraintRule, DisplayUnits } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { fieldReason } from "../../../shared/ipc/failure";
import { newId } from "../../../shared/model/ids";
import { formatAngle, parseAngle } from "../../../shared/units/angle";
import { formatLength, parseLength } from "../../../shared/units/length";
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

/** The number of a dimension, typed right where it stands. */
export function DimensionInput({ target, input, at, units }: DimensionInputProps) {
  const value = ruleValue(input.rule);
  const sign = value && value.amount < 0 ? -1 : 1;
  const amount = Math.abs(value?.amount ?? 0);
  const shown = value?.isAngle ? formatAngle(amount) : formatLength(amount, units);
  const [text, setText] = useState(input.typed ?? shown);
  const [reason, setReason] = useState<string>();
  const [busy, setBusy] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => field.current?.select(), []);

  const choices = input.constraint ? [] : distancesLike(input.rule, target.figure);

  /** The answer can come when the user is already typing the next dimension. */
  const close = () => {
    if (editor.get().input === input) editor.set({ input: null });
  };

  const submit = async () => {
    const parsed = value?.isAngle ? parseAngle(text) : parseLength(text, units);
    if (!parsed.ok) return setReason(parsed.reason);
    // The shown text is rounded, so an untouched field must not replace the exact number.
    const exact = sign * (text === shown ? amount : parsed.value);
    if (input.constraint && exact === value?.amount) return close();
    setBusy(true);
    const done = await commit(
      target,
      [
        input.constraint
          ? { type: "set_constraint_value", constraint: input.constraint, value: exact }
          : { type: "add_constraint", constraint: { id: newId(), rule: withValue(input.rule, exact) } },
      ],
      input.constraint ? "Change dimension" : "Add dimension",
    );
    setBusy(false);
    const { failure } = editor.get();
    if (done) close();
    else if (failure) setReason(fieldReason(failure));
  };

  return (
    <form
      className="sk-input"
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
        type="text"
        aria-label={value?.isAngle ? "Angle" : "Length"}
        aria-invalid={reason !== undefined}
        disabled={busy}
        value={text}
        onChange={(event) => {
          setText(event.currentTarget.value);
          setReason(undefined);
        }}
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
      {reason && <p role="alert">{reason}</p>}
    </form>
  );
}
