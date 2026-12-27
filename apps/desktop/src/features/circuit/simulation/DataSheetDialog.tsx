import { useState } from "react";

import type { DataSheetField, DataSheetKind, ModelSource, SimulationModel } from "../../../shared/contract";
import type { StatedPins } from "../../../shared/ipc/backend";
import type { Failure } from "../../../shared/ipc/failure";
import { Checkbox, ElectricInput, Select } from "../../../shared/ui";
import { formatQuantity } from "../../../shared/units/quantity";
import { AskingDialog } from "./AskingDialog";
import { dataSheetFrom, fromDataSheet, inWords, isComplete, refusedField, type Typed, valueIn } from "./dataSheets";

interface DataSheetDialogProps {
  kinds: DataSheetKind[];
  /** The one that the component has. */
  present: SimulationModel | undefined;
  /** Its pins, for a kind with the same ones. */
  pinsFor(kind: DataSheetKind): StatedPins[] | null;
  action: string;
  failure: Failure | null;
  onGive(source: ModelSource, pins: StatedPins[] | null): void;
  onCancel(): void;
}

/** Describes a part by numbers that stand in its data sheet. */
export function DataSheetDialog({ kinds, present, pinsFor, failure, onGive, ...rest }: DataSheetDialogProps) {
  const before = fromDataSheet(present);
  const [chosen, setChosen] = useState(before?.kind ?? "");
  const [typed, setTyped] = useState<Typed>(before?.typed ?? {});
  const kind = kinds.find((one) => one.kind === chosen);
  const refused = kind && refusedField(kind, failure);

  const give = () => {
    if (!kind) return;
    // The same part with other numbers keeps its name and its pins.
    const pins = kind.kind === before?.kind ? pinsFor(kind) : null;
    onGive({ type: "data_sheet", name: before?.name ?? null, values: dataSheetFrom(kind, typed) }, pins);
  };
  return (
    <AskingDialog
      {...rest}
      title="Values of a data sheet"
      isReady={kind !== undefined && isComplete(kind, typed)}
      failure={refused ? undefined : failure}
      onSubmit={give}
    >
      <Select
        label="Kind of part"
        hint={asSentence(kind?.hint)}
        value={chosen}
        options={kinds.map((one) => ({ value: one.kind, label: inWords(one.kind) }))}
        onChange={setChosen}
      />
      {kind?.fields.map((field) => (
        <DataSheetInput
          key={`${kind.kind} ${field.name}`}
          field={field}
          value={valueIn(field, typed)}
          error={refused?.name === field.name ? refused.reason : undefined}
          onChange={(value) => setTyped((before) => ({ ...before, [field.name]: value }))}
        />
      ))}
    </AskingDialog>
  );
}

const asSentence = (hint: string | null | undefined) => (hint ? `${hint}.` : undefined);

interface DataSheetInputProps {
  field: DataSheetField;
  value: ReturnType<typeof valueIn>;
  error: string | undefined;
  onChange(value: Typed[string]): void;
}

function DataSheetInput({ field, value, error, onChange }: DataSheetInputProps) {
  const { name, unit, is_optional, usual, choices } = field;
  const hint = asSentence(field.hint);
  const common = { label: inWords(name), hint, error };
  if (typeof value === "boolean") {
    return (
      <div>
        <Checkbox label={common.label} value={value} onChange={onChange} />
        {hint && <p className="ui-field-hint">{hint}</p>}
      </div>
    );
  }
  if (typeof value === "string") {
    const options = choices.map((choice) => ({ value: choice, label: inWords(choice) }));
    return <Select {...common} value={value} options={options} onChange={onChange} />;
  }
  const example = typeof usual === "number" ? formatQuantity(usual, unit ?? "") : "";
  return (
    <ElectricInput
      {...common}
      unit={unit ?? ""}
      value={value}
      placeholder={`${is_optional ? "Optional, for" : "For"} example ${example}`}
      onChange={onChange}
      onEmpty={() => onChange(null)}
    />
  );
}
