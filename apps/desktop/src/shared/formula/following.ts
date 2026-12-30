import { countIn, type Numbers, workOut } from "./workOut";

/** Formulas by the place of their number in a step, such as `distance` or `depth.depth`. One that was ended is undefined. */
export type Formulas = Record<string, string | undefined>;

/** Lets a number field take a formula. */
export interface FormulaSlot {
  /** Without the sign in front, or nothing while the field has a plain number. */
  text: string | undefined;
  numbers: Numbers;
  onChange(text: string | undefined): void;
}

/** The places in a step that take whole numbers. */
const COUNTS: ReadonlySet<string> = new Set(["count", "second.count", "copies"]);

interface Following<T> {
  /** Has what the formulas give in the places of their numbers, or NaN where one gives nothing. */
  fields: T;
  /** Those that have a number to stand for. */
  formulas: Record<string, string>;
}

/** Works out the formulas of a step and puts the results where they belong. */
export function following<T extends object>(given: T, all: Formulas, numbers: Numbers): Following<T> {
  const formulas: Record<string, string> = {};
  let fields = given;
  for (const [place, formula] of Object.entries(all)) {
    if (formula === undefined) continue;
    const result = workOut(formula, numbers);
    const value = result.ok ? result.value : Number.NaN;
    const changed = withValueAt(fields, place.split("."), COUNTS.has(place) ? countIn(value) : value);
    if (!changed) continue;
    fields = changed;
    formulas[place] = formula;
  }
  return { fields, formulas };
}

/** For a request. It names no formulas as long as there are none and were none before. */
export const withFormulas = (formulas: Record<string, string>, before?: Formulas): { formulas?: Record<string, string> } =>
  before || Object.keys(formulas).length > 0 ? { formulas } : {};

/** Nothing when there is no such place. */
function withValueAt<T extends object>(fields: T, [step = "", ...further]: string[], value: unknown): T | undefined {
  if (!(step in fields)) return undefined;
  if (further.length === 0) return { ...fields, [step]: value };
  const inner: unknown = fields[step as keyof T];
  const changed = typeof inner === "object" && inner !== null ? withValueAt(inner, further, value) : undefined;
  return changed && { ...fields, [step]: changed };
}
