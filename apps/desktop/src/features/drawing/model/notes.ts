import type {
  Drawing,
  InstanceId,
  Note,
  NoteId,
  NoteKind,
  PartNumber,
  Removal,
  RenderedNote,
  RenderedSheet,
  ViewId,
} from "../../../shared/contract";

/** A note while it is typed. */
export type NoteDraft =
  | Extract<NoteKind, { type: "text" }>
  | { type: "surface"; removal: Removal; ra: number | undefined };

/** Undefined while a text or number is missing. */
export function kindOf(draft: NoteDraft): NoteKind | undefined {
  if (draft.type === "text") return draft.text.trim() === "" ? undefined : draft;
  return draft.ra === undefined ? undefined : { ...draft, ra: draft.ra };
}

export const noteOf = (drawing: Drawing, id: NoteId): Note | undefined =>
  drawing.notes?.find((note) => note.id === id);

/** Everything that is noted on the sheet and in its views. */
export const notesOn = (sheet: RenderedSheet | undefined): RenderedNote[] => [
  ...(sheet?.notes ?? []),
  ...(sheet?.views ?? []).flatMap(({ outcome }) => (outcome.type === "drawn" ? outcome.notes : [])),
];

/** The circle in a view that points at an instance. */
export function numberOn(sheet: RenderedSheet | undefined, view: ViewId, instance: InstanceId): PartNumber | undefined {
  const outcome = sheet?.views.find(({ id }) => id === view)?.outcome;
  const numbers = outcome?.type === "drawn" ? outcome.part_numbers?.numbers : undefined;
  return numbers?.find((number) => number.instance === instance);
}
