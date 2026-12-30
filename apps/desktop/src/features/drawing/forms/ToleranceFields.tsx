import type { DimensionKind, DisplayUnits, Fit } from "../../../shared/contract";
import { AngleInput, LengthInput, Select } from "../../../shared/ui";
import { FITS, type ToleranceDraft, tolerancesFor } from "../model/tolerances";

interface ToleranceFieldsProps {
  kind: DimensionKind;
  units: DisplayUnits;
  draft: ToleranceDraft;
  onChange(draft: ToleranceDraft): void;
}

export function ToleranceFields({ kind, units, draft, onChange }: ToleranceFieldsProps) {
  const change = (part: Partial<ToleranceDraft>) => onChange({ ...draft, ...part });
  const amount = (label: string, field: "value" | "upper" | "lower", hint?: string) => {
    const props = { label, hint, value: draft[field], onChange: (value: number | undefined) => change({ [field]: value }) };
    return kind.type === "angle" ? <AngleInput {...props} /> : <LengthInput {...props} units={units} />;
  };
  return (
    <>
      <Select
        label="Tolerance"
        value={draft.type}
        options={tolerancesFor(kind)}
        onChange={(type) => change({ type })}
      />
      {draft.type === "both" && amount("Off by at most", "value")}
      {draft.type === "limits" && (
        <>
          {amount("Upper value", "upper", "Added to the size, such as 0.2.")}
          {amount("Lower value", "lower", "Added to the size, such as -0.1.")}
        </>
      )}
      {draft.type === "fit" && (
        <Select<Fit> label="Fit" value={draft.code} options={FITS} onChange={(code) => change({ code })} />
      )}
    </>
  );
}
