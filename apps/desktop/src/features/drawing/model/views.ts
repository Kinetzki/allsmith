import type {
  DrawingView,
  ModelRef,
  Project,
  ViewDirection,
  ViewKind,
  ViewLines,
  ViewSide,
} from "../../../shared/contract";
import type { Option } from "../../../shared/ui";

export const VIEW_NAMES: Record<ViewDirection, string> = {
  front: "Front",
  back: "Back",
  left: "Left",
  right: "Right",
  top: "Top",
  bottom: "Bottom",
  isometric: "Isometric",
};

export const SIDE_NAMES: Record<ViewSide, string> = { left: "Left", right: "Right", above: "Above", below: "Below" };

export const optionsOf = <T extends string>(names: Record<T, string>): Option<T>[] =>
  Object.entries<string>(names).map(([value, label]) => ({ value: value as T, label }));

type BaseView = Extract<ViewKind, { type: "base" }>;

/** A view that is put together says nothing about it, like those in the project. */
export const explodedTo = (view: BaseView, exploded: number): BaseView => ({ ...view, exploded: exploded || undefined });

/** What a view shows that says nothing about it. */
const USUAL: ViewLines = { hidden: true, smooth: false };

export const linesOf = ({ lines }: DrawingView): ViewLines => lines ?? USUAL;

export const withLines = (view: DrawingView, lines: ViewLines): DrawingView => ({
  ...view,
  lines: lines.hidden && !lines.smooth ? undefined : lines,
});

const isIsometric = (kind: ViewKind) => kind.type === "base" && kind.direction === "isometric";

/** Places of numbers belong to the parts of one assembly, and a view of a part has no numbers. */
function numbersFor({ kind, part_numbers }: DrawingView, next: ViewKind): DrawingView["part_numbers"] {
  const [before, after] = [kind, next].map((kind) => (kind.type === "base" ? kind.model : undefined));
  if (modelKey(before) === modelKey(after)) return part_numbers;
  return part_numbers && after?.type === "assembly" ? {} : undefined;
}

/** Shows or hides the numbers in a draft. Those that were dragged in the saved view are at their places again. */
export const withNumbers = (draft: DrawingView, saved: DrawingView, isOn: boolean): DrawingView => ({
  ...draft,
  part_numbers: isOn ? numbersFor({ ...saved, part_numbers: saved.part_numbers ?? {} }, draft.kind) : undefined,
});

/** Hidden lines make an isometric view hard to read, so a view that is turned to it or from it switches them. */
export function withKind(view: DrawingView, kind: ViewKind): DrawingView {
  const changed = { ...view, kind, part_numbers: numbersFor(view, kind) };
  const is = isIsometric(kind);
  return is === isIsometric(view.kind) ? changed : withLines(changed, { ...linesOf(view), hidden: !is });
}

const keyOf = ({ type, id }: ModelRef) => `${type}/${id}`;

export function modelOptions({ parts, assemblies }: Project): Option<string>[] {
  return [
    ...parts.map(({ id, name }) => ({ value: keyOf({ type: "part", id }), label: name })),
    ...assemblies.map(({ id, name }) => ({ value: keyOf({ type: "assembly", id }), label: `${name} (assembly)` })),
  ];
}

export const modelKey = (model: ModelRef | undefined) => (model ? keyOf(model) : "");

export function modelOfKey(key: string): ModelRef | undefined {
  const [type, id] = key.split("/");
  return id && (type === "part" || type === "assembly") ? { type, id } : undefined;
}

export const firstModel = ({ parts, assemblies }: Project): ModelRef | undefined =>
  parts[0] ? { type: "part", id: parts[0].id } : assemblies[0] && { type: "assembly", id: assemblies[0].id };
