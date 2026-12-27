import type { CircuitId, SavedSetup, TestSetup, TestSetupId } from "../../../shared/contract";
import { type Failure, failedPath, fieldReason } from "../../../shared/ipc/failure";
import { circuitOf } from "../../../shared/model/lookup";
import { correctInTurn } from "../../../shared/state/corrections";
import { session } from "../../../shared/state/session";
import type { Send } from "../../../shared/ui";
import { forgetRefusal } from "./lateRefusals";

/** Changes the latest test setup. Resolves to why that was refused, for the field that it comes from. */
export type Correct = (change: (latest: TestSetup) => TestSetup, label: string) => Promise<string | undefined>;
/** Several fields can be left before the first has come through, so each only changes its own part of the latest. */
export type Change<T> = Send<(latest: T) => T>;

export const correctorOf =
  (circuit: CircuitId, id: TestSetupId): Correct =>
  (change, label) =>
    correctSaved(circuit, id, (latest) => ({ ...latest, setup: change(latest.setup) }), label);

export const renameSetup = (circuit: CircuitId, id: TestSetupId, name: string) =>
  correctSaved(circuit, id, (latest) => ({ ...latest, name }), "Rename test setup");

async function correctSaved(
  circuit: CircuitId,
  id: TestSetupId,
  change: (latest: SavedSetup) => SavedSetup,
  label: string,
): Promise<string | undefined> {
  let sent: SavedSetup | undefined;
  let changed: string[] = [];
  forgetRefusal(circuit);
  const failure = await correctInTurn(() => {
    const now = circuitOf(session.get().snapshot?.project, { type: "circuit", id: circuit });
    const latest = now?.test_setups.find((one) => one.id === id);
    if (!latest) return undefined;
    sent = change(latest);
    changed = differences({ name: latest.name, ...latest.setup }, { name: sent.name, ...sent.setup });
    if (changed.length === 0) return undefined;
    return { type: "edit_circuit", circuit, edits: [{ type: "set_test_setup", test_setup: sent }] };
  }, label);
  return failure && sent && reasonFor(failure, sent.setup, changed);
}

/** Where two values differ, such as `sources.0.plus.net`. */
function differences(before: unknown, after: unknown, path: string[] = []): string[] {
  if (Object.is(before, after)) return [];
  if (!isRecord(before) || !isRecord(after)) return [path.join(".")];
  const keys = new Set([...Object.keys(before), ...Object.keys(after)]);
  return [...keys].flatMap((key) => differences(before[key], after[key], [...path, key]));
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null;

/** Why a test setup was refused. Says what of it is meant, unless that is among what was `changed`. */
export function reasonFor(failure: Failure, setup: TestSetup, changed: string[] = []): string {
  const path = failedPath(failure);
  // In front of it stands the change that the setup came with.
  const within = path.slice(path.findLastIndex((step) => step === "test_setup" || step === "setup") + 1);
  const reason = fieldReason(failure);
  const name = pointIn(within) ?? (isAmong(changed, within) ? undefined : nameOf(within, setup, changed));
  return name ? `${name}: ${reason.charAt(0).toLowerCase()}${reason.slice(1)}` : reason;
}

const pointIn = (path: string[]): string | undefined =>
  path.at(-2) === "points" ? `Point ${Number(path.at(-1)) + 1}` : undefined;

/** Whether one is the other or a part of it. */
const isAmong = (changed: string[], path: string[]): boolean =>
  changed.some((one) => `${one}.`.startsWith(`${path.join(".")}.`) || `${path.join(".")}.`.startsWith(`${one}.`));

/** The name of another item than the one that was changed, or else what the form calls the field. */
function nameOf(path: string[], setup: TestSetup, changed: string[]): string | undefined {
  const [list, index] = path;
  const isOther = !changed.some((one) => one.startsWith(`${list}.${index}.`));
  const hasNames = list === "sources" || list === "loads" || list === "measurements";
  if (isOther && hasNames) return setup[list][Number(index)]?.name;
  if (list === "variation") return "Variation";
  const field = path.findLast((step) => !/^\d+$/.test(step));
  if (field === "zero") return "0 V";
  return field && `${field.charAt(0).toUpperCase()}${field.slice(1).replaceAll("_", " ")}`;
}
