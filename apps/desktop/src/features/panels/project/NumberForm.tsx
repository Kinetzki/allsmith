import { useState } from "react";

import type { NamedNumber } from "../../../shared/contract";
import { formulaIn, startOf, workOut } from "../../../shared/formula/workOut";
import { failedPath, fieldReason } from "../../../shared/ipc/failure";
import { apply } from "../../../shared/state/session";
import { Button, ErrorNote, Field, TextInput, useAction, useOfferedNames } from "../../../shared/ui";
import { trimmed } from "../../../shared/units/length";

interface NumberFormProps {
  numbers: NamedNumber[];
  /** The one to change. Missing when a new one is added. */
  number?: NamedNumber;
  onDone(): void;
}

/** Enters what a named number is, and what it is for. */
export function NumberForm({ numbers, number, onDone }: NumberFormProps) {
  // Only what the user entered. The rest follows the number, which an agent or an undo can change meanwhile.
  const [touched, setTouched] = useState<Partial<NamedNumber>>({});
  const { name = "", formula = "", note = "" } = { ...number, ...touched };
  const [gap, setGap] = useState<{ name?: string; formula?: string }>({});
  const { busy, failure, run, clear } = useAction();

  const touch = (change: Partial<NamedNumber>) => {
    setTouched((previous) => ({ ...previous, ...change }));
    setGap({});
    clear();
  };

  const submit = () => {
    const wanted = { name: name.trim(), formula: formulaIn(formula) ?? formula.trim(), note: note.trim() };
    const result = workOut(wanted.formula, numbers);
    // The session would take it for a change of the other one.
    const isTaken = !number && numbers.some((other) => other.name === wanted.name);
    const isNamed = wanted.name !== "" && !isTaken;
    if (!isNamed || !result.ok) {
      return setGap({
        ...(!isNamed && { name: isTaken ? `There is a number called ${wanted.name} already.` : "Enter a name." }),
        ...(!result.ok && { formula: result.reason }),
      });
    }
    void run(async () => {
      await apply([{ type: "edit_numbers", edits: [{ type: "set", ...wanted }] }]);
      onDone();
    });
  };

  const [group, field] = failedPath(failure);
  const isOwn = group === "numbers" && field === name.trim();
  const refusedAt = isOwn ? "formula" : failedPath(failure).at(-1);
  const errorAt = (place: "name" | "formula" | "note") =>
    failure && refusedAt === place ? fieldReason(failure) : place === "note" ? undefined : gap[place];
  const isPlaced = refusedAt === "name" || refusedAt === "formula" || refusedAt === "note";
  return (
    <form
      className="pn-form"
      noValidate
      aria-label={number ? `Edit ${name}` : "New number"}
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
      onKeyDown={(event) => event.key === "Escape" && !event.defaultPrevented && onDone()}
    >
      {!number && (
        <TextInput label="Name" autoFocus value={name} onChange={(next) => touch({ name: next })} error={errorAt("name")} />
      )}
      <ValueField
        numbers={numbers.filter((other) => other !== number)}
        value={formula}
        onChange={(next) => touch({ formula: next })}
        autoFocus={number !== undefined}
        error={errorAt("formula")}
      />
      <TextInput label="Note" value={note} onChange={(next) => touch({ note: next })} error={errorAt("note")} />
      {failure && !isPlaced && <ErrorNote>{failure.message}</ErrorNote>}
      <div className="pn-buttons">
        <Button type="submit" variant="primary" disabled={busy}>
          {number ? "Apply" : "Add"}
        </Button>
        <Button onClick={onDone}>Cancel</Button>
      </div>
    </form>
  );
}

interface ValueFieldProps {
  numbers: NamedNumber[];
  value: string;
  onChange(text: string): void;
  autoFocus: boolean;
  error: string | undefined;
}

/** Always takes a formula, so nobody needs to begin with the sign for one. */
function ValueField({ numbers, value, onChange, autoFocus, error }: ValueFieldProps) {
  const names = useOfferedNames(numbers, onChange);
  const [touched, setTouched] = useState(false);
  const result = workOut(formulaIn(value) ?? value, numbers);
  const isTold = touched && !result.ok && value.trim() !== "";
  return (
    <Field
      label="Value"
      error={isTold ? result.reason : error}
      hint="Such as 2, 1/2 in or 3 * 4. Without a unit in mm or degrees."
    >
      {(ids) => (
        <span className="ui-quantity ui-worked-out">
          <input
            {...ids}
            {...names.props}
            type="text"
            autoComplete="off"
            spellCheck={false}
            autoFocus={autoFocus}
            value={value}
            onFocus={(event) => event.currentTarget.select()}
            onChange={({ currentTarget }) => {
              onChange(currentTarget.value);
              setTouched(false);
              names.look(currentTarget, startOf(currentTarget.value) ?? 0);
            }}
            onKeyDown={names.onKeyDown}
            onBlur={() => {
              setTouched(true);
              names.close();
            }}
          />
          <output htmlFor={ids.id}>{result.ok && trimmed(result.value, 4)}</output>
          {names.list}
        </span>
      )}
    </Field>
  );
}
