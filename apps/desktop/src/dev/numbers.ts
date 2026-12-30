import type { ChangedItem, Feature, NamedNumber, NumberEdit, Project } from "../shared/contract";
import { following } from "../shared/formula/following";
import { countIn, type Numbers, TOKEN, workOut } from "../shared/formula/workOut";
import { refusal } from "./refusal";

const namesIn = (formula: string) => [...formula.matchAll(TOKEN)].flatMap(([, , name]) => name ?? []);

const renamed = (formula: string, from: string, to: string) =>
  formula.replace(TOKEN, (text, _, name) => (name === from ? to : text));

const rulesOf = ({ kind }: Feature) => (kind.type === "sketch" ? kind.sketch.constraints : []);

const formulasOf = (step: Feature) => [
  ...Object.values(step.formulas ?? {}),
  ...rulesOf(step).flatMap(({ formula }) => formula ?? []),
];

/** What the document model does with a list of edits, without its checks of names and limits. */
export function editNumbers(project: Project, edits: NumberEdit[]): ChangedItem[] {
  for (const edit of edits) editNumber(project, edit);
  workOutAll(project.numbers);
  const followers = project.parts.filter(({ features }) => features.some((step) => formulasOf(step).length > 0));
  for (const part of followers) for (const step of part.features) followNumbers(step, project.numbers);
  return [{ type: "project" }, ...followers.map(({ id }) => ({ type: "part", id }) as const)];
}

function editNumber(project: Project, edit: NumberEdit): void {
  const { name } = edit;
  const known = project.numbers.find((number) => number.name === name);
  if (edit.type === "set") {
    const note = edit.note ?? known?.note;
    const number: NamedNumber = { name, formula: edit.formula, ...(note && { note }), value: 0 };
    if (known) project.numbers = project.numbers.map((other) => (other === known ? number : other));
    else project.numbers.push(number);
    return;
  }
  if (!known) throw refusal("NOT_FOUND", `there is no number ${name}`);
  const steps = project.parts.flatMap(({ features }) => features);
  if (edit.type === "rename") {
    known.name = edit.to;
    for (const number of project.numbers) number.formula = renamed(number.formula, name, edit.to);
    for (const step of steps) renameIn(step, name, edit.to);
    return;
  }
  const users = [
    ...project.numbers.filter(({ formula }) => namesIn(formula).includes(name)),
    ...steps.filter((step) => formulasOf(step).some((formula) => namesIn(formula).includes(name))),
  ];
  if (users.length > 0) {
    throw refusal("IN_USE", `the number is still used by ${users.map((user) => user.name).join(", ")}`);
  }
  project.numbers = project.numbers.filter((number) => number !== known);
}

function renameIn(step: Feature, from: string, to: string): void {
  if (step.formulas) {
    const formulas = Object.entries(step.formulas).map(([place, formula]) => [place, renamed(formula, from, to)]);
    step.formulas = Object.fromEntries(formulas);
  }
  for (const rule of rulesOf(step)) if (rule.formula) rule.formula = renamed(rule.formula, from, to);
}

/** Works out each number once all that it needs is known. */
function workOutAll(numbers: NamedNumber[]): void {
  const known: NamedNumber[] = [];
  let left = numbers;
  while (left.length > 0) {
    const ready = left.filter(({ formula }) => namesIn(formula).every((name) => !left.some((other) => other.name === name)));
    const [first] = left;
    if (ready.length === 0) throw refused(`numbers.${first?.name}`, "it needs itself");
    for (const number of ready) number.value = resultOf(`numbers.${number.name}`, number.formula, known);
    known.push(...ready);
    left = left.filter((number) => !ready.includes(number));
  }
}

/** Gives the numbers of a step what their formulas give. */
export function followNumbers(step: Feature, numbers: Numbers): void {
  if (step.formulas) {
    for (const [place, formula] of Object.entries(step.formulas)) resultOf(place, formula, numbers);
    step.kind = following(step.kind, step.formulas, numbers).fields;
    if ("count" in step.kind) step.kind.count = countIn(step.kind.count);
  }
  for (const { rule, formula } of rulesOf(step)) {
    if (formula === undefined) continue;
    const result = resultOf("formula", formula, numbers);
    if ("value" in rule) rule.value = result;
    if ("degrees" in rule) rule.degrees = result;
  }
}

function resultOf(field: string, formula: string, numbers: Numbers): number {
  const result = workOut(formula, numbers);
  if (!result.ok) throw refused(field, result.reason);
  return result.value;
}

const refused = (field: string, reason: string) =>
  refusal("INVALID_ARGS", `invalid value for ${field}: ${reason}`, { field });
