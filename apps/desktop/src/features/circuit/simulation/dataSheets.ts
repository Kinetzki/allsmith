import type { DataSheet, DataSheetField, DataSheetKind, SimulationModel } from "../../../shared/contract";
import { failedPath, type Failure, fieldReason } from "../../../shared/ipc/failure";

/** What was typed so far, by the names of the fields. Nothing for what cannot be read, `null` for what was emptied. */
export type Typed = Record<string, number | string | boolean | null | undefined>;
type Value = number | string | boolean | undefined;

const SPELLED: Record<string, string> = {
  led: "LED",
  mosfet: "MOSFET",
  op_amp: "Op-amp",
  npn: "NPN",
  pnp: "PNP",
  n: "N-channel",
  p: "P-channel",
  push_pull: "Push-pull",
  base_emitter_voltage: "Base-emitter voltage",
  gate_drain_charge: "Gate-drain charge",
  is_closed: "Closed",
};

/** What the app calls it, as somebody would write it. */
export function inWords(name: string): string {
  const words = name.replaceAll("_", " ");
  return SPELLED[name] ?? words.charAt(0).toUpperCase() + words.slice(1);
}

/** Words and switches begin with what is usual. A number has to be typed, or a guess would pass for a known one. */
export const valueIn = ({ name, usual }: DataSheetField, typed: Typed): Value =>
  typed[name] ?? (typeof usual === "number" ? undefined : usual);

/** What was typed into a field that may stay empty must not be lost because it cannot be read. */
export const isComplete = ({ fields }: DataSheetKind, typed: Typed): boolean =>
  fields.every((field) => valueIn(field, typed) !== undefined || (field.is_optional && !isUnreadable(field, typed)));

const isUnreadable = ({ name }: DataSheetField, typed: Typed) => name in typed && typed[name] === undefined;

export function dataSheetFrom({ kind, fields }: DataSheetKind, typed: Typed): DataSheet {
  const values = Object.fromEntries(fields.map((field) => [field.name, valueIn(field, typed) ?? null]));
  // The app has said which fields there are, and checks them once more.
  return { kind, ...values } as unknown as DataSheet;
}

interface FromDataSheet {
  name: string;
  kind: string;
  typed: Typed;
}

/** What a simulation model was made of, if those are values of a data sheet. */
export function fromDataSheet(model: SimulationModel | undefined): FromDataSheet | undefined {
  if (model?.behavior.origin !== "data_sheet") return undefined;
  const { origin: _, kind, ...typed } = model.behavior;
  return { name: model.name, kind, typed };
}

interface RefusedField {
  name: string;
  reason: string;
}

/** Which field was refused and why, with the other fields called as the form calls them. */
export function refusedField({ fields }: DataSheetKind, failure: Failure | null): RefusedField | undefined {
  const name = failedPath(failure).at(-1);
  if (!failure || name === undefined || !fields.some((field) => field.name === name)) return undefined;
  const reason = fields.reduce(
    (text, field) => text.replaceAll(field.name, inWords(field.name).toLowerCase()),
    fieldReason(failure),
  );
  return { name, reason };
}
